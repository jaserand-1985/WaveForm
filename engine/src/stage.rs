//! A song and a look made ready to draw. Pictures and videos both start here (`stviz/preview.py`, `stviz/pipeline.py`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use image::RgbImage;
use serde_json::{Value, json};

use crate::config;
use crate::cover::{self, Closet, Dress, Middle};
use crate::looks::Look;
use crate::lyric_track::{self, Style as Singing};
use crate::lyrics;
use crate::playback::Playback;
use crate::projection::{EXACT, ExactEvent, Track};
use crate::render::{Renderer, Scene, Shot};
use crate::rings::Style;
use crate::scenes;

/// A song file as both commands need it: what was heard in it, its drops and its cover.
pub struct Song {
    pub path: PathBuf,
    pub title: String,
    pub track: Track,
    pub events: Vec<ExactEvent>,
    pub art: Rc<RgbImage>,
    closet: RefCell<Closet>,
}

impl Song {
    pub fn open(root: &Path, path: &Path, cfg: &Value) -> Result<Self, String> {
        let name = || path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let track = Track::decode(path, cfg["timing"]["trim_silence"].as_bool().unwrap_or(true)).map_err(|e| {
            eprintln!("{}: {}", name(), e.trim_end());
            format!("ffmpeg could not read {}. Is the file whole and playable?", name())
        })?;
        let events = track.analysis.events(path, cfg)?;
        Ok(Self::new(path, track, events, cover::cover_art_cached(root, path)?))
    }

    pub fn new(path: &Path, track: Track, events: Vec<ExactEvent>, art: RgbImage) -> Self {
        Self { path: path.to_path_buf(), title: config::stem_str(path), track, events, art: Rc::new(art), closet: RefCell::default() }
    }

    /// Each drop's start and end, in seconds.
    pub fn drops(&self) -> Vec<[f64; 2]> {
        self.events.iter().map(|e| [seconds(e.start), seconds(e.end)]).collect()
    }

    /// The starts of the main drops, which get the ring.
    pub fn rings(&self) -> Vec<f64> {
        self.events.iter().filter(|e| e.main).map(|e| seconds(e.start)).collect()
    }

    /// Where the song stands from calm to intense and from dark to bright.
    pub fn mood(&self) -> Result<[f64; 2], String> {
        Ok(self.track.mood(&self.events, &self.art)?.place())
    }
}

/// To the millisecond, as the editor shows it.
fn seconds(exact: usize) -> f64 {
    (exact as f64 * 1000. / EXACT as f64).round() / 1000.
}

/// A renderer that compiles each scene once and keeps it for the next look.
pub struct Stage {
    pub draw: Renderer,
    /// Width and height.
    pub size: (u32, u32),
    root: PathBuf,
    scenes: HashMap<String, Scene>,
    /// The pictures on the graphics card now.
    shown: Option<(Rc<RgbImage>, Rc<Middle>)>,
}

/// One look of one song on a stage.
pub struct Act<'a> {
    pub show: Playback<'a>,
    /// The look's five colors as hex.
    pub colors: Vec<String>,
    look: Look,
    palette: [[f32; 3]; 5],
}

impl Stage {
    pub fn new(root: &Path, width: u32, height: u32, samples: usize) -> Result<Self, String> {
        let draw = Renderer::new(root, width, height, samples)?;
        Ok(Self { draw, root: root.to_path_buf(), size: (width, height), scenes: HashMap::new(), shown: None })
    }

    pub fn scene(&mut self, id: &str) -> Result<&Scene, String> {
        if !self.scenes.contains_key(id) {
            self.scenes.insert(id.to_string(), self.draw.scene(id)?);
        }
        Ok(&self.scenes[id])
    }

