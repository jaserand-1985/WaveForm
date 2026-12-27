//! A song and a look made ready to draw. Pictures and videos both start here (`stviz/preview.py`, `stviz/pipeline.py`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use image::RgbImage;
use serde_json::{Value, json};

use crate::config;
use crate::cover::{self, Closet, Dress, Middle};
use crate::footage;
use crate::logo::{self, Logo, Signs};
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
        let mut track = Track::decode(path, cfg["timing"]["trim_silence"].as_bool().unwrap_or(true)).map_err(|e| {
            eprintln!("{}: {}", name(), e.trim_end());
            format!("ffmpeg could not read {}. Is the file whole and playable?", name())
        })?;
        track.hear_drums(root, path, cfg)?;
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
/// The file of the owner's logo, when it was written, and whether the logo takes the looks' colors.
type Sign = (PathBuf, Option<SystemTime>, bool);

/// A renderer that compiles each scene once and keeps it for the next look.
pub struct Stage {
    pub draw: Renderer,
    /// Width and height.
    pub size: (u32, u32),
    root: PathBuf,
    scenes: HashMap<String, Scene>,
    /// The pictures on the graphics card now.
    shown: Option<Pictures>,
    /// The owner's logo there. Without a `Logo` its file could not be used.
    mark: Option<(Sign, Option<Logo>)>,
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
    /// What the owner's logo does in it.
    logo: Option<logo::Show>,
    /// Why no video can be made of it: it shows footage where the song has none.
    pub unfilmed: Option<String>,
    /// Per frame, whether a look on screen shows the song's footage.
    films: Vec<bool>,
}

impl Act<'_> {
    /// Where the owner's logo is in it.
    pub fn signs(&self) -> Signs {
        self.logo.as_ref().map(|l| l.signs).unwrap_or_default()
    }

    /// Where a look on screen shows the song's footage, of these frames only.
    pub fn films_in(&self, frames: std::ops::Range<usize>) -> Vec<bool> {
        self.films.iter().enumerate().map(|(i, films)| *films && frames.contains(&i)).collect()
    }

    /// Whether it shows the song's own footage somewhere.
    pub fn films(&self) -> bool {
        self.films.contains(&true)
    }

    /// Frames of the video before the song, in the dark, with the logo.
    pub fn opening(&self) -> usize {
        self.logo.as_ref().map_or(0, |l| (l.lead * self.show.frames.fps as f64).round() as usize)
    }

    /// `i` frames into the song, below zero before it, with `circle` of a look on screen that has one.
    fn logo_at(&self, i: i64, circle: f64) -> Option<logo::Now> {
        self.logo.as_ref()?.at(i as f64 / self.show.frames.fps as f64, circle)
    }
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

/// Per frame, whether one of the looks that `filmed` names is on screen, coming and going included.
fn films(cast: &[(String, String)], cues: &[Cue], filmed: impl Fn(&str) -> bool) -> Vec<bool> {
    let filmed: Vec<bool> = cast.iter().map(|(id, _)| filmed(id)).collect();
    cues.iter().map(|cue| [cue.from, cue.to].iter().any(|&k| filmed[k] && cue.shows(k))).collect()
}

/// Where a video of `look` would show the song's footage: `films` without a stage.
pub fn shows_footage(root: &Path, cfg: &Value, look: &Look, frames: &Frames) -> Vec<bool> {
    let cast = cast(look);
    films(&cast, &cues(look, &cast, frames, share(cfg)), |id| scenes::reads_footage(root, id))
}

