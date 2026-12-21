//! Album cover processing, Oklab palette extraction, and per-song color tuning (port of `stviz/cover.py`).

use std::collections::{BTreeMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, Luma, Rgb, RgbImage, Rgba, RgbaImage};
use rayon::prelude::*;
use serde_json::{Map, Value};
use sha1::{Digest, Sha1};

use crate::config;
use crate::encode;
use crate::scenes;

/// Linear sRGB -> LMS (Bjorn Ottosson Oklab).
const M1: [[f64; 3]; 3] = [[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]];
/// LMS^(1/3) -> Oklab.
const M2: [[f64; 3]; 3] =
    [[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]];

/// Oklab lightness and chroma of the five stops (background .. hot accent): medians of `palettes.json`.
pub const LC: [(f64, f64); 5] = [(0.09, 0.033), (0.37, 0.14), (0.70, 0.21), (0.82, 0.16), (0.95, 0.08)];

/// The badge's own two-tone gradient hues in degrees on the Oklab circle.
const EM_CYAN: f64 = 196.0;
const EM_VIOLET: f64 = 318.0;
const EM_SHADOW: f64 = 263.0;

pub const FEATHER: f64 = 0.26;
pub const REACTIONS: [&str; 3] = ["camera", "kick_light", "flash"];
pub const CACHE_V: i64 = 19;

fn mul3(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
}

fn inv3(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |r: usize, k: usize| {
        let (r1, r2, k1, k2) = ((r + 1) % 3, (r + 2) % 3, (k + 1) % 3, (k + 2) % 3);
        m[r1][k1] * m[r2][k2] - m[r1][k2] * m[r2][k1]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    [0, 1, 2].map(|r| [0, 1, 2].map(|k| c(k, r) / det))
}

fn m1_inv() -> &'static [[f64; 3]; 3] {
    static M: OnceLock<[[f64; 3]; 3]> = OnceLock::new();
    M.get_or_init(|| inv3(&M1))
}

fn m2_inv() -> &'static [[f64; 3]; 3] {
    static M: OnceLock<[[f64; 3]; 3]> = OnceLock::new();
    M.get_or_init(|| inv3(&M2))
}

fn decode_lut() -> &'static [f64; 256] {
    static LUT: OnceLock<[f64; 256]> = OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| (i as f64 / 255.0).powf(2.2)))
}

pub fn oklab(rgb: [f64; 3]) -> [f64; 3] {
    mul3(&M2, mul3(&M1, rgb).map(f64::cbrt))
}

pub fn linear(lab: [f64; 3]) -> [f64; 3] {
    mul3(m1_inv(), mul3(m2_inv(), lab).map(|x| x * x * x))
}

pub fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#').filter(|d| d.len() == 6 && d.chars().all(|c| c.is_ascii_hexdigit()))?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn hex_lab(hx: &str) -> [f64; 3] {
    let rgb = parse_hex(hx).unwrap_or([0, 0, 0]);
    oklab(rgb.map(|v| (v as f64 / 255.0).powf(2.2)))
}

/// Angle wrapped to `-pi..pi` (`cover._turn`).
fn turn_rad(x: f64) -> f64 {
    x.sin().atan2(x.cos())
}

/// Fit one Oklab `(L, C, H)` into displayable sRGB hex (`cover._fit_hex`).
pub fn fit_hex(light: f64, mut c: f64, hue: f64, step: f64, tries: usize, eps: f64) -> String {
    let mut lin = [0.0; 3];
    for _ in 0..tries {
        lin = linear([light, c * hue.cos(), c * hue.sin()]);
        let lo = lin[0].min(lin[1]).min(lin[2]);
        let hi = lin[0].max(lin[1]).max(lin[2]);
        if lo >= -eps && hi <= 1.0 + eps {
            break;
        }
        c *= step;
    }
    let bytes = lin.map(|v| (255.0 * v.clamp(0.0, 1.0).powf(1.0 / 2.2)).round_ties_even() as u8);
    format!("#{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2])
}

fn stops_hex(stop_hues: [f64; 5], vivid: f64) -> Vec<String> {
    LC.iter().zip(stop_hues).map(|((l, c), h)| fit_hex(*l, c * vivid, h, 0.93, 40, 0.0)).collect()
}

fn in_gamut_pixel(l: f64, mut c: f64, h: f64) -> [f64; 3] {
    let (cos_h, sin_h) = (h.cos(), h.sin());
    let mut lin = linear([l, c * cos_h, c * sin_h]);
    for _ in 0..23 {
        let lo = lin[0].min(lin[1]).min(lin[2]);
        let hi = lin[0].max(lin[1]).max(lin[2]);
        if lo >= -1e-4 && hi <= 1.0 + 1e-4 {
            break;
        }
        c *= 0.9;
        lin = linear([l, c * cos_h, c * sin_h]);
    }
    lin.map(|v| v.clamp(0.0, 1.0))
}

/// Remove black letterbox bars around the picture (`cover.crop`).
pub fn crop(img: &RgbImage) -> RgbImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return img.clone();
    }
    let mut row_top = None;
    let mut row_bot = 0;
    let mut col_left = w;
    let mut col_right = 0;
    let mut found = false;
    for y in 0..h {
        let mut row_hit = false;
        for x in 0..w {
            let p = img.get_pixel(x, y);
            let lum = p[0].max(p[1]).max(p[2]);
            if lum > 24 {
                row_hit = true;
                found = true;
                col_left = col_left.min(x);
                col_right = col_right.max(x);
            }
        }
        if row_hit {
            if row_top.is_none() {
                row_top = Some(y);
            }
            row_bot = y;
        }
    }
    if !found {
        return img.clone();
    }
    let y0 = row_top.unwrap();
    imageops::crop_imm(img, col_left, y0, col_right - col_left + 1, row_bot - y0 + 1).to_image()
}

