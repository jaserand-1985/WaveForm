//! Draw frames of one song with many looks, for parity testing.
//! Arguments: the project folder, the song and its cover. Each input line is a JSON object; the RGB of the frames it
//! asks to keep is written to its `out` path, one after another.
use image::RgbaImage;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
    rc::Rc,
    time::Instant,
};
use waveform_engine::{
    cover::{self, Closet, Dress},
    lyric_track::{self, Style as Singing},
    lyrics,
    overlay::{title_alpha, title_card},
    playback::Playback,
    projection::Track,
    render::{Renderer, Shot},
    rings::Style,
    scenes,
    story::Way,
};

#[derive(Deserialize)]
struct Case {
    size: (u32, u32),
    samples: usize,
    fps: usize,
    config: Value,
    main: String,
    drop: Option<String>,
    ring: Option<String>,
    #[serde(default)]
    drop_ring: Option<String>,
    palette: String,
    #[serde(default)]
    tuning: Option<Value>,
    seed: f64,
    /// Leave the cover out, behind the look and in the disc.
    #[serde(default)]
    bare: bool,
    /// The title's RGBA, as large as the frame.
    #[serde(default)]
    title: Option<PathBuf>,
    /// The title card and when it shows, instead of `title` and each frame's `overlay`.
    #[serde(default)]
    card: Option<Card>,
    #[serde(default)]
    lyrics: Option<Sung>,
    frames: Vec<Ask>,
    out: PathBuf,
}

#[derive(Deserialize)]
struct Card {
    title: String,
    artist: String,
    mode: String,
}

#[derive(Deserialize)]
struct Sung {
    /// An LRC file's text.
    lrc: String,
    style: String,
    /// The figure makes room.
    room: bool,
}

#[derive(Deserialize)]
struct Ask {
    i: usize,
    mix: f64,
    fade: f64,
    overlay: f64,
    keep: bool,
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let mut path = || args.next().ok_or("expected the project folder, a song and a cover");
    let (root, song, art) = (path()?, path()?, path()?);
    let art = Rc::new(image::open(&art).map_err(|e| e.to_string())?.to_rgb8());
    let track = Track::decode(&song, true)?;
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let ((w, h), started) = (case.size, Instant::now());
        let mut draw = Renderer::new(&root, w, h, case.samples)?;
        let mut main = draw.scene(&case.main)?;
        let mut drop = case.drop.as_deref().map(|id| draw.scene(id)).transpose()?;
        let mut ring = case.ring.as_deref().map(|id| draw.scene(id)).transpose()?;
        let mut drop_ring = case.drop_ring.as_deref().map(|id| draw.scene(id)).transpose()?;

        let events = track.analysis.events(&song, &case.config)?;
        let style = Style::from_mood(Some(track.mood(&events, &art)?.place()));
        let show = Playback::new(&track, &events, case.fps, style, &main.meta, drop.as_ref().map(|d| &d.meta))?;

        let own = cover::tuning(&root, case.tuning.as_ref())?;
        let react = cover::reacting(case.config.get("react"), own.as_ref());
        draw.react = serde_json::from_value(json!(react)).map_err(|e| e.to_string())?;
        draw.framing = cover::framing(own.as_ref());
        let (name, colors) = cover::look_colors(&root, &art, &case.palette, own.as_ref())?;
        if !case.bare {
            let shown = cover::recolored(own.as_ref()) || name == "cover" || name == "emblem";
            let rest = drop.as_ref().map_or(0., |d| d.disc[2]).max(main.disc[2]);
            let px = ((rest * f64::from(h) * 1.06).ceil() as u32).max(8);
            let look = Dress::new(&case.config, own.as_ref(), &name, shown.then_some(&colors[..]));
            let (behind, middle) = look.pictures(&root, &art, &main.meta, px, &mut Closet::default())?;
            let drop_behind = drop.as_ref().map(|d| look.pictures(&root, &art, &d.meta, px, &mut Closet::default())).transpose()?.map(|p| p.0);
            draw.set_art(&behind, drop_behind.as_deref())?;
            draw.set_cover(Some(&middle))?;
        }
        if let Some(title) = &case.title {
            let rgba = fs::read(title).map_err(|e| e.to_string())?;
            draw.set_overlay(Some(&RgbaImage::from_raw(w, h, rgba).ok_or("the title's size")?))?;
        }
        let palette = scenes::hex_to_linear(&colors).try_into().map_err(|_| "a look has five colors")?;
        if let Some(card) = &case.card {
            draw.set_overlay(Some(&title_card(w, h, &card.title, &card.artist, "", false)?))?;
        }
        if let Some(sung) = &case.lyrics {
            let world = main.meta.get("disc_art").and_then(Value::as_str) != Some("emblem");
            let lines = lyrics::parse_lrc(&sung.lrc, Some(show.at(0).duration));
            draw.set_lyrics(Some(lyric_track::Track::new(lines, Singing::named(&sung.style), &palette, "", world, (w, h))?));
            draw.layout = if sung.room { lyrics::LAYOUT } else { (0., 1.) };
        }
        let ready = started.elapsed();
        let mut out = Vec::new();
        for ask in &case.frames {
            let t = show.at(ask.i).time;
            let overlay = case.card.as_ref().map_or(ask.overlay, |c| title_alpha(t, &c.mode) * (1. - draw.lyrics_presence(t)));
            let shot = Shot { palette, seed: case.seed, mix: ask.mix, way: Way::Fade, fade: ask.fade, overlay: [overlay, overlay * ask.fade], logo: None };
            let rgb = draw.frame(&show, ask.i, &mut main, drop.as_mut(), ring.as_mut(), drop_ring.as_mut(), &shot)?;
            if ask.keep {
                out.extend(rgb);
            }
        }
        fs::write(&case.out, out).map_err(|e| e.to_string())?;
        println!("{}", json!({"card": draw.card(), "ready": ready.as_secs_f64(), "seconds": started.elapsed().as_secs_f64()}));
    }
    Ok(())
}
