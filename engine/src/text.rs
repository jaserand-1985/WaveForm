//! Text set properly for the video: the font's own kerning, its weights, and a fallback for letters it does not have (port
//! of `stviz/text.py`).

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use image::GrayImage;

use crate::font::{BAHNSCHRIFT, File, Font, Kerning};

/// Letters the main font lacks (CJK, Thai, Hindi, Hebrew, Arabic...) come from the first of these that has them.
const FALLBACKS: [&str; 8] = [
    r"C:\Windows\Fonts\segoeui.ttf",
    r"C:\Windows\Fonts\YuGothM.ttc",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\malgun.ttf",
    r"C:\Windows\Fonts\Nirmala.ttc",
    r"C:\Windows\Fonts\leelawui.ttf",
    r"C:\Windows\Fonts\seguisym.ttf",
    r"C:\Windows\Fonts\seguiemj.ttf",
];

#[derive(Clone, Debug)]
pub struct Letter {
    pub ch: char,
    /// Left edge of its advance, pixels at the layout size.
    pub x: f64,
    pub advance: f64,
    /// Which of the fallbacks draws it, or none for the main font.
    pub fallback: Option<usize>,
}

/// One row of text, measured in pixels at the layout size.
#[derive(Clone, Debug)]
pub struct Line {
    pub size: u32,
    pub weight: &'static str,
    pub letters: Vec<Letter>,
    pub width: f64,
    pub ascent: i32,
    pub descent: i32,
    /// Where each word starts and ends.
    pub words: Vec<(f64, f64)>,
}

/// How a line is set: weight, and letter spacing in em.
#[derive(Clone, Copy)]
pub struct Setting {
    pub weight: &'static str,
    pub tracking: f64,
}

