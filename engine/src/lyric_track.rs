//! A song's lyrics in the video, in one of four styles: the pictures of its lines and what the final pass draws of them at
//! each moment (port of the drawing half of `stviz/lyrics.py`, where the owner's reasons for the styles are kept).

use image::{GrayImage, Luma, RgbaImage, imageops};
use rayon::prelude::*;

use crate::gpu::{Context, Format, Running, Texture};
use crate::lyrics::{GAP_CLEAR, Lyric};
use crate::pillow::{blend, gaussian_blur};
use crate::text::{Face, Setting};

/// After a pause the next line shows this long before it starts.
const PREVIEW: f64 = 1.5;
/// Words of a line that rise one by one. The rest go with the last.
const MAX_WORDS: usize = 32;
/// How much a soft band at the bottom darkens the picture under the lyrics: on the worlds, whose floors and water are busy
/// and bright, and in cinema.
const SCRIM_WORLD: f64 = 0.42;
const SCRIM_CINEMA: f64 = 0.30;
/// The pictures are drawn at twice their size on screen.
const SCALE: u32 = 2;
/// A song's worth of lines need not stay in video memory.
const KEPT: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The line fills with color as it is sung, the next one small and dim under it.
    Karaoke,
    /// The same, but a line lights up whole.
    Highlight,
    /// One line, each word rising into place as it is sung.
    Rise,
    /// One quiet line, with a hairline drawing itself under it.
    Cinema,
}

impl Style {
    pub fn named(name: &str) -> Self {
        match name {
            "highlight" => Self::Highlight,
            "rise" => Self::Rise,
            "cinema" => Self::Cinema,
            _ => Self::Karaoke,
        }
    }

    /// Letter size as a share of the frame's height, and how the line is set.
    fn setting(self) -> (f64, Setting) {
        match self {
            Self::Karaoke | Self::Highlight => (0.050, Setting { weight: "SemiBold", tracking: 0. }),
            Self::Rise => (0.054, Setting { weight: "SemiBold", tracking: 0. }),
            Self::Cinema => (0.039, Setting { weight: "Regular", tracking: 0.035 }),
        }
    }
}

/// The next line under karaoke's, as a share of the frame's height.
const SMALL: f64 = 0.029;

/// How the final pass draws a line (`lyric` in `composite.glsl`).
mod mode {
    pub const FILL: f64 = 1.;
    pub const NEXT: f64 = 2.;
    pub const RISE: f64 = 3.;
    pub const CINEMA: f64 = 4.;
    pub const WHOLE: f64 = 5.;
}

/// One line as a picture. Red holds the letters, green a tight blur of them (the dark edge) and blue a wide one (the glow).
/// For rise, blue and alpha hold the glows of every other word, so no word's glow carries its neighbor's.
#[derive(Clone)]
pub struct Picture {
    pub px: RgbaImage,
    pub shape: Shape,
}

/// Where things lie in a line's picture, as shares of its width or height unless they are pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// The picture's own size.
    pub width: f64,
    pub height: f64,
    /// The letters' width on screen, pixels.
    pub ink: f64,
    pub words: Vec<(f64, f64)>,
    /// Where the letters start.
    pub left: f64,
    /// The first row's baseline.
    pub base: f64,
    /// The letters' size on screen, pixels.
    pub size: f64,
    /// Between the two rows of a long line, or 0.
    pub split: f64,
    /// Words on the first row.
    pub first: usize,
}

/// A line on screen: its picture and the final pass's numbers for it (`u_lb`, `u_lk`, `u_lm`, `u_lw`).
struct Slot {
    texture: Texture,
    place: [f64; 4],
    look: [f64; 4],
    mode: [f64; 4],
    words: Vec<[f32; 4]>,
}

pub struct Track {
    lines: Vec<Lyric>,
    style: Style,
    face: Face,
    size: (u32, u32),
    accent: [f64; 3],
    /// The look is a world, not one of the Default looks, whose backdrop is calm enough.
    world: bool,
    scrim: f64,
    pictures: Vec<(usize, Shape, Texture)>,
}