/// Center square crop (`cover.square`).
pub fn square(img: &RgbImage) -> RgbImage {
    let (w, h) = img.dimensions();
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    imageops::crop_imm(img, x, y, side, side).to_image()
}

/// Pillow's default RGB resize rounds to bytes after the horizontal pass.
/// Keeping floating-point intermediates changes the badge edges and palette samples.
pub fn resize_bicubic(img: &RgbImage, side: u32) -> RgbImage {
    const ONE: i32 = 1 << 22;

    fn weights(input: u32, output: u32) -> Vec<(u32, Vec<i32>)> {
        let scale = f64::from(input) / f64::from(output);
        let width = scale.max(1.0);
        (0..output)
            .map(|i| {
                let center = (f64::from(i) + 0.5) * scale;
                let start = (center - 2.0 * width + 0.5) as u32;
                let end = input.min((center + 2.0 * width + 0.5) as u32);
                let kernel: Vec<f64> = (start..end)
                    .map(|j| {
                        let x = ((f64::from(j) + 0.5 - center) / width).abs();
                        if x < 1.0 { (1.5 * x - 2.5) * x * x + 1.0 } else { ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0 }
                    })
                    .collect();
                let total: f64 = kernel.iter().sum();
                (start, kernel.iter().map(|w| (w / total * f64::from(ONE)).round() as i32).collect())
            })
            .collect()
    }

    fn sample((start, taps): &(u32, Vec<i32>), pixel: impl Fn(u32) -> Rgb<u8>) -> Rgb<u8> {
        let mut rgb = [ONE / 2; 3];
        for (i, &weight) in taps.iter().enumerate() {
            let p = pixel(*start + i as u32);
            for c in 0..3 {
                rgb[c] += i32::from(p[c]) * weight;
            }
        }
        Rgb(rgb.map(|v| (v / ONE).clamp(0, 255) as u8))
    }

    let xs = weights(img.width(), side);
    let ys = weights(img.height(), side);
    let rows = RgbImage::from_fn(side, img.height(), |x, y| sample(&xs[x as usize], |i| *img.get_pixel(i, y)));
    RgbImage::from_fn(side, side, |x, y| sample(&ys[y as usize], |i| *rows.get_pixel(x, i)))
}

fn settings_badge(root: &Path) -> String {
    config::load(None, root, true).ok().and_then(|c| c.get("look")?.get("badge")?.as_str().map(str::to_string)).unwrap_or_default()
}

/// Flatten an arbitrary image onto opaque black RGB and center-crop to a square.
fn flatten_square(img: DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let side = w.min(h);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let mut out = RgbImage::new(side, side);
    for y in 0..side {
        for x in 0..side {
            let p = rgba.get_pixel(ox + x, oy + y);
            let a = p[3] as u32;
            let r = ((p[0] as u32 * a + 127) / 255) as u8;
            let g = ((p[1] as u32 * a + 127) / 255) as u8;
            let b = ((p[2] as u32 * a + 127) / 255) as u8;
            out.put_pixel(x, y, Rgb([r, g, b]));
        }
    }
    out
}

/// The badge in the disc of the Default looks (`cover.emblem`).
pub fn emblem(root: &Path, own: Option<&str>) -> Result<RgbImage, String> {
    let own_s = own.map(str::to_string).unwrap_or_else(|| settings_badge(root));
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !own_s.is_empty() {
        candidates.push(config::expand_tilde(&own_s));
    }
    candidates.push(root.join("assets").join("badge.png"));
    for path in candidates {
        if let Ok(img) = image::open(&path) {
            return Ok(flatten_square(img));
        }
    }
    Err(format!("no badge: {} is missing", root.join("assets").join("badge.png").display()))
}

/// Extract the song file's first video frame as RGB, falling back to the badge (`cover._art`).
pub fn art(root: &Path, song: &Path) -> Result<RgbImage, String> {
    let mut cmd = encode::quiet_command("ffmpeg");
    cmd.args(["-v", "error", "-i"]).arg(song).args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"]);
    if let Ok(out) = encode::run_with_timeout(cmd, Duration::from_secs(30))
        && !out.stdout.is_empty()
        && let Ok(img) = image::load_from_memory(&out.stdout)
    {
        return Ok(img.to_rgb8());
    }
    emblem(root, None)
}

/// Load the cropped cover of a song file (`cover.load`).
pub fn load(root: &Path, song: &Path) -> Result<RgbImage, String> {
    Ok(crop(&art(root, song)?))
}

