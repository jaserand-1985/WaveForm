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
use crate::projection::{EXACT, ExactEvent, Frames, Track};
use crate::render::{Renderer, Scene, Shot};
use crate::rings::Style;
use crate::scenes;
use crate::story::{self, Cue, Part, Way};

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

/// Behind the main scene, behind the looks of the other kind (`Renderer::channel`), and what is in the disc.
type Pictures = (Rc<RgbImage>, Option<Rc<RgbImage>>, Rc<Middle>);

/// A renderer that compiles each scene once and keeps it for the next look.
pub struct Stage {
    pub draw: Renderer,
    /// Width and height.
    pub size: (u32, u32),
    root: PathBuf,
    scenes: HashMap<String, Scene>,
    /// The pictures on the graphics card now.
    shown: Option<Pictures>,
}

/// One look of one song on a stage.
pub struct Act<'a> {
    pub show: Playback<'a>,
    /// The look's five colors as hex.
    pub colors: Vec<String>,
    look: Look,
    palette: [[f32; 3]; 5],
    /// The main look saves something for the song's climax (`Climax`).
    pub climax: bool,
    /// The looks that play in it and the ring of each: `look.main` first, then the drops'.
    pub cast: Vec<(String, String)>,
    /// Per frame, which of them is on screen.
    pub cues: Vec<Cue>,
}

/// The looks of a video with their rings. A look that plays two parts is one.
fn cast(look: &Look) -> Vec<(String, String)> {
    let ring = |circle: &Option<String>| circle.clone().unwrap_or_else(|| "circle_none".into());
    let mut cast = vec![(look.main.clone(), ring(&look.circle))];
    let drop = look.drop.iter().map(|d| (d.clone(), look.drop_circle.clone().unwrap_or_else(|| ring(&look.circle))));
    for (id, circle) in drop.chain(look.parts.values().map(|role| (role.look.clone(), role.circle.clone()))) {
        if cast.iter().all(|(have, _)| *have != id) {
            cast.push((id, circle));
        }
    }
    cast
}

/// Which of the cast is on screen in each frame.
fn cues(look: &Look, cast: &[(String, String)], frames: &Frames, share: f64) -> Vec<Cue> {
    if !look.parts.is_empty() {
        let of = |id: &str| cast.iter().position(|(have, _)| have == id);
        let own = |part| look.parts.get(&part).and_then(|role| of(&role.look));
        let drop = || own(Part::Drop).or_else(|| of(look.drop.as_ref()?)).or(Some(0));
        return story::cues(frames, &story::spans(frames), |part| match part {
            Part::Build => own(part),
            Part::Drop => drop(),
            Part::Last => own(part).or_else(drop),
            _ => own(part).or(Some(0)),
        });
    }
    let mix = match (&look.drop, &look.drop_circle) {
        (None, _) => return vec![Cue::only(0); frames.n],
        (_, Some(_)) => frames.whole_drops(),
        _ => frames.mix(share),
    };
    mix.into_iter().map(|mix| Cue { from: 0, to: 1, mix, way: Way::Fade }).collect()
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
        let cast = cast(look);
        for (id, ring) in &cast {
            rest = rest.max(self.scene(id)?.disc[2]);
            self.scene(ring)?;
        }
        let meta = &self.scenes[&look.main].meta;
        let channel = self.scenes[&look.main].is_channel();
        let climax = meta["climax"] == true;
        // How a drop lands is what the look of the drops asks.
        let on_drops = [Part::Drop, Part::Last].iter().find_map(|part| Some(&look.parts.get(part)?.look));
        let drop_meta = look.drop.as_ref().or(on_drops).map(|id| &self.scenes[id].meta);
        let show = Playback::new(&song.track, &song.events, fps, Style::from_mood(look.mood), meta, drop_meta)?;
        let cues = cues(look, &cast, &show.frames, cfg["look"]["drop_scene_share"].as_f64().unwrap_or(0.35));

        self.draw.react = serde_json::from_value(json!(cover::reacting(cfg.get("react"), own))).map_err(|e| e.to_string())?;
        self.draw.framing = cover::framing(own);
        let (name, colors) = cover::look_colors(&self.root, &song.art, &look.palette, own)?;
        let given = cover::recolored(own) || matches!(name.as_str(), "cover" | "emblem");
        // The Default looks know only the cover's colors and the channel's.
        let name = if channel && !given { "emblem" } else { &name };
        let px = ((rest * f64::from(self.size.1) * 1.06).ceil() as u32).max(8);
        let dress = Dress::new(cfg, own, name, given.then_some(&colors[..]));
        let mut closet = song.closet.borrow_mut();
        let (behind, middle) = dress.pictures(&self.root, &song.art, meta, px, &mut closet)?;
        // The Default looks spread another picture behind them than the worlds do. The disc keeps the main look's.
        let other = cast.iter().map(|(id, _)| &self.scenes[id]).find(|s| s.is_channel() != channel);
        let drop_behind = match other {
            Some(other) => Some(dress.pictures(&self.root, &song.art, &other.meta, px, &mut closet)?.0),
            None => None,
        };
        let same = |shown: &Pictures| {
            let both = match (&shown.1, &drop_behind) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            };
            (both && Rc::ptr_eq(&shown.0, &behind), Rc::ptr_eq(&shown.2, &middle))
        };
        let (same_art, same_middle) = self.shown.as_ref().map_or((false, false), same);
        self.shown = None;
        if !same_art {
            self.draw.set_art(&behind, drop_behind.as_deref())?;
        }
        if !same_middle {
            self.draw.set_cover(Some(&middle))?;
        }
        self.shown = Some((behind, drop_behind, middle));

        let palette = scenes::hex_to_linear(&colors).try_into().map_err(|_| "a look has five colors")?;
        self.draw.set_lyrics(None);
        self.draw.layout = (0., 1.);
        self.draw.channel = Some(channel);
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
        Ok(Act { show, colors, look: look.clone(), palette, climax, cast, cues })
    }

    /// Frame `i` as RGB. `fade` 0 is black, `overlay` is the title's opacity.
    pub fn frame(&mut self, act: &Act, i: usize, fade: f64, overlay: f64) -> Result<Vec<u8>, String> {
        let cue = act.cues[i];
        let (main, ring) = &act.cast[cue.from];
        let next = act.cast.get(cue.to).filter(|_| cue.to != cue.from);
        // Two looks with the same ring keep it.
        let (drop, drop_ring) = (next.map(|(id, _)| id.as_str()), next.map(|(_, r)| r.as_str()).filter(|r| r != ring));
        let ids = [main.as_str(), drop.unwrap_or("no other look"), ring, drop_ring.unwrap_or("no other ring")];
        let [main, drop, ring, drop_ring] = self.scenes.get_disjoint_mut(ids);
        let shot = Shot { palette: act.palette, seed: act.look.seed, mix: f64::from(cue.mix), way: cue.way, fade, overlay };
        self.draw.frame(&act.show, i, main.ok_or("the look is not set up")?, drop, ring, drop_ring, &shot)
    }

    /// Frame `i` on its own. A scene that reads its own past first draws the 150 frames before it.
    pub fn still(&mut self, act: &Act, i: usize) -> Result<Vec<u8>, String> {
        let scenes: Vec<&Scene> = act.cast.iter().filter_map(|(id, _)| self.scenes.get(id)).collect();
        if scenes.iter().any(|s| s.feedback) {
            scenes.iter().for_each(|s| self.draw.reset(s));
            for j in i.saturating_sub(150)..i {
                self.frame(act, j, 1., 0.)?;
            }
        }
        self.frame(act, i, 1., 0.)
    }
}