/// What the final pass draws of the lyrics in one frame.
pub struct Now {
    slots: Vec<Slot>,
    glow: f64,
    scrim: f64,
    band: [f64; 2],
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Where in the picture the singing is at `t`, on its first row and on its second, which waits for the first. The last word
/// fills until the line has been sung, when the file says (a held note).
fn filled(line: &Lyric, shape: &Shape, t: f64) -> (f64, f64) {
    let n = line.words.len().min(shape.words.len());
    if n == 0 {
        return if t >= line.t0 { (1., 1.) } else { (0., 0.) };
    }
    if t < line.words[0] {
        return (shape.words[0].0 - 0.002, 0.);
    }
    for k in 0..n {
        let from = line.words[k];
        let to = if k + 1 < n {
            line.words[k + 1]
        } else {
            let letters = line.text.split_whitespace().nth(k).map_or(0, |w| w.chars().count());
            line.t1.min(line.end.filter(|end| *end > from).unwrap_or(from + 0.6 + 0.08 * letters as f64))
        };
        if t < to {
            let along = (t - from) / (to - from).max(1e-3);
            let (left, right) = shape.words[k];
            let at = left + (smooth(along) * 0.85 + 0.15 * along.clamp(0., 1.)) * (right - left);
            return if k < shape.first { (at, 0.) } else { (1., at) };
        }
    }
    (1., 1.)
}

impl Track {
    /// `palette` is the look's five colors in linear light. `font` is the title's, or nothing.
    pub fn new(lines: Vec<Lyric>, style: Style, palette: &[[f32; 3]; 5], font: &str, world: bool, size: (u32, u32)) -> Result<Self, String> {
        // The hot color's hue at full brightness.
        let hot: [f32; 3] = std::array::from_fn(|k| 0.55 * palette[4][k] + 0.45 * palette[3][k]);
        let top = hot.into_iter().fold(1e-3, f32::max);
        let world_scrim = if world { SCRIM_WORLD } else { 0. };
        Ok(Self {
            lines: lines.into_iter().filter(|l| !l.text.trim().is_empty()).collect(),
            style,
            face: Face::open(font)?,
            size,
            accent: hot.map(|c| f64::from((c / top).clamp(0., 1.)).powf(1. / 2.2)),
            world,
            scrim: if style == Style::Cinema { world_scrim.max(SCRIM_CINEMA) } else { world_scrim },
            pictures: Vec::new(),
        })
    }

    fn pixels(&self, share: f64) -> f64 {
        (share * f64::from(self.size.1)).round_ties_even()
    }