fn cache_key(song: &Path) -> String {
    let resolved = config::real_path(song);
    let (size, _, mtime_ns) = config::stat_key(song).unwrap_or((0, 0, 0));
    let raw = format!("{}|{size}|{mtime_ns}|{CACHE_V}", resolved.display());
    let digest = Sha1::digest(raw.as_bytes());
    let mut hex = String::with_capacity(20);
    for b in &digest[..10] {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// `cover.load()` with the same `.cache/covers/<sha1>.png` disk cache as `preview.cover_art`.
pub fn cover_art_cached(root: &Path, song: &Path) -> Result<RgbImage, String> {
    let path = root.join(".cache").join("covers").join(format!("{}.png", cache_key(song)));
    if let Ok(img) = image::open(&path) {
        return Ok(img.to_rgb8());
    }
    let img = load(root, song)?;
    let mut buf = Cursor::new(Vec::new());
    if DynamicImage::ImageRgb8(img.clone()).write_to(&mut buf, ImageFormat::Png).is_ok() {
        let _ = config::write_atomic(&path, buf.get_ref());
    }
    Ok(img)
}

fn rank_filter(src: &RgbImage, w: usize, is_max: bool) -> RgbImage {
    let (wd, ht) = src.dimensions();
    let m = (w / 2) as i32;
    let raw = src.as_raw();
    let wd_u = wd as usize;
    let mut horiz = vec![0u8; raw.len()];
    horiz.par_chunks_mut(wd_u * 3).enumerate().for_each(|(y, out_row)| {
        let row_off = y * wd_u * 3;
        for x in 0..wd_u {
            let mut acc = [if is_max { 0u8 } else { 255u8 }; 3];
            for k in 0..w {
                let sx = (x as i32 + k as i32 - m).clamp(0, wd as i32 - 1) as usize;
                let idx = row_off + sx * 3;
                if is_max {
                    acc[0] = acc[0].max(raw[idx]);
                    acc[1] = acc[1].max(raw[idx + 1]);
                    acc[2] = acc[2].max(raw[idx + 2]);
                } else {
                    acc[0] = acc[0].min(raw[idx]);
                    acc[1] = acc[1].min(raw[idx + 1]);
                    acc[2] = acc[2].min(raw[idx + 2]);
                }
            }
            out_row[x * 3] = acc[0];
            out_row[x * 3 + 1] = acc[1];
            out_row[x * 3 + 2] = acc[2];
        }
    });
    let mut out = vec![0u8; raw.len()];
    out.par_chunks_mut(wd_u * 3).enumerate().for_each(|(y, out_row)| {
        for x in 0..wd_u {
            let mut acc = [if is_max { 0u8 } else { 255u8 }; 3];
            for k in 0..w {
                let sy = (y as i32 + k as i32 - m).clamp(0, ht as i32 - 1) as usize;
                let idx = (sy * wd_u + x) * 3;
                if is_max {
                    acc[0] = acc[0].max(horiz[idx]);
                    acc[1] = acc[1].max(horiz[idx + 1]);
                    acc[2] = acc[2].max(horiz[idx + 2]);
                } else {
                    acc[0] = acc[0].min(horiz[idx]);
                    acc[1] = acc[1].min(horiz[idx + 1]);
                    acc[2] = acc[2].min(horiz[idx + 2]);
                }
            }
            out_row[x * 3] = acc[0];
            out_row[x * 3 + 1] = acc[1];
            out_row[x * 3 + 2] = acc[2];
        }
    });
    RgbImage::from_raw(wd, ht, out).expect("valid dims")
}

/// Upscale a square cover with edge-limited unsharp masking in <=2x steps (`cover.enlarge`).
pub fn enlarge(sq: &RgbImage, side: u32) -> RgbImage {
    let mut img = sq.clone();
    while img.width() < side {
        let k = (side as f64 / img.width() as f64).min(2.0);
        let n = (img.width() as f64 * k).round_ties_even() as u32;
        let up = imageops::resize(&img, n, n, FilterType::Lanczos3);
        let r = 0.62 * k;
        let w = 2 * (r.ceil() as usize) + 1;
        let (soft, (lo, hi)) = rayon::join(|| imageops::blur(&up, r as f32), || rayon::join(|| rank_filter(&up, w, false), || rank_filter(&up, w, true)));
        let px = up.as_raw();
        let soft_raw = soft.as_raw();
        let lo_raw = lo.as_raw();
        let hi_raw = hi.as_raw();
        let mut out = vec![0u8; px.len()];
        out.par_chunks_mut(3).enumerate().for_each(|(i, dst)| {
            let b = i * 3;
            let span = (hi_raw[b] - lo_raw[b]).max(hi_raw[b + 1] - lo_raw[b + 1]).max(hi_raw[b + 2] - lo_raw[b + 2]) as f32;
            let t = ((span - 14.0) / 40.0).clamp(0.0, 1.0);
            let edge = t * t * (3.0 - 2.0 * t);
            for c in 0..3 {
                let a = px[b + c] as f32;
                let s = soft_raw[b + c] as f32;
                let v = a + 1.5 * edge * (a - s);
                dst[c] = v.clamp(lo_raw[b + c] as f32, hi_raw[b + c] as f32) as u8;
            }
        });
        img = RgbImage::from_raw(n, n, out).expect("valid dims");
    }
    img
}

/// Premultiplied RGBA disc sprite `(diameter_px + 2)` square (`cover.sprite`).
pub fn sprite(img: &RgbImage, diameter_px: u32, rim: f64) -> RgbaImage {
    let d = diameter_px;
    let radius = d as f64 / 2.0;
    let side = d + 2;
    let mut sq = RgbImage::new(side, side);
    let inner = imageops::resize(&square(img), d, d, FilterType::Lanczos3);
    imageops::overlay(&mut sq, &inner, 1, 1);
    let mut out = RgbaImage::new(side, side);
    for y in 0..side {
        let dy = y as f64 + 0.5 - side as f64 / 2.0;
        for x in 0..side {
            let dx = x as f64 + 0.5 - side as f64 / 2.0;
            let rr = dx.hypot(dy) / radius;
            let a = ((1.0 - rr) * radius + 0.5).clamp(0.0, 1.0);
            let t = ((rr - 0.8) / 0.2).clamp(0.0, 1.0);
            let shade = 1.0 - rim * t * t * (3.0 - 2.0 * t);
            let p = sq.get_pixel(x, y);
            let r = (p[0] as f64 / 255.0 * shade * a).clamp(0.0, 1.0);
            let g = (p[1] as f64 / 255.0 * shade * a).clamp(0.0, 1.0);
            let b = (p[2] as f64 / 255.0 * shade * a).clamp(0.0, 1.0);
            out.put_pixel(x, y, Rgba([(r * 255.0 + 0.5) as u8, (g * 255.0 + 0.5) as u8, (b * 255.0 + 0.5) as u8, (a * 255.0 + 0.5) as u8]));
        }
    }
    out
}

fn peak(h: &[f64], w: &[f64], away_from: Option<f64>) -> (f64, f64) {
    let mut raw = [0.0f64; 72];
    let tau = std::f64::consts::TAU;
    for (&hue, &wt) in h.iter().zip(w.iter()) {
        let bin = ((hue.rem_euclid(tau) / tau * 72.0) as usize) % 72;
        raw[bin] += wt;
    }
    let mut hist = [0.0f64; 72];
    for i in 0..72 {
        let at = |off: isize| raw[(i as isize + off).rem_euclid(72) as usize];
        hist[i] = at(-2) + 2.0 * at(-1) + 3.0 * at(0) + 2.0 * at(1) + at(2);
    }
    let min_gap = 60.0f64.to_radians();
    let mut best_k = 0usize;
    let mut best_v = f64::NEG_INFINITY;
    for (i, &val) in hist.iter().enumerate() {
        let centre = (i as f64 + 0.5) / 72.0 * tau;
        let v = match away_from {
            Some(af) if turn_rad(centre - af).abs() <= min_gap => 0.0,
            _ => val,
        };
        if v > best_v {
            best_v = v;
            best_k = i;
        }
    }
    let centre = (best_k as f64 + 0.5) / 72.0 * tau;
    let near_lim = 15.0f64.to_radians();
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for (&hue, &wt) in h.iter().zip(w.iter()) {
        if turn_rad(hue - centre).abs() < near_lim {
            sx += wt * hue.cos();
            sy += wt * hue.sin();
        }
    }
    (sy.atan2(sx), best_v)
}

fn percentile_linear(vals: &mut [f64], p: f64) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let idx = (p / 100.0) * (vals.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    vals[lo] + frac * (vals[hi] - vals[lo])
}

/// `(primary_hue, second_hue, shadow_hue, vividness)` in Oklab radians (`cover.hues`).
pub fn hues(img: &RgbImage) -> (f64, f64, f64, f64) {
    let small = resize_bicubic(img, 128);
    let lut = decode_lut();
    let n = (128 * 128) as usize;
    let mut ls = Vec::with_capacity(n);
    let mut cs = Vec::with_capacity(n);
    let mut hs = Vec::with_capacity(n);
    for p in small.pixels() {
        let lab = oklab([lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]);
        ls.push(lab[0]);
        cs.push(lab[1].hypot(lab[2]));
        hs.push(lab[2].atan2(lab[1]));
    }
    let any_lit_chroma = ls.iter().zip(cs.iter()).any(|(&l, &c)| l > 0.25 && c > 0.01);
    let w_lit: Vec<f64> = ls.iter().zip(cs.iter()).map(|(&l, &c)| if !any_lit_chroma || l > 0.25 { c * c * c } else { 0.0 }).collect();
    let (hp, top) = peak(&hs, &w_lit, None);
    let (mut hs2, second) = peak(&hs, &w_lit, Some(hp));
    if second < 0.25 * top {
        hs2 = hp;
    }
    let w_dark: Vec<f64> = ls.iter().zip(cs.iter()).map(|(&l, &c)| if l < 0.4 { c } else { 0.0 }).collect();
    let dark_sum: f64 = w_dark.iter().sum();
    let hb = if dark_sum > 0.0 { peak(&hs, &w_dark, None).0 } else { hp };
    let mut lit_c: Vec<f64> = ls.iter().zip(cs.iter()).filter_map(|(&l, &c)| (!any_lit_chroma || l > 0.25).then_some(c)).collect();
    let vivid = (percentile_linear(&mut lit_c, 90.0) / 0.10).clamp(0.05, 1.0);
    (hp, hs2, hb, vivid)
}

/// Five hex palette stops derived from a cover image (`cover.palette`).
pub fn palette(img: &RgbImage) -> Vec<String> {
    let (hp, hs, hb, vivid) = hues(img);
    stops_hex([hb, hb + 0.5 * turn_rad(hp - hb), hp, hs, hs], vivid)
}

/// The channel's own five palette stops (`cover.emblem_palette`).
pub fn emblem_palette() -> Vec<String> {
    stops_hex([EM_SHADOW.to_radians(), 290.0f64.to_radians(), EM_VIOLET.to_radians(), EM_CYAN.to_radians(), EM_CYAN.to_radians()], 1.0)
}

pub fn colors(art_img: &RgbImage, palette_name: &str) -> Option<Vec<String>> {
    match palette_name {
        "cover" => Some(palette(art_img)),
        "emblem" => Some(emblem_palette()),
        _ => None,
    }
}

/// Recolor the emblem to match a cover's or song's palette hues (`cover.recolor`).
pub fn recolor(img: &RgbImage, like: &RgbImage, hv: Option<(f64, f64, f64, f64)>) -> RgbImage {
    let (hp, hs, _, vivid) = hv.unwrap_or_else(|| hues(like));
    let d = turn_rad(hs - hp);
    let cy = EM_CYAN.to_radians();
    let span = (EM_VIOLET - EM_CYAN).to_radians();
    let d_clamped = d.clamp(-100.0f64.to_radians(), 100.0f64.to_radians());
    let lut = decode_lut();
    let (w, h) = img.dimensions();
    let raw = img.as_raw();
    let mut out = vec![0u8; raw.len()];
    out.par_chunks_mut(3).enumerate().for_each(|(i, dst)| {
        let b = i * 3;
        let lab = oklab([lut[raw[b] as usize], lut[raw[b + 1] as usize], lut[raw[b + 2] as usize]]);
        let l = lab[0];
        let c = lab[1].hypot(lab[2]);
        let hue = lab[2].atan2(lab[1]);
        let t = (turn_rad(hue - cy) / span).clamp(-0.3, 1.3);
        let h2 = if d.abs() > 1e-6 { hp + (1.0 - t) * d_clamped } else { hp + (t - 0.5) * 40.0f64.to_radians() };
        let lin = in_gamut_pixel(l, c * (0.25 + 0.75 * vivid), h2);
        for k in 0..3 {
            dst[k] = (lin[k].powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
        }
    });
    RgbImage::from_raw(w, h, out).expect("valid dims")
}

fn interp_sorted(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    if xp.is_empty() {
        return 0.0;
    }
    if x <= xp[0] {
        return fp[0];
    }
    if x >= xp[xp.len() - 1] {
        return fp[fp.len() - 1];
    }
    for i in 0..xp.len() - 1 {
        if x >= xp[i] && x <= xp[i + 1] {
            let span = xp[i + 1] - xp[i];
            if span <= 0.0 {
                return fp[i];
            }
            return fp[i] + (x - xp[i]) / span * (fp[i + 1] - fp[i]);
        }
    }
    fp[fp.len() - 1]
}

/// 16:9 backdrop image pulled toward `pal_colors` (`cover.backdrop`).
pub fn backdrop(img: &RgbImage, pal_colors: &[String], strength: f64, size: (u32, u32), fit: f64) -> RgbImage {
    let fill = (size.0 as f64 / img.width() as f64).max(size.1 as f64 / img.height() as f64);
    let whole = (size.0 as f64 / img.width() as f64).min(size.1 as f64 / img.height() as f64);
    let (rw, rh) = if fit > 0.0 {
        let k = fill + fit * (whole - fill);
        (((img.width() as f64 * k).round_ties_even() as u32).max(1), ((img.height() as f64 * k).round_ties_even() as u32).max(1))
    } else {
        (size.0.max((img.width() as f64 * fill).round_ties_even() as u32), size.1.max((img.height() as f64 * fill).round_ties_even() as u32))
    };
    let resized = imageops::resize(img, rw, rh, FilterType::Lanczos3);
    let cw = resized.width().min(size.0);
    let ch = resized.height().min(size.1);
    let ox = (resized.width() - cw) / 2;
    let oy = (resized.height() - ch) / 2;
    let cropped = imageops::crop_imm(&resized, ox, oy, cw, ch).to_image();

    let stops: Vec<[f64; 3]> = pal_colors.iter().map(|h| hex_lab(h)).collect();
    let sl: Vec<f64> = stops.iter().map(|s| s[0]).collect();
    let sa: Vec<f64> = stops.iter().map(|s| s[1]).collect();
    let sb: Vec<f64> = stops.iter().map(|s| s[2]).collect();
    let lut = decode_lut();
    let raw = cropped.as_raw();
    let mut px = vec![0u8; raw.len()];
    px.par_chunks_mut(3).enumerate().for_each(|(i, dst)| {
        let b = i * 3;
        let mut lab = oklab([lut[raw[b] as usize], lut[raw[b + 1] as usize], lut[raw[b + 2] as usize]]);
        let l = lab[0];
        lab[1] += strength * (interp_sorted(l, &sl, &sa) - lab[1]);
        lab[2] += strength * (interp_sorted(l, &sl, &sb) - lab[2]);
        let c = lab[1].hypot(lab[2]) * (1.0 - 0.4 * strength);
        let h = lab[2].atan2(lab[1]);
        let lin = in_gamut_pixel(l, c, h);
        for k in 0..3 {
            dst[k] = (lin[k].powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
        }
    });
    let graded = RgbImage::from_raw(cw, ch, px).expect("valid dims");
    if (cw, ch) == size {
        return graded;
    }
    let edge = |n: u32, inset: f64| -> Vec<f32> {
        if inset < 1.0 {
            return vec![1.0; n as usize];
        }
        let span = inset.min(FEATHER * size.1 as f64);
        (0..n)
            .map(|i| {
                let d = i.min(n - 1 - i) as f64 + 0.5;
                let t = (d / span).clamp(0.0, 1.0) as f32;
                t * t * (3.0 - 2.0 * t)
            })
            .collect()
    };
    let ex = edge(cw, (size.0 - cw) as f64 / 2.0);
    let ey = edge(ch, (size.1 - ch) as f64 / 2.0);
    let mut out = RgbImage::new(size.0, size.1);
    let px0 = (size.0 - cw) / 2;
    let py0 = (size.1 - ch) / 2;
    for y in 0..ch {
        for x in 0..cw {
            let m = ey[y as usize] * ex[x as usize];
            let p = graded.get_pixel(x, y);
            out.put_pixel(px0 + x, py0 + y, Rgb([(p[0] as f32 * m + 0.5) as u8, (p[1] as f32 * m + 0.5) as u8, (p[2] as f32 * m + 0.5) as u8]));
        }
    }
    out
}

/// Detect evenly spaced dark gaps in a bank of LEDs above and below a wordmark (`cover._stacked_bars`).
pub fn stacked_bars(mark: &RgbImage) -> bool {
    let gray = imageops::resize(&DynamicImage::ImageRgb8(mark.clone()).to_luma8(), 512, 512, FilterType::Lanczos3);
    let mut profile = [0.0f64; 512];
    for (y, row) in profile.iter_mut().enumerate() {
        let mut sum = 0.0f64;
        for x in 200..312 {
            let Luma([v]) = *gray.get_pixel(x, y as u32);
            sum += v as f64;
        }
        *row = sum / 112.0;
    }
    for (start, end) in [(119usize, 207usize), (305usize, 393usize)] {
        let rows = &profile[start..end];
        let gap: Vec<f64> = (0..rows.len() - 6).map(|i| rows[i].min(rows[i + 6]) - rows[i + 3]).collect();
        let mut troughs = Vec::new();
        for i in 1..gap.len() - 1 {
            if gap[i] > 15.0 && gap[i] > gap[i - 1] && gap[i] >= gap[i + 1] {
                troughs.push(i);
            }
        }
        let good = troughs
            .windows(2)
            .filter(|w| {
                let d = w[1] - w[0];
                (5..=11).contains(&d)
            })
            .count();
        if good < 5 {
            return false;
        }
    }
    true
}

/// True if the badge has an equalizer printed above and below its wordmark (`cover.has_equalizer`).
pub fn has_equalizer(root: &Path, badge: Option<&str>) -> bool {
    emblem(root, badge).map(|img| stacked_bars(&img)).unwrap_or(false)
}

/// Sample median bright ink color on each side of the badge (`cover._meter_colors`).
pub fn meter_colors(mark: &RgbImage) -> ([f64; 3], [f64; 3]) {
    let small = imageops::resize(mark, 256, 256, FilterType::Triangle);
    let ink = |cols: std::ops::Range<u32>| -> [f64; 3] {
        let mut bank = Vec::new();
        let mut peaks = Vec::new();
        for y in 58..106 {
            for x in cols.clone() {
                let p = small.get_pixel(x, y);
                bank.push([p[0] as f64, p[1] as f64, p[2] as f64]);
                peaks.push(p[0].max(p[1]).max(p[2]) as f64);
            }
        }
        let mut sorted = peaks.clone();
        let thresh = percentile_linear(&mut sorted, 93.0);
        let mut ch = [Vec::new(), Vec::new(), Vec::new()];
        for (rgb, pk) in bank.into_iter().zip(peaks) {
            if pk >= thresh {
                ch[0].push(rgb[0]);
                ch[1].push(rgb[1]);
                ch[2].push(rgb[2]);
            }
        }
        ch.map(|mut v| {
            if v.is_empty() {
                return 0.0;
            }
            percentile_linear(&mut v, 50.0) / 255.0
        })
    };
    (ink(70..123), ink(140..198))
}

fn round_n(x: f64, digits: i32) -> f64 {
    let scale = 10.0f64.powi(digits);
    (x * scale).round_ties_even() / scale
}

/// Validate and compact a song's own colors table (`cover.tuning`).
pub fn tuning(root: &Path, given: Option<&Value>) -> Result<Option<Value>, String> {
    let Some(val) = given else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    let Some(obj) = val.as_object() else {
        return Err("a song's colors must be a table".to_string());
    };
    let allowed: HashSet<&str> = ["from", "hue", "vivid", "stops", "badge", "equalizer", "react", "fit", "vignette", "brightness"].into_iter().collect();
    let mut unknown: Vec<&str> = obj.keys().filter(|k| !allowed.contains(k.as_str())).map(String::as_str).collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        return Err(format!("a song's colors have no '{}': from, hue, vivid, stops, badge, equalizer, react, fit, vignette or brightness", unknown[0]));
    }
    let mut out = Map::new();
    if let Some(src_v) = obj.get("from")
        && !src_v.is_null()
    {
        let pals = scenes::palette_hex(root)?;
        let Some(src) = src_v.as_str() else {
            let names: Vec<&str> = pals.keys().map(String::as_str).collect();
            return Err(format!("colors from \"{src_v}\": cover, emblem or one of {}", names.join(", ")));
        };
        if !matches!(src, "cover" | "emblem") && !pals.contains_key(src) {
            let names: Vec<&str> = pals.keys().map(String::as_str).collect();
            return Err(format!("colors from \"{src}\": cover, emblem or one of {}", names.join(", ")));
        }
        out.insert("from".to_string(), Value::String(src.to_string()));
    }
    for (key, lo, hi, same) in
        [("hue", -180.0, 180.0, 0.0), ("vivid", 0.0, 2.0, 1.0), ("fit", 0.0, 1.0, 0.0), ("vignette", 0.0, 2.0, 1.0), ("brightness", 0.0, 2.0, 1.0)]
    {
        if let Some(v) = obj.get(key) {
            let num = v.as_f64().ok_or_else(|| format!("\"{key}\" must be a number from {lo} to {hi}"))?;
            if !(lo..=hi).contains(&num) {
                return Err(format!("\"{key}\" must be a number from {lo} to {hi}"));
            }
            let r = round_n(num, 3);
            if r != same {
                out.insert(key.to_string(), serde_json::json!(r));
            }
        }
    }
    if let Some(stops_v) = obj.get("stops")
        && !stops_v.is_null()
    {
        let arr = stops_v.as_array().filter(|a| a.len() == 5).ok_or_else(|| "\"stops\" must be five colors, \"#rrggbb\" or null each".to_string())?;
        let mut parsed = Vec::with_capacity(5);
        let mut any = false;
        for s in arr {
            if s.is_null() {
                parsed.push(Value::Null);
            } else if let Some(hs) = s.as_str()
                && parse_hex(hs).is_some()
            {
                any = true;
                parsed.push(Value::String(hs.to_lowercase()));
            } else {
                return Err("\"stops\" must be five colors, \"#rrggbb\" or null each".to_string());
            }
        }
        if any {
            out.insert("stops".to_string(), Value::Array(parsed));
        }
    }
    if let Some(badge_v) = obj.get("badge")
        && !badge_v.is_null()
    {
        let bs = badge_v
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 1024)
            .ok_or_else(|| "\"badge\" must be \"cover\", \"waveform\" or a picture's path".to_string())?;
        out.insert("badge".to_string(), Value::String(bs.to_string()));
    }
    if let Some(react_v) = obj.get("react")
        && !react_v.is_null()
    {
        let robj = react_v.as_object().ok_or_else(|| "\"react\" must be a table: camera, kick_light, flash".to_string())?;
        let mut bad: Vec<&str> = robj.keys().filter(|k| !REACTIONS.contains(&k.as_str())).map(String::as_str).collect();
        if !bad.is_empty() {
            bad.sort_unstable();
            return Err(format!("\"react\" has no '{}': camera, kick_light or flash", bad[0]));
        }
        let mut mine = Map::new();
        for key in REACTIONS {
            let Some(v) = robj.get(key) else { continue };
            if v.is_null() {
                continue;
            }
            let num = v.as_f64().ok_or_else(|| format!("\"react\" {key} must be a number from 0 to 2"))?;
            if !(0.0..=2.0).contains(&num) {
                return Err(format!("\"react\" {key} must be a number from 0 to 2"));
            }
            mine.insert(key.to_string(), serde_json::json!(round_n(num, 2)));
        }
        if !mine.is_empty() {
            out.insert("react".to_string(), Value::Object(mine));
        }
    }
    if let Some(eq_v) = obj.get("equalizer") {
        let eq = eq_v.as_bool().ok_or_else(|| "\"equalizer\" must be true or false".to_string())?;
        if eq {
            out.insert("equalizer".to_string(), Value::Bool(true));
        }
    }
    Ok((!out.is_empty()).then_some(Value::Object(out)))
}

pub fn recolored(t: Option<&Value>) -> bool {
    t.and_then(Value::as_object)
        .map(|o| o.keys().any(|k| !matches!(k.as_str(), "badge" | "equalizer" | "react" | "fit" | "vignette" | "brightness")))
        .unwrap_or(false)
}

pub fn framing(t: Option<&Value>) -> (f64, f64, f64) {
    let o = t.and_then(Value::as_object);
    let fit = o.and_then(|m| m.get("fit")).and_then(Value::as_f64).unwrap_or(0.0);
    let vig = o.and_then(|m| m.get("vignette")).and_then(Value::as_f64).unwrap_or(1.0);
    let bri = o.and_then(|m| m.get("brightness")).and_then(Value::as_f64).unwrap_or(1.0);
    (fit, vig, bri)
}

pub fn reacting(settings: Option<&Value>, t: Option<&Value>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    if let Some(obj) = settings.and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(n) = v.as_f64() {
                out.insert(k.clone(), n);
            }
        }
    }
    if let Some(obj) = t.and_then(|x| x.get("react")).and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(n) = v.as_f64() {
                out.insert(k.clone(), n);
            }
        }
    }
    out
}