/// A fallback or the main font, at a size and weight.
type Cut = (Option<usize>, u32, &'static str);

pub struct Face {
    file: File,
    kerning: Kerning,
    units: f64,
    /// Each fallback once it was needed, or None when it is not there.
    spare: [OnceCell<Option<File>>; FALLBACKS.len()],
    fonts: RefCell<HashMap<Cut, Rc<Font>>>,
}

impl Face {
    /// The font at `path`, or Bahnschrift when there is none.
    pub fn open(path: &str) -> Result<Self, String> {
        let path = if !path.is_empty() && Path::new(path).exists() { path } else { BAHNSCHRIFT };
        let file = File::open(Path::new(path))?;
        Ok(Self { kerning: file.kerning(), units: file.units_per_em(), file, spare: Default::default(), fonts: RefCell::default() })
    }

    fn spare(&self, k: usize) -> Option<&File> {
        self.spare[k].get_or_init(|| File::open(Path::new(FALLBACKS[k])).ok()).as_ref()
    }

    fn source(&self, ch: char) -> Option<usize> {
        if ch.is_whitespace() || self.file.glyph(ch).is_some() {
            return None;
        }
        (0..FALLBACKS.len()).find(|&k| self.spare(k).is_some_and(|f| f.glyph(ch).is_some()))
    }

    fn font(&self, source: Option<usize>, size: u32, weight: &'static str) -> Result<Rc<Font>, String> {
        let weight = if source.is_none() { weight } else { "" };
        let key = (source, size, weight);
        if let Some(font) = self.fonts.borrow().get(&key) {
            return Ok(font.clone());
        }
        let file = source.and_then(|k| self.spare(k)).unwrap_or(&self.file);
        let font = Rc::new(Font::new(file, size, weight)?);
        self.fonts.borrow_mut().insert(key, font.clone());
        Ok(font)
    }

    /// Places every letter: its advance, plus the pair kerning with the letter before it (same font), plus the letter
    /// spacing.
    pub fn layout(&self, text: &str, size: u32, set: Setting) -> Result<Line, String> {
        let main = self.font(None, size, set.weight)?;
        let em = f64::from(size);
        let (mut letters, mut x, mut before) = (Vec::new(), 0., None);
        for ch in text.chars() {
            let fallback = self.source(ch);
            let glyph = if fallback.is_none() { Some(self.file.glyph(ch).unwrap_or_default()) } else { None };
            if let (Some(Some(a)), Some(b)) = (before, glyph) {
                x += f64::from(self.kerning.between(a, b)) * em / self.units;
            }
            let advance = if fallback.is_none() { main.clone() } else { self.font(fallback, size, "")? }.length(ch.encode_utf8(&mut [0; 4]));
            letters.push(Letter { ch, x, advance, fallback });
            x += advance + set.tracking * em;
            before = Some(glyph);
        }
        let words = letters.split(|l| l.ch.is_whitespace()).filter_map(|w| Some((w.first()?.x, w.last().map(|l| l.x + l.advance)?))).collect();
        let width = if letters.is_empty() { 0. } else { x - set.tracking * em };
        Ok(Line { size, weight: set.weight, letters, width, ascent: main.ascent, descent: main.descent, words })
    }

    /// The line's letters as a grey picture `scale` times its layout size, with `pad` em empty all round (room for its
    /// glow). Also that border's width: where the line's left edge and the top of its ascent lie.
    pub fn render(&self, line: &Line, scale: u32, pad: f64) -> Result<(GrayImage, i32), String> {
        let size = line.size * scale;
        let margin = (pad * f64::from(size)).round_ties_even() as i32;
        let width = (line.width * f64::from(scale)) as i32 + 2 * margin + 2;
        let height = (line.ascent + line.descent) * scale as i32 + 2 * margin;
        let mut out = GrayImage::new(width.max(1) as u32, height.max(1) as u32);
        for letter in line.letters.iter().filter(|l| !l.ch.is_whitespace()) {
            let font = self.font(letter.fallback, size, line.weight)?;
            font.draw(&mut out, f64::from(margin) + letter.x * f64::from(scale), margin, letter.ch.encode_utf8(&mut [0; 4]), 255);
        }
        Ok((out, margin))
    }

    /// `text` at `size`, or a little smaller to fit `widest`, or else in two even rows at the largest size that fits
    /// (lyrics are never cut).
    pub fn fit(&self, text: &str, size: u32, widest: f64, set: Setting) -> Result<Vec<Line>, String> {
        /// How much smaller a line gets before it takes two rows.
        const LEAST: f64 = 0.78;
        let em = f64::from(size);
        let line = self.layout(text, size, set)?;
        if line.width <= widest {
            return Ok(vec![line]);
        }
        let smaller = ((em * LEAST) as u32).max((em * widest / line.width.max(1.)).round_ties_even() as u32);
        if f64::from(smaller) >= em * LEAST {
            return Ok(vec![self.layout(text, smaller, set)?]);
        }
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut best: Option<([String; 2], f64)> = None;
        for k in 1..words.len() {
            let rows = [words[..k].join(" "), words[k..].join(" ")];
            let wider = self.layout(&rows[0], size, set)?.width.max(self.layout(&rows[1], size, set)?.width);
            if best.as_ref().is_none_or(|(_, w)| wider < *w) {
                best = Some((rows, wider));
            }
        }
        let Some((rows, wider)) = best else { return Ok(vec![self.layout(text, smaller, set)?]) };
        let size = size.min((em * widest / wider.max(1.)) as u32);
        rows.iter().map(|row| self.layout(row, size, set)).collect()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const PLAIN: Setting = Setting { weight: "SemiBold", tracking: 0. };

    #[test]
    fn kerning_and_words() {
        let face = Face::open("").unwrap();
        let line = face.layout("AV To", 200, PLAIN).unwrap();
        let plain: f64 = line.letters.iter().map(|l| l.advance).sum();
        assert!(line.width < plain - 5., "{} kerned, {plain} plain", line.width);
        assert_eq!(line.words.len(), 2);
        assert_eq!(line.words[1], (line.letters[3].x, line.width));
        assert_eq!(face.layout("", 40, Setting { tracking: 0.1, ..PLAIN }).unwrap().width, 0.);
    }

    #[test]
    fn a_long_line_shrinks_then_breaks_evenly() {
        let face = Face::open("no such font").unwrap();
        let text = "one two three four five six";
        let full = face.layout(text, 60, PLAIN).unwrap().width;
        let rows = |share: f64| face.fit(text, 60, full * share, PLAIN).unwrap();
        assert_eq!((rows(1.).len(), rows(1.)[0].size), (1, 60));
        assert_eq!((rows(0.9).len(), rows(0.9)[0].size), (1, 54));
        let two = rows(0.6);
        assert_eq!((two.len(), two[0].size, two[0].words.len(), two[1].words.len()), (2, 60, 3, 3));
        assert!(rows(0.3).iter().all(|r| r.width <= full * 0.3));
        assert_eq!(face.fit("unbreakable", 60, 30., PLAIN).unwrap().len(), 1);
    }

    #[test]
    fn letters_the_font_lacks_come_from_another() {
        let face = Face::open("").unwrap();
        let line = face.layout("a 夢", 40, PLAIN).unwrap();
        assert_eq!(line.letters.iter().map(|l| l.fallback.is_some()).collect::<Vec<_>>(), [false, false, true]);
        let (img, margin) = face.render(&line, 2, 1.).unwrap();
        assert_eq!(margin, 80);
        assert!(img.pixels().any(|p| p.0[0] == 255));
    }
}