    /// Draw line `i` large.
    pub fn picture(&self, i: usize) -> Result<Picture, String> {
        let (share, set) = self.style.setting();
        let size = self.pixels(share);
        let scale = f64::from(SCALE);
        let rows = self.face.fit(&self.lines[i].text, size as u32, 0.78 * f64::from(self.size.0), set)?;
        let drawn = rows.iter().map(|row| self.face.render(row, SCALE, 1.)).collect::<Result<Vec<_>, _>>()?;
        // Two rows are centered, the second's baseline 1.18 em lower.
        let (first, margin) = &drawn[0];
        let em = f64::from(rows[0].size) * scale;
        let lower = margin + (1.18 * em).round_ties_even() as i32 - drawn.last().map_or(0, |d| d.1);
        let mut mask = first.clone();
        if let [_, (second, _)] = &drawn[..] {
            let width = first.width().max(second.width());
            mask = GrayImage::new(width, first.height().max(lower as u32 + second.height()));
            imageops::replace(&mut mask, first, i64::from((width - first.width()) / 2), 0);
            let left = (width - second.width()) / 2;
            for (x, y, p) in second.enumerate_pixels() {
                let out = mask.get_pixel_mut(left + x, lower as u32 + y);
                *out = Luma([blend(p.0[0], out.0[0], p.0[0])]);
            }
        }
        let (width, height) = (f64::from(mask.width()), f64::from(mask.height()));
        let lefts: Vec<f64> = drawn.iter().map(|(img, margin)| f64::from((mask.width() - img.width()) / 2 + *margin as u32)).collect();
        let words: Vec<(f64, f64)> = rows
            .iter()
            .zip(&lefts)
            .flat_map(|(row, left)| row.words.iter().map(move |(a, b)| ((left + a * scale) / width, (left + b * scale) / width)))
            .collect();
        let base = f64::from(*margin) + f64::from(rows[0].ascent) * scale;
        let split = base + 0.34 * em;
        let count = rows[0].words.len();

        let wide = |img: &GrayImage| -> Vec<f32> { gaussian_blur(img, (0.26 * size * scale) as f32).as_raw().iter().map(|&v| f32::from(v) / 255.).collect() };
        let peak = |glow: &[f32]| glow.iter().copied().fold(1e-3, f32::max);
        let tight = gaussian_blur(&mask, (0.055 * size * scale) as f32);
        let (glow, other, top) = if self.style == Style::Rise && !words.is_empty() {
            let mut halves = [GrayImage::new(mask.width(), mask.height()), GrayImage::new(mask.width(), mask.height())];
            for (j, (a, b)) in words.iter().enumerate() {
                let (x0, x1) = (((a * width) as u32).saturating_sub(2), ((b * width) as u32 + 3).min(mask.width()));
                let (y0, y1) = match rows.len() {
                    1 => (0, mask.height()),
                    _ if j < count => (0, split as u32),
                    _ => (split as u32, mask.height()),
                };
                let word = imageops::crop_imm(&mask, x0, y0, x1 - x0, y1 - y0).to_image();
                imageops::replace(&mut halves[j % 2], &word, i64::from(x0), i64::from(y0));
            }
            let (even, odd) = rayon::join(|| wide(&halves[0]), || wide(&halves[1]));
            let top = peak(&even).max(peak(&odd));
            (even, Some(odd), top)
        } else {
            let glow = wide(&mask);
            let top = peak(&glow);
            (glow, None, top)
        };
        let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
        let mut px = RgbaImage::new(mask.width(), mask.height());
        px.par_chunks_mut(4).enumerate().for_each(|(k, p)| {
            p[0] = mask.as_raw()[k];
            p[1] = byte(f32::from(tight.as_raw()[k]) / 255. * 2.);
            p[2] = byte(glow[k] / top);
            p[3] = other.as_ref().map_or(255, |o| byte(o[k] / top));
        });
        let shape = Shape {
            width,
            height,
            ink: rows.iter().map(|r| r.width).fold(0., f64::max),
            words,
            left: lefts[0] / width,
            base: base / height,
            size: f64::from(rows[0].size),
            split: if rows.len() > 1 { split / height } else { 0. },
            first: count,
        };
        Ok(Picture { px, shape })
    }

    /// A line's picture on the graphics card, made when first needed.
    fn shown(&mut self, gpu: &Context, i: usize) -> Result<(Shape, Texture), String> {
        if let Some((_, shape, texture)) = self.pictures.iter().find(|p| p.0 == i) {
            return Ok((shape.clone(), *texture));
        }
        let Picture { px, shape } = self.picture(i)?;
        let texture = gpu.texture(px.width(), px.height(), Format::Rgba, Some(px.as_raw()))?;
        gpu.mipmap(texture);
        gpu.sharpen(texture, 8.);
        self.pictures.push((i, shape.clone(), texture));
        Ok((shape, texture))
    }

    /// Free the pictures.
    pub fn release(&mut self, gpu: &Context) {
        self.pictures.drain(..).for_each(|p| gpu.free(p.2));
    }

    /// When the first line comes and when the last has gone, seconds.
    pub fn span(&self) -> Option<(f64, f64)> {
        Some((self.lines.first()?.t0, self.lines.last()?.t1))
    }

    /// 0 to 1: how much of the screen's bottom the lyrics hold now. The title card gives way to them.
    pub fn presence(&self, t: f64) -> f64 {
        self.lines.first().map_or(0., |l| smooth(t - (l.t0 - 1.2)))
    }