pub fn song_tuning(root: &Path, cfg: &Value, title: &str) -> Option<Value> {
    let raw = cfg.get("colors")?.get(title)?;
    match tuning(root, Some(raw)) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("warning: {title}: its own colors are not used ({e})");
            None
        }
    }
}

/// Five hex colors after applying a song's tuning (`cover.tune`).
pub fn tune(base: &[String], t: Option<&Value>) -> Vec<String> {
    let Some(obj) = t.and_then(Value::as_object) else {
        return base.iter().map(|h| h.to_lowercase()).collect();
    };
    let turn = obj.get("hue").and_then(Value::as_f64).unwrap_or(0.0).to_radians();
    let vivid = obj.get("vivid").and_then(Value::as_f64).unwrap_or(1.0);
    let picked = obj.get("stops").and_then(Value::as_array);
    base.iter()
        .enumerate()
        .map(|(i, hx)| {
            if let Some(mine) = picked.and_then(|a| a.get(i)).and_then(Value::as_str) {
                return mine.to_lowercase();
            }
            if turn == 0.0 && vivid == 1.0 {
                return hx.to_lowercase();
            }
            let lab = hex_lab(hx);
            fit_hex(lab[0], lab[1].hypot(lab[2]) * vivid, lab[2].atan2(lab[1]) + turn, 0.98, 120, 1e-4)
        })
        .collect()
}

