//! Set text, title cards and lyrics lines, for parity testing. Each input line is a JSON object. Its answer is a line of
//! JSON, and its pictures' bytes go to its `out` path, one after another.
use image::GrayImage;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
};
use waveform_engine::{
    font::{File, Font},
    lyric_track::{Style, Track},
    lyrics,
    overlay::title_card,
    text::{Face, Setting},
};

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
enum Ask {
    /// Each text on its own canvas, its pen `x` pixels from the left and 1.5 em lower than the top.
    Draw {
        font: PathBuf,
        size: u32,
        weight: String,
        texts: Vec<String>,
        x: f64,
        ink: u8,
        canvas: (u32, u32),
        out: PathBuf,
    },
    /// Font units between every two of these letters.
    Kern {
        font: PathBuf,
        letters: String,
    },
    Fit {
        font: String,
        text: String,
        size: u32,
        widest: f64,
        weight: String,
        tracking: f64,
    },
    Card {
        size: (u32, u32),
        title: String,
        artist: String,
        font: String,
        out: PathBuf,
    },
    /// Every line of an LRC file as its style draws it.
    Lines {
        size: (u32, u32),
        lrc: String,
        style: String,
        font: String,
        out: PathBuf,
    },
}

fn answer(ask: Ask) -> Result<Value, String> {
    let write = |out: PathBuf, bytes: Vec<u8>| fs::write(out, bytes).map_err(|e| e.to_string());
    Ok(match ask {
        Ask::Draw { font, size, weight, texts, x, ink, canvas, out } => {
            let font = Font::new(&File::open(&font)?, size, &weight)?;
            let mut bytes = Vec::new();
            for text in &texts {
                let mut img = GrayImage::new(canvas.0, canvas.1);
                font.draw(&mut img, x, size as i32 * 3 / 2 - font.ascent, text, ink);
                bytes.extend(img.into_raw());
            }
            write(out, bytes)?;
            let each = |f: &dyn Fn(&str) -> Value| texts.iter().map(|t| f(t)).collect::<Vec<_>>();
            json!({"ascent": font.ascent, "descent": font.descent, "lengths": each(&|t| json!(font.length(t))), "bottoms": each(&|t| json!(font.bottom(t)))})
        }
        Ask::Kern { font, letters } => {
            let file = File::open(&font)?;
            let (kerning, glyphs) = (file.kerning(), letters.chars().map(|c| file.glyph(c).unwrap_or_default()).collect::<Vec<_>>());
            json!(glyphs.iter().flat_map(|a| glyphs.iter().map(|b| kerning.between(*a, *b))).collect::<Vec<_>>())
        }
        Ask::Fit { font, text, size, widest, weight, tracking } => {
            let rows = Face::open(&font)?.fit(&text, size, widest, Setting { weight: Box::leak(weight.into_boxed_str()), tracking })?;
            json!(
                rows.iter()
                    .map(|r| {
                        let letters: Vec<_> = r.letters.iter().map(|l| (l.x, l.advance, l.fallback.map_or(-1, |k| k as i64))).collect();
                        json!({"size": r.size, "width": r.width, "ascent": r.ascent, "descent": r.descent, "words": r.words, "letters": letters})
                    })
                    .collect::<Vec<_>>()
            )
        }
        Ask::Card { size, title, artist, font, out } => {
            write(out, title_card(size.0, size.1, &title, &artist, &font, false)?.into_raw())?;
            Value::Null
        }
        Ask::Lines { size, lrc, style, font, out } => {
            let lines = lyrics::parse_lrc(&lrc, None);
            let count = lines.len();
            let track = Track::new(lines, Style::named(&style), &[[0.5; 3]; 5], &font, false, size)?;
            let (mut shapes, mut bytes) = (Vec::new(), Vec::new());
            for i in 0..count {
                let picture = track.picture(i)?;
                let s = picture.shape;
                shapes.push(json!({"w": s.width, "h": s.height, "ink_w": s.ink, "words": s.words, "left": s.left, "base": s.base, "size": s.size,
                    "split": s.split, "n0": s.first}));
                bytes.extend(picture.px.into_raw());
            }
            write(out, bytes)?;
            json!(shapes)
        }
    })
}

fn main() -> Result<(), String> {
    for line in io::stdin().lock().lines() {
        let ask = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        println!("{}", answer(ask)?);
    }
    Ok(())
}
