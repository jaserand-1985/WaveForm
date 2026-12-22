//! Album cover processing, Oklab palette extraction, and per-song color tuning (port of `stviz/cover.py`).

use std::collections::{BTreeMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use image::imageops;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use rayon::prelude::*;
use serde_json::{Map, Value};
use sha1::{Digest, Sha1};

use crate::config;
use crate::encode;
use crate::pillow::{self, Filter};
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

/// Pillow's default RGB resize, square.
pub fn resize_bicubic(img: &RgbImage, side: u32) -> RgbImage {
    pillow::resize(img, side, side, Filter::Bicubic)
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
        let up = pillow::resize(&img, n, n, Filter::Lanczos);
        let r = 0.62 * k;
        let w = 2 * (r.ceil() as usize) + 1;
        let (soft, (lo, hi)) =
            rayon::join(|| pillow::gaussian_blur(&up, r as f32), || rayon::join(|| rank_filter(&up, w, false), || rank_filter(&up, w, true)));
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
    let inner = pillow::resize(&square(img), d, d, Filter::Lanczos);
    imageops::replace(&mut sq, &inner, 1, 1);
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
            let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let [r, g, b] = p.0.map(|v| byte(f64::from(f32::from(v) / 255.0) * shade * a));
            out.put_pixel(x, y, Rgba([r, g, b, byte(a)]));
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

/// `np.interp` of one value over increasing `xp`.
fn interp(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    let j = xp.partition_point(|v| *v <= x);
    if j == 0 {
        return fp[0];
    }
    if j == xp.len() || xp[j - 1] == x {
        return fp[j - 1];
    }
    (fp[j] - fp[j - 1]) / (xp[j] - xp[j - 1]) * (x - xp[j - 1]) + fp[j - 1]
}

/// Move each pixel's color `strength` of the way to the color of its lightness among `colors` (darkest first), keeping
/// its lightness (`cover._toward`). A backdrop is then calmed a little. With `vivid` the chroma is blended on its own,
/// so a color from the other side of the wheel does not pass through grey.
fn toward(img: &RgbImage, colors: &[String], strength: f64, vivid: bool) -> RgbImage {
    let stops: Vec<[f64; 3]> = colors.iter().map(|h| hex_lab(h)).collect();
    let [sl, sa, sb] = [0, 1, 2].map(|k| stops.iter().map(|s| s[k]).collect::<Vec<f64>>());
    let lut = decode_lut();
    let mut out = img.clone();
    out.par_chunks_mut(3).for_each(|px| {
        let [l, a, b] = oklab([0, 1, 2].map(|k| lut[px[k] as usize]));
        let (ta, tb) = (interp(l, &sl, &sa), interp(l, &sl, &sb));
        let (na, nb) = (a + strength * (ta - a), b + strength * (tb - b));
        let c = if vivid {
            let mine = a.hypot(b);
            mine + strength * (ta.hypot(tb) - mine)
        } else {
            na.hypot(nb) * (1.0 - 0.4 * strength)
        };
        for (v, light) in px.iter_mut().zip(in_gamut_pixel(l, c, nb.atan2(na))) {
            *v = (light.powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
        }
    });
    out
}

/// A picture laid into a look's five colors, each pixel's lightness kept (`cover.tint`).
pub fn tint(img: &RgbImage, colors: &[String], strength: f64) -> RgbImage {
    let mut stops = colors.to_vec();
    stops.sort_by(|a, b| hex_lab(a)[0].total_cmp(&hex_lab(b)[0]));
    toward(img, &stops, strength, true)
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
    let resized = pillow::resize(img, rw, rh, Filter::Lanczos);
    let cw = resized.width().min(size.0);
    let ch = resized.height().min(size.1);
    let ox = (resized.width() - cw) / 2;
    let oy = (resized.height() - ch) / 2;
    let cropped = imageops::crop_imm(&resized, ox, oy, cw, ch).to_image();

    let graded = toward(&cropped, pal_colors, strength, false);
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
    let gray = pillow::resize(&pillow::grey(mark), 512, 512, Filter::Lanczos);
    let mut profile = [0.0f64; 512];
    for (y, row) in profile.iter_mut().enumerate() {
        let mut sum = 0.0f64;
        for x in 200..312 {
            sum += f64::from(gray.get_pixel(x, y as u32).0[0]);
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
    let small = pillow::resize(mark, 256, 256, Filter::Box);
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

/// How a look dresses a song's cover. `new` fills it from the merged settings and the song's own colors.
pub struct Dress<'a> {
    /// Where the look's colors come from: "cover", "emblem" or a name in `palettes.json`.
    pub palette: &'a str,
    /// The look's five colors. `None` works them out from `palette`.
    pub colors: Option<&'a [String]>,
    /// `colors` are the song's own, so the badge takes them whatever their source.
    pub tuned: bool,
    /// Settings' badge: a picture's path, or "" for WaveForm's.
    pub badge: &'a str,
    /// The song's own choice for its middle: "cover", "waveform" or a picture's path.
    pub disc: Option<&'a str>,
    /// Let a printed equalizer on the badge play the music.
    pub equalizer: bool,
    /// How much of the cover a backdrop shows, 0 to 1.
    pub fit: f64,
    /// A badge takes the look's colors.
    pub badge_recolor: bool,
    /// The cover in the middle takes the look's colors.
    pub cover_recolor: bool,
}

/// The disc's picture and how the engine lights it.
pub struct Middle {
    pub sprite: RgbaImage,
    /// 0: none, 1: the look lights the badge, 2: its printed equalizer plays.
    pub badge_light: u8,
    /// Ink on the left and right of a badge whose equalizer plays.
    pub meter_colors: Option<([f64; 3], [f64; 3])>,
}

impl<'a> Dress<'a> {
    pub fn new(cfg: &'a Value, own: Option<&'a Value>, palette: &'a str, colors: Option<&'a [String]>) -> Self {
        let look = |key: &str| cfg.get("look").and_then(|l| l.get(key));
        let of_song = |key: &str| own.and_then(|o| o.get(key));
        Self {
            palette,
            colors: colors.filter(|c| !c.is_empty()),
            tuned: recolored(own),
            badge: look("badge").and_then(Value::as_str).unwrap_or(""),
            disc: of_song("badge").and_then(Value::as_str),
            equalizer: of_song("equalizer").and_then(Value::as_bool).unwrap_or(false),
            fit: framing(own).0,
            badge_recolor: look("badge_recolor").and_then(Value::as_bool).unwrap_or(true),
            cover_recolor: look("cover_recolor").and_then(Value::as_bool).unwrap_or(false),
        }
    }

    fn the_colors(&self, root: &Path, art: &RgbImage) -> Result<Vec<String>, String> {
        self.colors.map_or_else(|| look_colors(root, art, self.palette, None).map(|(_, c)| c), |c| Ok(c.to_vec()))
    }

    /// What tells one dyeing of a picture from another.
    fn dye(&self) -> String {
        format!("{} {} {:?}", self.palette, self.tuned, self.colors)
    }

    /// The song's cover as this look shows it. Its own colors only calm it, others take it most of the way.
    fn the_cover(&self, root: &Path, art: &Rc<RgbImage>, closet: &mut Closet) -> Result<(String, Rc<RgbImage>), String> {
        if !self.cover_recolor {
            return Ok((String::new(), art.clone()));
        }
        let strength = if self.palette == "cover" && !self.tuned { 0.25 } else { 0.75 };
        let key = format!("cover {}", self.dye());
        let made = closet.pictures.get(&key, || Ok(tint(art, &self.the_colors(root, art)?, strength)))?;
        Ok((key, made))
    }

    fn the_badge(&self, root: &Path, art: &RgbImage, badge: &str, closet: &mut Closet) -> Result<(String, Rc<RgbImage>), String> {
        let as_it_is = !self.badge_recolor || (self.palette == "emblem" && !self.tuned);
        let key = format!("badge {badge} {}", if as_it_is { String::new() } else { self.dye() });
        let make = || {
            let mark = emblem(root, Some(badge))?;
            if as_it_is {
                return Ok(mark);
            }
            let hues = match self.colors {
                Some(own) if self.tuned => Some(palette_hues(own)),
                _ if self.palette == "cover" => None,
                _ => Some(palette_hues(&self.the_colors(root, art)?)),
            };
            Ok(recolor(&mark, art, hues))
        };
        let made = closet.pictures.get(&key, make)?;
        Ok((key, made))
    }

    /// The picture behind the scene and the disc's picture `px` pixels across, for a scene's `meta` (`cover.dress`).
    /// The Default looks (`"disc_art": "emblem"`) get the cover as a backdrop and a badge in the disc. Every other world
    /// gets the cover's square, enlarged, and the cover in the disc unless the song picks a badge.
    pub fn pictures(&self, root: &Path, art: &Rc<RgbImage>, meta: &Value, px: u32, closet: &mut Closet) -> Result<(Rc<RgbImage>, Rc<Middle>), String> {
        const SIDE: u32 = 2560;
        let plain = |sprite| Middle { sprite, badge_light: 0, meter_colors: None };
        let is = |key: &str, value: &str| meta.get(key).and_then(Value::as_str) == Some(value);
        let picked = self.disc.map(|d| if d == "waveform" { "" } else { d });
        let the_disc = |(key, pic): &(String, Rc<RgbImage>), rim: f64, closet: &mut Closet| {
            closet.middles.get(&format!("{px} {rim} {key}"), || Ok(plain(sprite(pic, px, rim))))
        };
        let large = |(key, pic): &(String, Rc<RgbImage>), closet: &mut Closet| closet.pictures.get(&format!("large {key}"), || Ok(enlarge(&square(pic), SIDE)));

        if !is("disc_art", "emblem") {
            let Some(badge) = picked.filter(|d| *d != "cover") else {
                let pic = self.the_cover(root, art, closet)?;
                return Ok((large(&pic, closet)?, the_disc(&pic, 0.3, closet)?));
            };
            let mark = self.the_badge(root, art, badge, closet)?;
            // A world that paints the cover itself paints the badge in its place. One with a disc keeps the cover behind it.
            let behind = if is("cover", "world") { mark.clone() } else { self.the_cover(root, art, closet)? };
            return Ok((large(&behind, closet)?, the_disc(&mark, 0., closet)?));
        }

        let own = self.palette != "cover";
        let behind = closet.pictures.get(&format!("backdrop {own} {:?} {}", self.colors, self.fit), || {
            let colors = self.colors.map_or_else(|| if own { emblem_palette() } else { palette(art) }, <[String]>::to_vec);
            Ok(backdrop(art, &colors, if own { 0.75 } else { 0.25 }, (1920, 1080), self.fit))
        })?;
        if picked == Some("cover") {
            let pic = self.the_cover(root, art, closet)?;
            return Ok((behind, the_disc(&pic, 0.3, closet)?));
        }
        let (key, mark) = self.the_badge(root, art, picked.unwrap_or(self.badge), closet)?;
        let has = |key: &str| meta.get(key).and_then(Value::as_bool).unwrap_or(false);
        let (lit, plays) = (has("disc_light"), self.equalizer && (has("disc_light") || has("disc_meter")));
        let middle = closet.middles.get(&format!("{px} {lit} {plays} {key}"), || {
            let mut middle = plain(sprite(&mark, px, 0.0));
            if plays && stacked_bars(&mark) {
                middle.badge_light = 2;
                middle.meter_colors = Some(meter_colors(&mark));
            } else if lit {
                middle.badge_light = 1;
            }
            Ok(middle)
        })?;
        Ok((behind, middle))
    }
}

/// Pictures by what they were made from. The ones used last stay.
struct Shelf<T>(Vec<(String, Rc<T>)>);

impl<T> Shelf<T> {
    const ROOM: usize = 8;

    fn get(&mut self, key: &str, make: impl FnOnce() -> Result<T, String>) -> Result<Rc<T>, String> {
        let kept = self.0.iter().position(|(k, _)| k == key).map(|i| self.0.remove(i).1);
        let picture = kept.map_or_else(|| make().map(Rc::new), Ok)?;
        self.0.push((key.to_string(), picture.clone()));
        if self.0.len() > Self::ROOM {
            self.0.remove(0);
        }
        Ok(picture)
    }
}

/// The pictures made of one cover so far. Hand the same one to `Dress::pictures` for every look of a song: each picture
/// takes a tenth of a second or more. A new cover needs a new closet.
pub struct Closet {
    pictures: Shelf<RgbImage>,
    middles: Shelf<Middle>,
}

impl Default for Closet {
    fn default() -> Self {
        Self { pictures: Shelf(Vec::new()), middles: Shelf(Vec::new()) }
    }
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