    /// Set a look up. `own` is the song's own colors, framing and reactions (`cover::tuning`), `cfg` the merged settings.
    pub fn prepare<'a>(&mut self, cfg: &Value, song: &'a Song, look: &Look, own: Option<&Value>, fps: usize) -> Result<Act<'a>, String> {
        let mut rest = 0_f64;
        for id in [look.drop.as_deref(), Some(ring_of(look)), Some(&look.main)].into_iter().flatten() {
            let scene = self.scene(id)?;
            if id != ring_of(look) {
                rest = rest.max(scene.disc[2]);
            }
        }
        let meta = &self.scenes[&look.main].meta;
        let channel = meta.get("disc_art").and_then(Value::as_str) == Some("emblem");
        let show = Playback::new(&song.track, &song.events, fps, Style::from_mood(look.mood), meta)?;

        self.draw.react = serde_json::from_value(json!(cover::reacting(cfg.get("react"), own))).map_err(|e| e.to_string())?;
        self.draw.framing = cover::framing(own);
        let (name, colors) = cover::look_colors(&self.root, &song.art, &look.palette, own)?;
        let given = cover::recolored(own) || matches!(name.as_str(), "cover" | "emblem");
        // The Default looks know only the cover's colors and the channel's.
        let name = if channel && !given { "emblem" } else { &name };
        let px = ((rest * f64::from(self.size.1) * 1.06).ceil() as u32).max(8);
        let dress = Dress::new(cfg, own, name, given.then_some(&colors[..]));
        let (behind, middle) = dress.pictures(&self.root, &song.art, meta, px, &mut song.closet.borrow_mut())?;
        let same = |shown: &(Rc<RgbImage>, Rc<Middle>)| (Rc::ptr_eq(&shown.0, &behind), Rc::ptr_eq(&shown.1, &middle));
        let (same_art, same_middle) = self.shown.as_ref().map_or((false, false), same);
        self.shown = None;
        if !same_art {
            self.draw.set_art(&behind)?;
        }
        if !same_middle {
            self.draw.set_cover(Some(&middle))?;
        }
        self.shown = Some((behind, middle));

        let palette = scenes::hex_to_linear(&colors).try_into().map_err(|_| "a look has five colors")?;
        self.draw.set_lyrics(None);
        self.draw.layout = (0., 1.);
        let duration = show.at(0).duration;
        let lines = if lyrics::wanted(cfg, &song.title) { lyrics::load(&self.root, &song.title, duration) } else { vec![] };
        if !lines.is_empty() {
            let style = Singing::named(&lyrics::style_for(cfg, &song.title));
            let font = cfg["title"]["font"].as_str().unwrap_or("");
            self.draw.set_lyrics(Some(lyric_track::Track::new(lines, style, &palette, font, !channel, self.size)?));
            if cfg["look"]["lyrics_room"].as_bool().unwrap_or(true) {
                self.draw.layout = lyrics::LAYOUT;
            }
        }
        Ok(Act { show, colors, look: look.clone(), palette })
    }

    /// Frame `i` as RGB. `mix` is how much of the drop's scene shows, `fade` 0 is black, `overlay` is the title's opacity.
    pub fn frame(&mut self, act: &Act, i: usize, mix: f64, fade: f64, overlay: f64) -> Result<Vec<u8>, String> {
        let look = &act.look;
        let [main, drop, ring] = self.scenes.get_disjoint_mut([look.main.as_str(), look.drop.as_deref().unwrap_or(""), ring_of(look)]);
        let shot = Shot { palette: act.palette, seed: look.seed, mix, fade, overlay };
        self.draw.frame(&act.show, i, main.ok_or("the look is not set up")?, drop, ring, &shot)
    }

    /// Frame `i` on its own. A scene that reads its own past first draws the 150 frames before it.
    pub fn still(&mut self, act: &Act, i: usize) -> Result<Vec<u8>, String> {
        let main = self.scenes.get(&act.look.main).ok_or("the look is not set up")?;
        if main.feedback {
            self.draw.reset(main);
            for j in i.saturating_sub(150)..i {
                self.frame(act, j, 0., 1., 0.)?;
            }
        }
        self.frame(act, i, 0., 1., 0.)
    }
}

fn ring_of(look: &Look) -> &str {
    look.circle.as_deref().unwrap_or("circle_none")
}