    /// `kick` counts with how big the moment is, `impact` is a drop's.
    pub fn at(&mut self, gpu: &Context, t: f64, kick: f64, impact: f64) -> Result<Now, String> {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        let mid = w / 2.;
        // The line being sung or last sung, and the ones around it.
        let next = self.lines.partition_point(|l| l.t0 <= t);
        let line = |i: usize| self.lines.get(i).cloned();
        let current = next.checked_sub(1).and_then(|k| Some((k, line(k)?)));
        let before = next.checked_sub(2).and_then(|k| Some((k, line(k)?)));
        let after = line(next).map(|l| (next, l));
        let lift = -0.0035 * h * kick;
        let mut slots = Vec::new();
        match self.style {
            Style::Karaoke | Style::Highlight => {
                let whole = self.style == Style::Highlight;
                let how = if whole { mode::WHOLE } else { mode::FILL };
                let small = self.pixels(SMALL) / self.pixels(self.style.setting().0);
                let (here, under) = (0.868 * h, 0.936 * h);
                // The line before leaves upwards as this one takes its place.
                if let Some((k, line)) = before {
                    let gone = smooth((t - line.t1) / 0.28);
                    if gone < 1. {
                        slots.push(Slot::new(self.shown(gpu, k)?, [mid, here - 0.045 * h * gone + lift], [1., 1.], 1. - gone, (1., 1.), how));
                    }
                }
                // This one was the small line under it: it moves up and grows into place.
                if let Some((k, line)) = current.as_ref().filter(|(_, l)| t < l.t1 + 0.3) {
                    let shown = self.shown(gpu, *k)?;
                    let (come, gone) = (smooth((t - line.t0) / 0.32), smooth((t - line.t1) / 0.28));
                    let size = small + (1. - small) * come;
                    let y = under + (here - under) * come - 0.045 * h * gone;
                    let lit = smooth((t - line.t0 + 0.04) / 0.20);
                    let fill = if whole { (lit, lit) } else { filled(line, &shown.0, t) };
                    slots.push(Slot::new(shown, [mid, y + lift], [size, size], (0.55 + 0.45 * come) * (1. - gone), fill, how));
                }
                if let Some((k, line)) = after {
                    let close = current.filter(|(_, l)| line.t0 - l.t1 < GAP_CLEAR);
                    let appear = close.map_or(line.t0 - PREVIEW, |(_, l)| l.t0 + 0.12);
                    let alpha = 0.55 * smooth((t - appear) / 0.35);
                    if alpha > 0.002 {
                        slots.push(Slot::new(self.shown(gpu, k)?, [mid, under], [small, small], alpha, (0., 0.), mode::NEXT));
                    }
                }
            }
            Style::Rise => {
                for (k, line) in [current, after].into_iter().flatten() {
                    if t < line.t0 - 0.2 || t > line.t1 + 0.5 {
                        continue;
                    }
                    let shown = self.shown(gpu, k)?;
                    // It lifts and fades, out of the next one's way.
                    let gone = smooth((t - (line.t1 - 0.05)) / 0.20);
                    let words = shown.0.words.iter().take(MAX_WORDS).enumerate().map(|(j, (a, b))| {
                        let sung = *line.words.get(j).or(line.words.last()).unwrap_or(&line.t0);
                        let risen = smooth((t - (sung - 0.06)) / 0.22);
                        let glow = (-(t - sung).max(0.) / 0.5).exp() * risen;
                        // The shader looks for a second row's words 2 further on.
                        let row = if j >= shown.0.first { 2. } else { 0. };
                        [a + row, b + row, risen, glow].map(|v| v as f32)
                    });
                    let words = words.collect();
                    let slot = Slot::new(shown, [mid, 0.884 * h + lift - gone * 0.065 * h], [1., 1.], 1. - gone, (0., 0.), mode::RISE);
                    slots.push(Slot { words, ..slot });
                }
            }
            Style::Cinema => {
                for (k, line) in [before, current, after].into_iter().flatten() {
                    let follows = k > 0 && line.t0 - self.lines[k - 1].t1 < 0.3;
                    let start = if follows { line.t0 + 0.02 } else { line.t0 - 0.30 };
                    let alpha = smooth((t - start) / 0.36) * (1. - smooth((t - (line.t1 - 0.22)) / 0.22));
                    if alpha <= 0.002 {
                        continue;
                    }
                    // The spacing settles as the line comes in.
                    let grow = 1. + 0.03 * (1. - smooth((t - (line.t0 - 0.30)) / 0.7));
                    let along = smooth((t - line.t0) / (line.t1 - line.t0).max(0.5));
                    slots.push(Slot::new(self.shown(gpu, k)?, [mid, 0.880 * h], [grow, 1.], alpha, (along, along), mode::CINEMA));
                }
            }
        }
        while self.pictures.len() > KEPT {
            let Some(old) = self.pictures.iter().position(|p| slots.iter().all(|s| s.texture != p.2)) else { break };
            gpu.free(self.pictures.remove(old).2);
        }
        // The band comes in before the first line and goes after the last, not with each line.
        let held = match (self.lines.first(), self.lines.last()) {
            (Some(a), Some(b)) => smooth(t - (a.t0 - 1.2)) * smooth((b.t1 + 1.5 - t) / 1.5),
            _ => 0.,
        };
        Ok(Now { slots, glow: 0.55 + 0.6 * kick + 1.2 * impact, scrim: self.scrim * held, band: if self.world { [0.72 * h, 0.96 * h] } else { [0.80 * h, h] } })
    }