pub fn look_colors(root: &Path, art_img: &RgbImage, palette_name: &str, t: Option<&Value>) -> Result<(String, Vec<String>), String> {
    let name = t.and_then(|v| v.get("from")).and_then(Value::as_str).unwrap_or(palette_name).to_string();
    let base = match colors(art_img, &name) {
        Some(c) => c,
        None => {
            let pals = scenes::palette_hex(root)?;
            pals.get(&name)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .ok_or_else(|| format!("unknown palette \"{name}\""))?
        }
    };
    Ok((name, tune(&base, t)))
}

pub fn palette_hues(cols: &[String]) -> (f64, f64, f64, f64) {
    let lab: Vec<[f64; 3]> = cols.iter().map(|h| hex_lab(h)).collect();
    let hp = lab[2][2].atan2(lab[2][1]);
    let mut hs = lab[3][2].atan2(lab[3][1]);
    let hb = lab[0][2].atan2(lab[0][1]);
    if turn_rad(hs - hp).abs() < 3.0f64.to_radians() {
        hs = hp;
    }
    let vivid = (lab[2][1].hypot(lab[2][2]) / LC[2].1).clamp(0.05, 2.0);
    (hp, hs, hb, vivid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
    }

    #[test]
    fn bicubic_matches_pillow_on_sharp_edges() {
        let image = RgbImage::from_fn(7, 7, |x, y| {
            let i = 7 * y + x;
            Rgb([(i * 71) as u8, (i * 39) as u8, if i % 3 == 0 { 255 } else { 0 }])
        });
        let expected = [108, 40, 81, 136, 131, 85, 109, 205, 91, 110, 79, 85, 155, 175, 85, 118, 129, 85, 164, 122, 91, 132, 176, 85, 84, 60, 81];
        assert_eq!(resize_bicubic(&image, 3).as_raw(), &expected);
    }

    #[test]
    fn tune_matches_ui_colors_test_vector() {
        let base: Vec<String> = ["#05061a", "#1b2f8f", "#19c8ff", "#8a4dff", "#ff4de1"].iter().map(|s| s.to_string()).collect();
        let own = json!({ "hue": 40.0, "vivid": 1.5, "stops": [null, null, null, "#123456", null] });
        assert_eq!(tune(&base, Some(&own)), ["#0f0016", "#540b80", "#96b4fe", "#123456", "#ff6c7e"]);
        assert_eq!(tune(&base, None), base);
    }

    #[test]
    fn tuning_validates_and_compacts() {
        let root = repo_root();
        assert_eq!(tuning(&root, Some(&json!({"hue": 0, "vivid": 1, "fit": 0, "vignette": 1, "brightness": 1}))).unwrap(), None);
        assert!(tuning(&root, Some(&json!({"bogus": 1}))).is_err());
        assert!(tuning(&root, Some(&json!({"hue": 999}))).is_err());
        assert!(tuning(&root, Some(&json!({"stops": ["#fff"]}))).is_err());
        assert!(tuning(&root, Some(&json!({"react": {"camera": 3.0}}))).is_err());
        let ok = tuning(&root, Some(&json!({"from": "ember", "hue": 12.3456, "react": {"camera": 1.0}}))).unwrap().unwrap();
        assert_eq!(ok, json!({"from": "ember", "hue": 12.346, "react": {"camera": 1.0}}));
    }

    #[test]
    fn real_badge_has_no_equalizer() {
        assert!(!has_equalizer(&repo_root(), None));
    }

    #[test]
    fn emblem_palette_has_five_hex_colors() {
        let ep = emblem_palette();
        assert_eq!(ep.len(), 5);
        assert!(ep.iter().all(|h| parse_hex(h).is_some()));
    }
}