/// How much of the song the look of the drops gets at most, where nobody asked for one.
fn share(cfg: &Value) -> f64 {
    cfg["look"]["drop_scene_share"].as_f64().unwrap_or(0.35)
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
        Ok(Self { draw, root: root.to_path_buf(), size: (width, height), scenes: HashMap::new(), shown: None, mark: None })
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
        let cues = cues(look, &cast, &show.frames, share(cfg));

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
        let films = films(&cast, &cues, |id| self.scenes[id].reads("u_footage"));
        let footage = if films.contains(&true) { footage::of(cfg, &song.title) } else { vec![] };
        self.draw.set_footage(&footage, fps, duration)?;
        let unfilmed = self.draw.unfilmed(&films);
        let logo = self.logo(cfg)?.map(|logo| logo::Show::new(cfg, logo, duration, song.track.analysis.swings(logo::AHEAD, duration)));
        Ok(Act { show, colors, look: look.clone(), palette, climax, cast, cues, logo, unfilmed, films })
    }

    /// The owner's logo, on the graphics card. One that cannot be used is left out, and the log says why.
    fn logo(&mut self, cfg: &Value) -> Result<Option<&Logo>, String> {
        let Some(path) = logo::wanted(&self.root, cfg) else { return Ok(None) };
        let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let key = (path, written, cfg["logo"]["recolor"] != false);
        if self.mark.as_ref().is_none_or(|(have, _)| *have != key) {
            self.mark = None;
            let logo = Logo::open(&key.0).inspect_err(|e| eprintln!("warning: no logo: {e}")).ok();
            self.draw.set_logo(logo.as_ref(), key.2)?;
            self.mark = Some((key, logo));
        }
        Ok(self.mark.as_ref().and_then(|(_, logo)| logo.as_ref()))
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
        let main = main.ok_or("the look is not set up")?;
        let mix = f64::from(cue.mix);
        let has = |scene: &Scene| f64::from(u8::from(scene.has_circle()));
        let circle = has(main) * (1. - mix) + drop.as_ref().map_or(has(main), |d| has(d)) * mix;
        let logo = act.logo_at(i as i64, circle);
        // At the end the title is under the logo.
        let under = if act.signs().credits { logo.map_or(0., |l| l.title) } else { overlay * fade };
        let shot = Shot { palette: act.palette, seed: act.look.seed, mix, way: cue.way, fade, overlay: [overlay, under], logo };
        self.draw.frame(&act.show, i, main, drop, ring, drop_ring, &shot)
    }

    /// The frame of the video that comes `before` this many before the song's first: the dark, with the logo.
    pub fn opening(&mut self, act: &Act, before: usize) -> Result<Vec<u8>, String> {
        let first = act.cues.first().map_or(0, |cue| cue.from);
        let main = self.scenes.get(&act.cast[first].0).ok_or("the look is not set up")?;
        let logo = act.logo_at(-(before as i64), f64::from(u8::from(main.has_circle())));
        let shot = Shot { palette: act.palette, seed: act.look.seed, mix: 0., way: Way::Fade, fade: 0., overlay: [0.; 2], logo };
        self.draw.before(&act.show, main, &shot)
    }

    /// The first frame that is drawn to get ready for frame `i`: a scene that reads its own past first draws 150 of them.
    pub fn runs_up_from(&self, act: &Act, i: usize) -> usize {
        if self.reads_its_past(act) { i.saturating_sub(150) } else { i }
    }

    fn reads_its_past(&self, act: &Act) -> bool {
        act.cast.iter().filter_map(|(id, _)| self.scenes.get(id)).any(|s| s.feedback)
    }

    /// Get ready to draw frame `i` without those before it.
    pub fn run_up(&mut self, act: &Act, i: usize) -> Result<(), String> {
        if self.reads_its_past(act) {
            // Also for the first frame of all, which has no past: this stage may have drawn a later one before.
            act.cast.iter().filter_map(|(id, _)| self.scenes.get(id)).for_each(|s| self.draw.reset(s));
        }
        for j in self.runs_up_from(act, i)..i {
            self.frame(act, j, 1., 0.)?;
        }
        Ok(())
    }

    /// Have the footage at hand that comes on screen soon after frame `i`. A video waits for it, Play cannot.
    pub fn look_ahead(&self, act: &Act, i: usize) {
        self.draw.ready_footage(&act.films, i);
    }

    /// Frame `i` on its own.
    pub fn still(&mut self, act: &Act, i: usize) -> Result<Vec<u8>, String> {
        self.run_up(act, i)?;
        self.frame(act, i, 1., 0.)
    }
}