    /// Hand a moment to the final pass, which is in use. Its pictures go to three texture units from `unit` on.
    pub fn send(&self, now: &Now, gpu: &Context, run: &Running, unit: u32, black: Texture) {
        for k in 0..3 {
            let slot = now.slots.get(k);
            gpu.bind(unit + k as u32, slot.map_or(black, |s| s.texture));
            let [place, look, mode, words] = ["u_lb", "u_lk", "u_lm", "u_lw"].map(|name| format!("{name}{k}"));
            run.set(&place, slot.map_or([0.; 4], |s| s.place))
                .set(&look, slot.map_or([1., 1., 0., 0.], |s| s.look))
                .set(&mode, slot.map_or([0.; 4], |s| s.mode));
            if let Some(slot) = slot.filter(|s| !s.words.is_empty()) {
                run.set(&words, &slot.words[..]);
            }
        }
        run.set("u_lyr_on", if now.slots.is_empty() && now.scrim <= 0.002 { 0. } else { 1. })
            .set("u_lyr_accent", self.accent)
            .set("u_lyr_glow", now.glow)
            .set("u_lyr_scrim", now.scrim)
            .set("u_lyr_band", now.band);
    }
}

impl Slot {
    fn new((shape, texture): (Shape, Texture), centre: [f64; 2], scale: [f64; 2], alpha: f64, fill: (f64, f64), how: f64) -> Self {
        // One em, as a share of the picture's width.
        let em = 2. * shape.size / shape.width;
        let extra = match how {
            mode::FILL => [em, shape.split, fill.1],
            mode::RISE => [em, shape.split, shape.words.len().min(MAX_WORDS) as f64],
            // Where the hairline goes, under the picture's middle: below the baseline, clear of g, p and y.
            mode::CINEMA => [shape.left, shape.ink, (shape.base - 0.5) * shape.height / 2. + 0.42 * shape.size],
            _ => [shape.left, shape.ink, 0.],
        };
        Self {
            texture,
            // Half its size on screen, at half the picture's.
            place: [centre[0], centre[1], shape.width / 4., shape.height / 4.],
            look: [scale[0], scale[1], alpha.clamp(0., 1.), fill.0],
            mode: [how, extra[0], extra[1], extra[2]],
            words: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the self-check of `stviz/lyrics.py`.
    #[test]
    fn a_second_row_waits_and_a_held_word_fills_until_it_is_sung() {
        let shape = Shape {
            width: 100.,
            height: 100.,
            ink: 0.,
            words: vec![(0.1, 0.4), (0.5, 0.9), (0.2, 0.7)],
            left: 0.1,
            base: 0.5,
            size: 10.,
            split: 0.5,
            first: 2,
        };
        let line = Lyric { t0: 10., t1: 20., text: "One two three".into(), words: vec![10., 11., 12.], timed_words: true, end: Some(16.) };
        let at = |t| filled(&line, &shape, t);
        assert!(at(10.5).1 == 0. && 0.1 < at(10.5).0 && at(10.5).0 < 0.4);
        assert!(at(12.5).0 == 1. && 0.2 < at(12.5).1 && at(12.5).1 < 0.7);
        assert!(0.2 < at(15.).1 && at(15.).1 < 0.7);
        assert_eq!((at(16.5), at(9.)), ((1., 1.), (0.098, 0.)));
        let unheard = Lyric { words: vec![], ..line };
        assert_eq!((filled(&unheard, &shape, 9.), filled(&unheard, &shape, 10.)), ((0., 0.), (1., 1.)));
    }

    #[test]
    fn the_title_gives_way_before_the_first_line() {
        let lines = crate::lyrics::parse_lrc("[00:10.00]One\n[00:12.00]\n[00:14.00]Two", Some(30.));
        let track = |lines| Track::new(lines, Style::Rise, &[[0.5; 3]; 5], "", false, (320, 180));
        let Ok(track) = track(lines) else { return };
        assert_eq!([5., 8.8, 9.8, 20.].map(|t| track.presence(t)), [0., 0., 1., 1.]);
    }
}
