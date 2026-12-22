//! Pillow's own 8-bit resize, Gaussian blur and grey conversion. A look's pictures are made with these in Python, and
//! the `image` crate's versions round differently, which shows on sharp edges once a cover is enlarged.

use image::{GrayImage, ImageBuffer, Luma, Pixel, RgbImage};
use jpeg_encoder::{ChromaSubsamplingMethod, ColorType, Encoder, SamplingFactor};
use rayon::prelude::*;

/// RGB as a JPEG with half the color resolution each way, as Pillow saves one.
pub fn jpeg(rgb: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let side = |n: u32| u16::try_from(n).map_err(|e| e.to_string());
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
    encoder.set_chroma_subsampling_method(ChromaSubsamplingMethod::Average);
    encoder.encode(rgb, side(width)?, side(height)?, ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Box,
    Bicubic,
    Lanczos,
}

impl Filter {
    fn support(self) -> f64 {
        match self {
            Self::Box => 0.5,
            Self::Bicubic => 2.0,
            Self::Lanczos => 3.0,
        }
    }

    fn at(self, x: f64) -> f64 {
        fn sinc(x: f64) -> f64 {
            if x == 0.0 {
                return 1.0;
            }
            let x = x * std::f64::consts::PI;
            x.sin() / x
        }
        match self {
            Self::Box => f64::from(x > -0.5 && x <= 0.5),
            Self::Bicubic => {
                let x = x.abs();
                if x < 1.0 {
                    (1.5 * x - 2.5) * x * x + 1.0
                } else if x < 2.0 {
                    (((x - 5.0) * x + 8.0) * x - 4.0) * -0.5
                } else {
                    0.0
                }
            }
            Self::Lanczos if (-3.0..3.0).contains(&x) => sinc(x) * sinc(x / 3.0),
            Self::Lanczos => 0.0,
        }
    }
}

const PRECISION: u32 = 22;

/// For each output pixel, the first input pixel it reads and the fixed-point weights from there.
fn taps(input: u32, output: u32, filter: Filter) -> Vec<(usize, Vec<i32>)> {
    let scale = f64::from(input) / f64::from(output);
    let wide = scale.max(1.0);
    let support = filter.support() * wide;
    (0..output)
        .map(|i| {
            let centre = (f64::from(i) + 0.5) * scale;
            let start = (centre - support + 0.5) as u32;
            let end = input.min((centre + support + 0.5) as u32);
            let kernel: Vec<f64> = (start..end).map(|j| filter.at((f64::from(j) - centre + 0.5) * (1.0 / wide))).collect();
            let total: f64 = kernel.iter().sum();
            let fixed = kernel.iter().map(|w| if total == 0.0 { *w } else { w / total } * f64::from(1u32 << PRECISION));
            (start as usize, fixed.map(|w| w.round() as i32).collect())
        })
        .collect()
}

fn rounded(sum: i32) -> u8 {
    (sum >> PRECISION).clamp(0, 255) as u8
}

/// `Image.resize`: across, then down, with the rows between the two rounded to bytes.
pub fn resize<P: Pixel<Subpixel = u8>>(img: &ImageBuffer<P, Vec<u8>>, width: u32, height: u32, filter: Filter) -> ImageBuffer<P, Vec<u8>> {
    let ch = P::CHANNEL_COUNT as usize;
    let half = 1i32 << (PRECISION - 1);
    let stride = width as usize * ch;
    let across = if width == img.width() {
        img.as_raw().clone()
    } else {
        let taps = taps(img.width(), width, filter);
        let mut out = vec![0u8; stride * img.height() as usize];
        out.par_chunks_mut(stride).zip(img.as_raw().par_chunks(img.width() as usize * ch)).for_each(|(row, src)| {
            for (px, (start, weights)) in row.chunks_mut(ch).zip(&taps) {
                for (c, v) in px.iter_mut().enumerate() {
                    let read = src[start * ch + c..].iter().step_by(ch);
                    *v = rounded(weights.iter().zip(read).fold(half, |sum, (w, &p)| sum + w * i32::from(p)));
                }
            }
        });
        out
    };
    let down = if height == img.height() {
        across
    } else {
        let taps = taps(img.height(), height, filter);
        let mut out = vec![0u8; stride * height as usize];
        out.par_chunks_mut(stride).zip(&taps).for_each(|(row, (start, weights))| {
            let mut sums = vec![half; stride];
            for (w, src) in weights.iter().zip(across.chunks(stride).skip(*start)) {
                for (sum, &p) in sums.iter_mut().zip(src) {
                    *sum += w * i32::from(p);
                }
            }
            for (v, sum) in row.iter_mut().zip(sums) {
                *v = rounded(sum);
            }
        });
        out
    };
    ImageBuffer::from_raw(width, height, down).expect("the buffer has the new size")
}

/// One pass of Pillow's box blur along rows of pixels of `ch` bytes. The two pixels just outside the box count in part.
fn box_blur(px: &[u8], width: usize, ch: usize, radius: f32) -> Vec<u8> {
    let whole = radius as usize;
    let inner = (16_777_216.0f32 / (radius * 2.0 + 1.0)) as u32;
    let outer = ((1 << 24) - (whole as u32 * 2 + 1) * inner) / 2;
    let mut out = vec![0u8; px.len()];
    out.par_chunks_mut(width * ch).zip(px.par_chunks(width * ch)).for_each(|(row, src)| {
        for c in 0..ch {
            let at = |x: isize| u32::from(src[x.clamp(0, width as isize - 1) as usize * ch + c]);
            let r = whole as isize;
            let mut sum: u32 = (-r - 1..r).map(at).sum();
            for x in 0..width as isize {
                sum = sum + at(x + r) - at(x - r - 1);
                let v = sum * inner + (at(x - r - 1) + at(x + r + 1)) * outer;
                row[x as usize * ch + c] = ((v + (1 << 23)) >> 24) as u8;
            }
        }
    });
    out
}

fn transposed(px: &[u8], width: usize, ch: usize) -> Vec<u8> {
    let height = px.len() / ch / width;
    let mut out = vec![0u8; px.len()];
    out.par_chunks_mut(height * ch).enumerate().for_each(|(x, col)| {
        for (y, p) in col.chunks_mut(ch).enumerate() {
            p.copy_from_slice(&px[(y * width + x) * ch..][..ch]);
        }
    });
    out
}

/// `ImageFilter.GaussianBlur`: three box blurs along each axis.
pub fn gaussian_blur<P: Pixel<Subpixel = u8>>(img: &ImageBuffer<P, Vec<u8>>, sigma: f32) -> ImageBuffer<P, Vec<u8>> {
    let ch = P::CHANNEL_COUNT as usize;
    let variance = sigma * sigma / 3.0;
    let length = (12.0 * f64::from(variance) + 1.0).sqrt() as f32;
    let whole = ((f64::from(length) - 1.0) / 2.0).floor() as f32;
    let part = (2.0 * whole + 1.0) * (whole * (whole + 1.0) - 3.0 * variance) / (6.0 * (variance - (whole + 1.0) * (whole + 1.0)));
    let radius = whole + part;
    let (width, height) = (img.width() as usize, img.height() as usize);
    let three = |px: Vec<u8>, width| (0..3).fold(px, |px, _| box_blur(&px, width, ch, radius));
    let across = three(img.as_raw().clone(), width);
    let down = three(transposed(&across, width, ch), height);
    ImageBuffer::from_raw(img.width(), img.height(), transposed(&down, height, ch)).expect("the size is unchanged")
}

/// `a * b / 255`, rounded.
pub fn muldiv255(a: u8, b: u8) -> u8 {
    divided(u32::from(a) * u32::from(b))
}

fn divided(v: u32) -> u8 {
    let v = v + 128;
    (((v >> 8) + v) >> 8) as u8
}

/// `over` on `under` as far as `mask` lets it through.
pub fn blend(mask: u8, under: u8, over: u8) -> u8 {
    divided(u32::from(under) * u32::from(255 - mask) + u32::from(over) * u32::from(mask))
}

/// `Image.convert("L")`.
pub fn grey(img: &RgbImage) -> GrayImage {
    GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b] = img.get_pixel(x, y).0.map(u32::from);
        Luma([((r * 19595 + g * 38470 + b * 7471 + 0x8000) >> 16) as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values: Pillow 13.0.0 on the same 7x7 picture.
    fn sharp() -> RgbImage {
        RgbImage::from_fn(7, 7, |x, y| {
            let i = 7 * y + x;
            image::Rgb([(i * 71) as u8, (i * 39) as u8, if i % 3 == 0 { 255 } else { 0 }])
        })
    }

    #[test]
    fn resize_matches_pillow() {
        let bicubic = [108, 40, 81, 136, 131, 85, 109, 205, 91, 110, 79, 85, 155, 175, 85, 118, 129, 85, 164, 122, 91, 132, 176, 85, 84, 60, 81];
        let lanczos = [112, 35, 84, 132, 130, 84, 109, 210, 91, 108, 73, 84, 152, 183, 85, 125, 130, 84, 160, 124, 91, 131, 178, 84, 86, 54, 84];
        let mean = [93, 29, 64, 121, 126, 85, 128, 224, 128, 119, 71, 85, 168, 168, 85, 90, 95, 85, 210, 114, 128, 131, 168, 85, 53, 53, 64];
        for (filter, want) in [(Filter::Bicubic, bicubic), (Filter::Lanczos, lanczos), (Filter::Box, mean)] {
            assert_eq!(resize(&sharp(), 3, 3, filter).as_raw(), &want, "{filter:?}");
        }
        let grown = [0, 0, 255, 23, 16, 144, 93, 50, 0, 138, 75, 0, 219, 103, 211, 158, 129, 222, 30, 157, 4, 64, 183, 0, 146, 214, 127, 175, 230, 255];
        assert_eq!(resize(&sharp(), 10, 9, Filter::Lanczos).as_raw()[..30], grown);
    }

    #[test]
    fn blur_and_grey_match_pillow() {
        let row = |img: &RgbImage, y: usize| img.as_raw()[y * 21..][..21].to_vec();
        let wide = [145, 74, 86, 128, 96, 85, 126, 128, 85, 139, 155, 85, 140, 158, 85, 125, 136, 85, 112, 109, 86];
        let narrow = [65, 16, 144, 84, 45, 65, 132, 83, 78, 151, 122, 118, 86, 160, 61, 101, 197, 81, 145, 222, 155];
        assert_eq!(row(&gaussian_blur(&sharp(), 1.24), 3), wide);
        assert_eq!(row(&gaussian_blur(&sharp(), 0.8), 0), narrow);
        assert_eq!(grey(&sharp()).as_raw()[..7], [29, 44, 88, 161, 100, 144, 217]);
    }
}
