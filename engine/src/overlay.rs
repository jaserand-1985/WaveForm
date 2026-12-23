//! The title card: song title and artist in the bottom left corner (port of `stviz/overlay.py`). And the title once more, for
//! under the owner's logo at the end (`logo.rs`): both are in one picture, which the final pass shows by halves.

use std::path::Path;

use image::{GrayImage, Luma, Rgba, RgbaImage};

use crate::font::{BAHNSCHRIFT, File, Font};
use crate::pillow::gaussian_blur;

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Where the title under the logo is, as a share of the height. The final pass takes the picture's upper part to end at 0.72.
const UNDER: f64 = 0.660;

/// As large as the frame, with premultiplied alpha, transparent except in the corner. Without an artist the title is alone
/// there. With `credits` it is in the middle too, in the upper half.
pub fn title_card(w: u32, h: u32, title: &str, artist: &str, font: &str, credits: bool) -> Result<RgbaImage, String> {
    let (wide, high) = (f64::from(w), f64::from(h));
    let share = |k: f64, of: f64| (k * of).round_ties_even() as i32;
    let path = [font, BAHNSCHRIFT].into_iter().find(|p| !p.is_empty() && Path::new(p).exists()).ok_or("no font for the title")?;
    let file = File::open(Path::new(path))?;
    let at = |size: i32| Font::new(&file, size.max(1) as u32, "");
    // Long titles shrink to fit.
    let mut size = share(0.044, high);
    let mut large = at(size)?;
    while size > 8 && large.length(title) > 0.60 * wide {
        size -= 1;
        large = at(size)?;
    }
    let small = at(share(0.019, high))?;
    let (left, bottom, gap) = (share(0.045, wide), share(0.91, high), share(0.012, high));

    // Everything white goes into one picture, the bottom line first: artist, rule, title.
    let mut mask = GrayImage::new(w, h);
    let spaced = |mask: &mut GrayImage, font: &Font, mut x: f64, y: i32, words: &str, light: u8| {
        for ch in words.to_uppercase().chars() {
            let ch = ch.to_string();
            font.draw(mask, x, y, &ch, light);
            x += font.length(&ch) + 0.25 * f64::from(font.size);
        }
        x - 0.25 * f64::from(font.size)
    };
    let mut foot = bottom;
    if !artist.trim().is_empty() {
        let top = bottom - small.bottom("A");
        spaced(&mut mask, &small, f64::from(left), top, artist, 178);
        let rule = top - gap;
        for y in rule..rule + share(2. / 1440., high).max(1) {
            for x in left..=left + share(0.07, wide) {
                if let Some(p) = mask.get_pixel_mut_checked(x as u32, y as u32) {
                    *p = Luma([153]);
                }
            }
        }
        foot = rule - gap;
    }
    large.draw(&mut mask, f64::from(left), foot - large.bottom(title), title, 255);
    if credits {
        let mut size = share(0.027, high);
        let mut line = at(size)?;
        let long = |font: &Font| spaced(&mut GrayImage::new(1, 1), font, 0., 0, title, 0);
        while size > 6 && long(&line) > 0.62 * wide {
            size -= 1;
            line = at(size)?;
        }
        // Capitals are about 0.7 of their size high.
        let top = share(UNDER, high) + size * 7 / 20 - line.bottom("A");
        spaced(&mut mask, &line, (wide - long(&line)) / 2., top, title, 226);
    }

    let solid = GrayImage::from_fn(w, h, |x, y| Luma([if mask.get_pixel(x, y).0[0] > 0 { 255 } else { 0 }]));
    let shadow = gaussian_blur(&solid, (0.006 * high) as f32);
    // A dark corner too: ink, ridgeline, smoke and cubes put light there, and no shadow saves white text on that.
    let across: Vec<f64> = (0..w).map(|x| 1. - smoothstep(0.10 * wide, 0.62 * wide, f64::from(x))).collect();
    let down: Vec<f64> = (0..h).map(|y| smoothstep(0.74 * high, 0.96 * high, f64::from(y))).collect();
    let byte = |v: f64| (v.clamp(0., 1.) * 255. + 0.5) as u8;
    Ok(RgbaImage::from_fn(w, h, |x, y| {
        let text = f32::from(mask.get_pixel(x, y).0[0]) / 255.;
        let shade = f32::from(shadow.get_pixel(x, y).0[0]) / 255. * 0.55;
        let corner = 0.42 * across[x as usize] * down[y as usize];
        // One over the other. The shades are black, so they add to the alpha only.
        let alpha = f64::from(shade) + corner * f64::from(1. - shade);
        let white = byte(f64::from(text));
        Rgba([white, white, white, byte(f64::from(text) + alpha * f64::from(1. - text))])
    }))
}

/// Opacity of the card at time `t`. "intro": in at 1.0 to 2.2 s, out at 8.0 to 9.5 s. "always": stays in.
pub fn title_alpha(t: f64, mode: &str) -> f64 {
    if mode == "off" {
        return 0.;
    }
    let rise = smoothstep(1., 2.2, t);
    if mode == "always" { rise } else { rise * (1. - smoothstep(8., 9.5, t)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_comes_and_goes() {
        assert_eq!([0.5, 5., 10.].map(|t| title_alpha(t, "off")), [0.; 3]);
        assert_eq!([0.5, 5., 10.].map(|t| title_alpha(t, "intro")), [0., 1., 0.]);
        assert_eq!([0.5, 5., 10.].map(|t| title_alpha(t, "always")), [0., 1., 1.]);
        assert!((title_alpha(1.6, "intro") - 0.5).abs() < 1e-12);
    }

    #[test]
    #[cfg(windows)]
    fn a_long_title_stays_within_its_share() {
        let title = "A very long title that goes on and on and on, much further than any card has room for";
        let card = title_card(640, 360, title, "Artist", "", false).unwrap();
        let white = |x: u32| (0..360).any(|y| card.get_pixel(x, y).0[0] > 200);
        assert!((0..640).filter(|&x| white(x)).max().unwrap() < 29 + 384);
        assert_eq!(card.get_pixel(639, 0).0, [0; 4]);
    }
}
