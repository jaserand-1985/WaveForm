//! Draws one frame: the scenes, the ring layer, bloom and the final pass, to RGB bytes ready for ffmpeg (`Engine` in
//! `stviz/gl.py`). The look itself lives in `shaders/`. This file moves data in and pixels out.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use image::{RgbImage, RgbaImage};
use serde::Deserialize;
use serde_json::Value;

use crate::cover::Middle;
use crate::flight::{self, Flight};
use crate::footage::{Footage, Piece, Shown};
use crate::gpu::{Blend, Context, Format, Hide, Models, Program, Running, Target, Texture};
use crate::growth;
use crate::logo::{self, Logo};
use crate::lyric_track::{Now, Track};
use crate::playback::{CLOCKS, HISTORY, Moment, Pace, Playback, SPECTRUM, WAVE};
use crate::record;
use crate::sampling::Stream;
use crate::scenes;
use crate::shaders::{self, FULL, RIBBON, STRIPS, Source};
use crate::sky::{self, Sky};
use crate::solid;
use crate::story::{GONE, UNSEEN, Way};
use crate::tape;

/// A scene's settings for the passes after it. Its meta "post" overrides any of these.
#[derive(Clone, Copy, Deserialize)]
#[serde(default)]
struct Post {
    bloom: f64,
    threshold: f64,
    exposure: f64,
    vignette: f64,
    ca: f64,
    grain: f64,
    sat: f64,
    contrast: f64,
    /// The zoom on each kick, times this, then the same for a drop's zoom and its white flash.
    punch: f64,
    punch_impact: f64,
    flash: f64,
    /// How much darker and duller it gets before a drop.
    build: f64,
}

impl Default for Post {
    fn default() -> Self {
        Self {
            bloom: 0.9,
            threshold: 0.7,
            exposure: 1.,
            vignette: 0.35,
            ca: 1.,
            grain: 1.,
            sat: 1.,
            contrast: 1.,
            punch: 1.,
            punch_impact: 1.,
            flash: 1.,
            build: 1.,
        }
    }
}

impl Post {
    fn mix(self, to: Self, k: f64) -> Self {
        let at = |a: f64, b: f64| lerp(a, b, k);
        Self {
            bloom: at(self.bloom, to.bloom),
            threshold: at(self.threshold, to.threshold),
            exposure: at(self.exposure, to.exposure),
            vignette: at(self.vignette, to.vignette),
            ca: at(self.ca, to.ca),
            grain: at(self.grain, to.grain),
            sat: at(self.sat, to.sat),
            contrast: at(self.contrast, to.contrast),
            punch: at(self.punch, to.punch),
            punch_impact: at(self.punch_impact, to.punch_impact),
            flash: at(self.flash, to.flash),
            build: at(self.build, to.build),
        }
    }
}

/// Reactions every scene gets for free (`gl.HOUSE`, where the owner's reasons for these numbers are kept).
mod house {
    /// Zoom on a kick at full size and on a drop, as a fraction of the frame.
    pub const PUNCH: f64 = 0.0124;
    pub const PUNCH_IMPACT: f64 = 0.045;
    pub const FLASH: f64 = 1.0;
    /// Color fringe at the corners: at rest, on a kick, on a drop.
    pub const CA: f64 = 0.0015;
    pub const CA_KICK: f64 = 0.006;
    pub const CA_IMPACT: f64 = 0.02;
    pub const BLOOM_KICK: f64 = 0.14;
    pub const BLOOM_IMPACT: f64 = 0.8;
    pub const BUILD_DIM: f64 = 0.12;
    pub const BUILD_VIGNETTE: f64 = 0.25;
    pub const BUILD_DESAT: f64 = 0.15;
    pub const GRAIN: f64 = 0.018;
    pub const COVER_HAZE: f64 = 0.3;
    /// How much of a kick's light a scene shows unless its meta "kick_light" says.
    pub const KICK_LIGHT: f64 = 0.75;
}

/// The share of a frame its sub-frames are spread over.
const SHUTTER: f64 = 0.5;

/// The most maps a scene can have, and the first texture unit of theirs. The song's tape comes after them.
pub const MAPS: usize = 4;
const MAPS_AT: u32 = 9;
const TAPE_AT: u32 = MAPS_AT + MAPS as u32;
const SKY_AT: u32 = TAPE_AT + 1;

/// The strength of the house reactions, 1 as WaveForm has them (`config.toml` [react], or the song's own).
#[derive(Clone, Copy, Deserialize)]
#[serde(default)]
pub struct React {
    pub camera: f64,
    pub kick_light: f64,
    pub flash: f64,
}

impl Default for React {
    fn default() -> Self {
        Self { camera: 1., kick_light: 1., flash: 1. }
    }
}

/// A compiled scene and the pictures it draws into.
pub struct Scene {
    pub id: String,
    pub meta: Value,
    program: Program,
    post: Post,
    kick_light: f64,
    /// Centre and resting radius.
    pub disc: [f64; 3],
    /// Shade, rays, dust, shock, rim, reach, pulse.
    fx: [f64; 7],
    particles: usize,
    ribbons: Option<Ribbons>,
    solids: Option<Solids>,
    maps: Vec<Map>,
    pace: Pace,
    eye: Option<Eye>,
    /// The scene reads its own last frame, so it has two pictures and draws into them in turn.
    pub feedback: bool,
    pictures: Vec<Target>,
    next: usize,
}

impl Scene {
    fn has(&self, key: &str) -> bool {
        self.meta.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// One of the Default looks, which have a badge in the disc and the cover as a backdrop.
    pub fn is_channel(&self) -> bool {
        self.meta.get("disc_art").and_then(Value::as_str) == Some("emblem")
    }

    /// Whether it has a circle for the owner's logo: the cover's disc, or an eye.
    pub fn has_circle(&self) -> bool {
        self.eye.is_some() || self.has_disc()
    }

    /// Whether the cover's disc shows in it. A look that carries the cover in its world has none.
    fn has_disc(&self) -> bool {
        self.meta.get("cover").is_none()
    }

    fn programs(&self) -> impl Iterator<Item = &Program> {
        let (ribbons, solids) = (self.ribbons.as_ref(), self.solids.as_ref());
        [
            Some(&self.program),
            ribbons.map(|r| &r.program),
            ribbons.and_then(|r| r.hiding.as_ref()),
            solids.map(|s| &s.program),
            solids.and_then(|s| s.veil.as_ref()),
        ]
        .into_iter()
        .flatten()
    }

    pub fn reads(&self, uniform: &str) -> bool {
        self.programs().any(|p| p.uniforms.contains_key(uniform))
    }
}

/// A picture that a scene draws once, before anything else, and reads in every frame.
struct Map {
    size: (u32, u32),
    /// What draws it, for one that asks for the video's seed: it is drawn again for another.
    seeded: Option<Program>,
    drawn: Option<(Texture, f64)>,
}

/// The ribbons of a scene, which it draws over its full-screen pass and under its particles, each over the ones before it.
struct Ribbons {
    program: Program,
    /// Marks where they hide the full-screen pass, so that it is not drawn there.
    hiding: Option<Program>,
    count: usize,
    /// One sub-frame. A ribbon is before what is behind it at that moment only, so each is finished here before it is added up.
    sheet: Target,
}

/// The solid models of a scene. They are drawn first, each hiding what is behind it, then its full-screen pass and its particles where none
/// of them is, and at last its veil over all of it.
struct Solids {
    program: Program,
    veil: Option<Program>,
    models: Models,
    shapes: usize,
    levels: usize,
    /// One sub-frame, as with ribbons.
    sheet: Target,
}

/// A circle of its own in a look without the cover's disc: a black hole, a ball. In the scene's head,
/// `"eye": {"at": [x, y, radius], "sway": [x, y, radius], "pace": [x, y, radius]}`. It sways from the seed on with the look's
/// clock, across as a cosine, the others as sines. In a look that names a disc it beats as that does.
#[derive(Clone, Copy, Deserialize)]
struct Eye {
    at: [f64; 3],
    #[serde(default)]
    sway: [f64; 3],
    #[serde(default)]
    pace: [f64; 3],
}

impl Eye {
    fn place(&self, clock: f64, seed: f64) -> [f64; 3] {
        let [x, y, r] = self.pace.map(|pace| pace * clock + TAU * seed);
        let [far, high, wide] = self.sway;
        [self.at[0] + far * x.cos(), self.at[1] + high * y.sin(), self.at[2] + wide * r.sin()]
    }
}

/// What the video decides about one frame.
pub struct Shot {
    /// Five colors in linear light, background to hot accent.
    pub palette: [[f32; 3]; 5],
    /// 0 to 1, the same for a whole render.
    pub seed: f64,
    /// How much of the second scene is on screen, and how it takes the first one's place.
    pub mix: f64,
    pub way: Way,
    /// 0 is black.
    pub fade: f64,
    /// Opacity of the title card, and of the title under the logo at the end, which is in the overlay's upper part.
    pub overlay: [f64; 2],
    /// What shows of the owner's logo (`Renderer::set_logo`).
    pub logo: Option<logo::Now>,
}

/// The disc and ring settings of one frame, shared by every scene in it.
struct Disc {
    place: [f64; 3],
    rest: f64,
    fx: [f64; 7],
    /// Where the owner's logo may be, and how much of that is this disc.
    circle: [f64; 3],
    own: f64,
}

/// What one scene is drawn with besides the song.
struct Around<'a> {
    disc: &'a Disc,
    kick_light: f64,
    /// This frame's ring layer, for a scene that shows it a second time.
    ring: Option<Texture>,
    /// The picture behind it.
    art: Texture,
}

/// How far out of focus the picture behind the logo at a video's end is: a radius, as a share of its height.
const OUT_OF_FOCUS: f64 = 0.016;
/// How far the logo's cut edges bend what is behind them, as a share of its height.
const BENDS: f64 = 0.07;

/// The owner's logo on the graphics card (`logo.rs`).
struct Mark {
    plate: Texture,
    slopes: Texture,
    arm: Option<Texture>,
    /// The plate's size and the letters', the arm's place on both pictures, its picture's size and pixels to one of the plate's.
    size: [f64; 4],
    pivot: [f64; 4],
    arm_size: [f64; 2],
    finer: f64,
    way: Vec<[f32; 4]>,
    /// It takes the look's colors.
    dyed: bool,
}

pub struct Renderer {
    context: Context,
    root: PathBuf,
    size: (u32, u32),
    /// Sub-frames averaged into each frame, for smooth edges and motion blur. At least one; each frame can have its own.
    pub samples: usize,
    spectrum: Texture,
    wave: Texture,
    /// The whole song, for a scene that remembers it (`growth.rs`).
    memory: Texture,
    /// The whole song as land, for the look that plays it as a record (`record.rs`).
    land: Texture,
    /// Whose land that is (`Record::id`).
    landed: Cell<u64>,
    /// The whole song, for a scene that shows what was (`tape.rs`), and which song's it is.
    tape: Texture,
    taped: Cell<u64>,
    /// The song's own videos, for the look that shows them (`footage.rs`), and their frame of this moment.
    footage: RefCell<Footage>,
    film: Texture,
    /// The films' skies, for the look that draws its own light into them (`sky.rs`): where they are open, and what is told of them.
    open: RefCell<Footage>,
    opened: Texture,
    skies: Vec<Sky>,
    noise: Texture,
    black: Texture,
    /// Behind the scenes, and behind those that show another picture (`channel`).
    art: [Option<Texture>; 2],
    overlay: Option<Texture>,
    cover: Option<Texture>,
    /// The disc's diameter as a share of its picture's side.
    cover_k: f64,
    badge_light: u8,
    meter_colors: ([f64; 3], [f64; 3]),
    logo: Option<Mark>,
    /// Half size, quarter size and so on.
    bloom: Vec<Target>,
    /// The scenes out of focus, at half the size.
    soft: Target,
    out: Target,
    down: Program,
    up: Program,
    composite: Program,
    add: Program,
    pub react: React,
    lyrics: Option<Track>,
    /// How far the Default looks' figure moves up and how large it stays, to make room for lyrics (`lyrics::LAYOUT`).
    pub layout: (f64, f64),
    /// The look the pictures were set for is a Default one (`Scene::is_channel`). A scene of the other kind has the second
    /// picture behind it. `None`: whatever the first scene of a frame is.
    pub channel: Option<bool>,
    /// The song's own framing (`cover::framing`): how much of the cover shows behind a look, its vignette, its light.
    pub framing: (f64, f64, f64),
}

/// Tell a program in use where the flight is. `middle` is where it is in the middle of the frame.
fn fly(run: &Running, view: &flight::View, middle: &flight::View) {
    let with = |v: [f64; 3], w: f64| [v[0], v[1], v[2], w];
    run.set("u_eye", view.eye.at)
        .set("u_right", view.eye.right)
        .set("u_up", view.eye.up)
        .set("u_ahead", view.eye.ahead)
        .set("u_focal", view.eye.focal)
        .set("u_near", flight::NEAR)
        .set("u_moved", Flight::moved(middle, view))
        .set("u_sun", with(view.sun, view.out))
        .set("u_shade", with(view.shade, view.flood))
        .set("u_dawn", [view.since, view.size, view.flown, view.past]);
}

fn lerp(a: f64, b: f64, k: f64) -> f64 {
    (1. - k) * a + k * b
}

fn halton(mut i: usize, base: usize) -> f64 {
    let (mut step, mut sum) = (1., 0.);
    while i > 0 {
        step /= base as f64;
        sum += step * (i % base) as f64;
        i /= base;
    }
    sum
}

impl Renderer {
    pub fn new(root: &Path, width: u32, height: u32, samples: usize) -> Result<Self, String> {
        if height < 32 || width < 2 || samples == 0 {
            return Err(format!("cannot draw {width}x{height} with {samples} samples"));
        }
        let context = Context::open()?;
        let post = |name: &str| context.program(&Source::post(root, name)?).map_err(|e| format!("{name}.glsl: {e}"));
        let (down, up, composite, add) = (post("down")?, post("up")?, post("composite")?, post("add")?);
        context.start(&down).set("u_a", 0).set("u_b", 1).set("u_r", 2);
        context.start(&add).set("u_sheet", 0);
        let last = context.start(&composite);
        for (unit, name) in ["u_a", "u_b", "u_bloom", "u_overlay", "u_cover", "u_r", "u_l0", "u_l1", "u_l2", "u_logo", "u_logo_slope", "u_logo_arm", "u_soft"]
            .into_iter()
            .enumerate()
        {
            last.set(name, unit as i32);
        }
        let mut bloom = Vec::new();
        let (mut w, mut h) = (width / 2, height / 2);
        while h >= 16 && bloom.len() < 7 {
            bloom.push(context.target(w, h, Format::Light)?);
            (w, h) = (w / 2, h / 2);
        }
        Ok(Self {
            root: root.to_path_buf(),
            size: (width, height),
            samples,
            spectrum: context.texture(SPECTRUM as u32, HISTORY as u32, Format::Grey, None)?,
            wave: context.texture(WAVE as u32, 1, Format::Pair, None)?,
            memory: context.texture(growth::COLS as u32, growth::ROWS as u32, Format::Grey, None)?,
            land: context.texture(record::COLS as u32, record::ROWS as u32, Format::Rgba, None)?,
            landed: Cell::new(0),
            tape: context.texture(tape::COLS as u32, tape::ROWS as u32, Format::Rgba, None)?,
            taped: Cell::new(0),
            footage: RefCell::new(Footage::open(root, &[], (width, height), 60, 0.)),
            film: context.texture(1, 1, Format::Rgba, Some(&[0; 4]))?,
            open: RefCell::new(Footage::open(root, &[], (width, height), 60, 0.)),
            opened: context.texture(1, 1, Format::Rgba, Some(&[0; 4]))?,
            skies: vec![],
            noise: context.cube(64, &Stream::noise().bytes(4 * 64 * 64 * 64))?,
            black: context.texture(1, 1, Format::Rgba, Some(&[0; 4]))?,
            art: [None; 2],
            overlay: None,
            cover: None,
            cover_k: 1.,
            badge_light: 0,
            meter_colors: Default::default(),
            logo: None,
            bloom,
            soft: context.target(width / 2, height / 2, Format::Light)?,
            out: context.target(width, height, Format::Rgba)?,
            down,
            up,
            composite,
            add,
            react: React::default(),
            lyrics: None,
            layout: (0., 1.),
            channel: None,
            framing: (0., 1., 1.),
            context,
        })
    }

    /// The graphics card and driver, for the log.
    pub fn card(&self) -> String {
        format!("{} | {}", self.context.renderer, self.context.version)
    }

    pub fn scene(&self, id: &str) -> Result<Scene, String> {
        let meta = scenes::scene_meta(&self.root, id)?;
        let (disc, _, fx) = scenes::disc_spec(&self.root, &meta)?;
        let (program, ribbons, hiding) = self.context.scene(&self.root, &meta)?;
        let solids = self.solids(id, &meta)?;
        let more = solids.iter().flat_map(|s| [Some(&s.program), s.veil.as_ref()]).flatten();
        for program in [Some(&program), ribbons.as_ref(), hiding.as_ref()].into_iter().flatten().chain(more) {
            self.units(program);
        }
        let ask = |key: &str| meta.get(key).filter(|v| !v.is_null()).cloned();
        let wrong = |key: &str, e: serde_json::Error| format!("{id}: meta '{key}': {e}");
        let feedback = ask("feedback").and_then(|v| v.as_bool()).unwrap_or(false);
        let (w, h) = self.size;
        Ok(Scene {
            id: id.to_string(),
            post: ask("post").map(serde_json::from_value).transpose().map_err(|e| wrong("post", e))?.unwrap_or_default(),
            pace: ask("clock").map(serde_json::from_value).transpose().map_err(|e| wrong("clock", e))?,
            eye: ask("eye").map(serde_json::from_value).transpose().map_err(|e| wrong("eye", e))?,
            kick_light: ask("kick_light").and_then(|v| v.as_f64()).unwrap_or(house::KICK_LIGHT),
            fx: ["shade", "rays", "dust", "shock", "rim", "reach", "pulse"].map(|k| fx[k]),
            particles: shaders::particles(&meta),
            ribbons: ribbons
                .map(|program| {
                    let sheet = if hiding.is_some() { self.context.deep_target(w, h, Format::Light) } else { self.context.target(w, h, Format::Light) };
                    Ok::<_, String>(Ribbons { program, hiding, count: shaders::ribbons(&meta), sheet: sheet? })
                })
                .transpose()?,
            solids,
            maps: self.maps(id, &meta)?,
            pictures: (0..if feedback { 2 } else { 1 }).map(|_| self.context.target(w, h, Format::Light)).collect::<Result<_, _>>()?,
            disc,
            program,
            feedback,
            next: 0,
            meta,
        })
    }

    /// Tell a scene's program which texture is where.
    fn units(&self, program: &Program) {
        let running = self.context.start(program);
        let names =
            ["u_spec", "u_wave", "u_prev", "u_art", "u_noise", "u_ring", "u_memory", "u_land", "u_footage", "u_map0", "u_map1", "u_map2", "u_map3", "u_tape", "u_sky"];
        for (unit, name) in names.into_iter().enumerate() {
            running.set(name, unit as i32);
        }
    }

    fn solids(&self, id: &str, meta: &Value) -> Result<Option<Solids>, String> {
        let made = |source: Source| self.context.program(&source).map_err(|e| format!("scene '{id}' failed to compile (line numbers are for {id}.glsl):\n{e}"));
        let Some(source) = Source::solids(&self.root, meta)? else { return Ok(None) };
        let (program, veil) = (made(source)?, Source::veil(&self.root, meta)?.map(made).transpose()?);
        let (cuts, (w, h)) = (solid::cuts(self.size.1), self.size);
        let shapes = solid::ice(cuts);
        let models = self.context.models(&shapes)?;
        Ok(Some(Solids { program, veil, models, shapes: shapes.len(), levels: cuts, sheet: self.context.deep_target(w, h, Format::Light)? }))
    }

    /// A scene's maps, drawn but for those that ask for a seed. A small picture has smaller ones.
    fn maps(&self, id: &str, meta: &Value) -> Result<Vec<Map>, String> {
        let less = match self.size.1 {
            0..400 => 4,
            400..1080 => 2,
            _ => 1,
        };
        let sizes = shaders::maps(meta).into_iter().enumerate();
        sizes
            .map(|(k, (w, h))| {
                let source = Source::map(&self.root, meta, k)?;
                let program =
                    self.context.program(&source).map_err(|e| format!("scene '{id}': its map {k} failed to compile (line numbers are for {id}.glsl):\n{e}"))?;
                self.units(&program);
                let mut map = Map { size: ((w / less).max(4), (h / less).max(4)), seeded: None, drawn: None };
                if program.uniforms.contains_key("u_seed") {
                    map.seeded = Some(program);
                } else {
                    map.drawn = Some((self.map(&program, map.size, 0.)?, 0.));
                }
                Ok(map)
            })
            .collect()
    }

    fn map(&self, program: &Program, (width, height): (u32, u32), seed: f64) -> Result<Texture, String> {
        self.context.bind_cube(4, self.noise);
        self.context.start(program).set("u_seed", seed);
        self.context.map(program, width, height)
    }

    /// Draw the maps that another video's seed made, or none yet.
    fn seed(&self, scene: &mut Scene, seed: f64) -> Result<(), String> {
        for map in &mut scene.maps {
            if let Some(program) = &map.seeded
                && map.drawn.is_none_or(|(_, of)| of != seed)
            {
                if let Some((old, _)) = map.drawn.take() {
                    self.context.free(old);
                }
                map.drawn = Some((self.map(program, map.size, seed)?, seed));
            }
        }
        Ok(())
    }

    /// The song's own videos for the look that shows them, in a video of `fps` frames a second of a song of `seconds`.
    pub fn set_footage(&mut self, pieces: &[Piece], fps: usize, seconds: f64) -> Result<(), String> {
        let have = self.footage.get_mut();
        if have.is(pieces, self.size, fps, seconds) {
            return Ok(());
        }
        *have = Footage::open(&self.root, pieces, self.size, fps, seconds);
        if !pieces.is_empty() {
            self.context.free(self.film);
            self.film = self.context.texture(self.size.0, self.size.1, Format::Rgba, None)?;
        }
        let masks = sky::masks(pieces);
        *self.open.get_mut() = Footage::open(&self.root, &masks, self.size, fps, seconds);
        self.skies = Sky::open(pieces)?;
        if !masks.is_empty() {
            self.context.free(self.opened);
            self.opened = self.context.texture(self.size.0, self.size.1, Format::Rgba, None)?;
        }
        Ok(())
    }

    /// Why no video can be made with that footage, which is on screen in these frames (`Footage::problem`).
    pub fn unfilmed(&self, on_screen: &[bool]) -> Option<String> {
        self.footage.borrow().problem(on_screen)
    }

    /// The files of that footage (`Footage::made_with`).
    pub fn filmed_with(&self) -> Value {
        self.footage.borrow().made_with()
    }

    /// Have the footage at hand that comes on screen soon after frame `i` (`Footage::ready`).
    pub fn ready_footage(&self, on_screen: &[bool], i: usize) {
        self.footage.borrow_mut().ready(on_screen, i);
    }

    /// Forget a feedback scene's past, for when it comes back on screen.
    pub fn reset(&self, scene: &Scene) {
        for picture in &scene.pictures {
            self.context.clear(picture);
        }
    }

    fn picture(&self, width: u32, height: u32, rgba: &[u8], old: Option<Texture>) -> Result<Texture, String> {
        if let Some(old) = old {
            self.context.free(old);
        }
        self.context.texture(width, height, Format::Rgba, Some(rgba))
    }

    /// The picture behind the scenes (`Dress::pictures`), and the one behind scenes of the other kind (`channel`).
    pub fn set_art(&mut self, img: &RgbImage, drop: Option<&RgbImage>) -> Result<(), String> {
        for (k, img) in [Some(img), drop].into_iter().enumerate() {
            if let Some(old) = self.art[k].take() {
                self.context.free(old);
            }
            let Some(img) = img else { continue };
            let rgba: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
            let texture = self.picture(img.width(), img.height(), &rgba, None)?;
            self.context.mipmap(texture);
            self.art[k] = Some(texture);
        }
        Ok(())
    }

    /// The title, as large as the frame, with premultiplied alpha, or none. It may be set again every frame.
    pub fn set_overlay(&mut self, img: Option<&RgbaImage>) -> Result<(), String> {
        if img.is_some_and(|img| img.dimensions() != self.size) {
            return Err("the title must match the frame size".into());
        }
        if let Some(old) = self.overlay.take() {
            self.context.free(old);
        }
        self.overlay = img.map(|img| self.picture(img.width(), img.height(), img.as_raw(), None)).transpose()?;
        Ok(())
    }

    /// The disc's picture (`Dress::pictures`), or nothing in the disc.
    pub fn set_cover(&mut self, middle: Option<&Middle>) -> Result<(), String> {
        let old = self.cover.take();
        let Some(middle) = middle else {
            if let Some(old) = old {
                self.context.free(old);
            }
            (self.cover_k, self.badge_light) = (1., 0);
            return Ok(());
        };
        let (w, h) = middle.sprite.dimensions();
        if w != h {
            return Err("the disc's picture must be square".into());
        }
        let texture = self.picture(w, h, middle.sprite.as_raw(), old)?;
        self.context.mipmap(texture);
        self.cover = Some(texture);
        self.cover_k = f64::from(w - 2) / f64::from(w);
        self.badge_light = middle.badge_light;
        self.meter_colors = middle.meter_colors.unwrap_or_default();
        Ok(())
    }

    /// The owner's logo, which `Shot::logo` then shows, or none. `dyed`: in the colors of each look.
    pub fn set_logo(&mut self, logo: Option<&Logo>, dyed: bool) -> Result<(), String> {
        if let Some(old) = self.logo.take() {
            for texture in [Some(old.plate), Some(old.slopes), old.arm].into_iter().flatten() {
                self.context.free(texture);
            }
        }
        let Some(logo) = logo else { return Ok(()) };
        let send = |img: &RgbaImage| -> Result<Texture, String> {
            let texture = self.picture(img.width(), img.height(), img.as_raw(), None)?;
            self.context.mipmap(texture);
            Ok(texture)
        };
        let arm = logo.arm.as_ref();
        let (across, down) = logo.plate.dimensions();
        self.logo = Some(Mark {
            plate: send(&logo.plate)?,
            slopes: send(&logo.slopes)?,
            arm: arm.map(|a| send(&a.picture)).transpose()?,
            size: [f64::from(across), f64::from(down), logo.size[0], logo.size[1]],
            pivot: arm.map_or([0.; 4], |a| [a.pivot[0], a.pivot[1], a.hold[0], a.hold[1]]),
            arm_size: arm.map_or([1.; 2], |a| [f64::from(a.picture.width()), f64::from(a.picture.height())]),
            finer: arm.map_or(0., |a| a.finer),
            way: logo::way(logo.size).chunks_exact(2).map(|p| [p[0][0], p[0][1], p[1][0], p[1][1]]).collect(),
            dyed,
        });
        Ok(())
    }

    /// The song's lyrics from here on, over everything else, or none.
    pub fn set_lyrics(&mut self, track: Option<Track>) {
        if let Some(mut old) = std::mem::replace(&mut self.lyrics, track) {
            old.release(&self.context);
        }
    }

    /// When the song's first line comes and when its last has gone (`Track::span`).
    pub fn sung(&self) -> Option<(f64, f64)> {
        self.lyrics.as_ref()?.span()
    }

    /// 0 to 1: how much of the title's place the lyrics take at `t` (`Track::presence`).
    pub fn lyrics_presence(&self, t: f64) -> f64 {
        self.lyrics.as_ref().map_or(0., |l| l.presence(t))
    }

    /// Draw video frame `i`: width x height x 3 bytes of RGB, the top row first.
    ///
    /// `drop` is the scene that comes in, as on a drop, `shot.mix` how much of it shows. A scene that does not show is not drawn,
    /// unless it reads its own last frame: that one keeps going so it is alive when it comes in. `ring` is the ring
    /// layer drawn over both, turning into `drop_ring` by the mix when there is one. The disc is the main scene's, moving
    /// to the drop scene's by the mix. A scene with "climax" in its meta has a disc that goes its own way through the song.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        show: &Playback,
        i: usize,
        main: &mut Scene,
        mut drop: Option<&mut Scene>,
        mut ring: Option<&mut Scene>,
        mut drop_ring: Option<&mut Scene>,
        shot: &Shot,
    ) -> Result<Vec<u8>, String> {
        for scene in [Some(&mut *main), drop.as_deref_mut(), ring.as_deref_mut(), drop_ring.as_deref_mut()].into_iter().flatten() {
            self.seed(scene, shot.seed)?;
        }
        self.context.write(self.spectrum, SPECTRUM as u32, HISTORY as u32, Format::Grey, &show.spectrum(i));
        self.context.mipmap(self.spectrum);
        let wave: Vec<u8> = show.wave(i).as_flattened().iter().flat_map(|v| v.to_le_bytes()).collect();
        self.context.write(self.wave, WAVE as u32, 1, Format::Pair, &wave);

        let now = show.at(i);
        let mix = if drop.is_some() { shot.mix } else { 0. };
        let other: &Scene = drop.as_deref().unwrap_or(main);
        let kick_light = lerp(main.kick_light, other.kick_light, mix) * self.react.kick_light;
        let post = main.post.mix(other.post, mix);
        let channel = self.channel.unwrap_or(main.is_channel());
        let disc = self.disc(show, i, main, other, mix, shot.seed);

        // The ring comes first, because a scene may mirror it.
        let art_of = |s: &Scene| if s.is_channel() == channel { self.art[0] } else { self.art[1].or(self.art[0]) }.unwrap_or(self.black);
        let (art, drop_art) = (art_of(main), art_of(other));
        let around = |ring, art| Around { disc: &disc, kick_light, ring, art };
        let ringed = match (ring, drop_ring) {
            (Some(ring), Some(other)) if mix > UNSEEN => {
                let picture = &ring.pictures[0];
                self.context.clear(picture);
                if mix < GONE {
                    self.paint(show, &now, ring, picture, 1. - mix, shot, &around(None, art))?;
                }
                self.paint(show, &now, other, picture, mix, shot, &around(None, art))?;
                Some(picture.texture)
            }
            (ring, _) => ring.map(|r| self.draw(show, &now, r, shot, &around(None, art))).transpose()?,
        };
        let a = if mix < GONE || main.feedback { Some(self.draw(show, &now, main, shot, &around(ringed, art))?) } else { None };
        // A feedback scene keeps its state in alpha, so there alpha is not how much of the disc shows. An opaque ring
        // hides the scene under the badge, and a look can light the badge from there.
        let light = |s: &Scene| ringed.is_some() && self.badge_light != 0 && (s.has("disc_light") || self.badge_light == 2 && s.has("disc_meter"));
        let about = |s: &Scene| [f64::from(!s.feedback), f64::from(light(s))];
        let mut sides = [about(main); 2];
        let mut b = None;
        if let Some(drop) = drop {
            sides[1] = about(drop);
            if a.is_none() {
                sides[0] = sides[1];
            }
            if mix > UNSEEN || drop.feedback {
                b = Some(self.draw(show, &now, drop, shot, &around(ringed, drop_art))?);
            }
        }
        let shown = [a.or(b), b.or(a)].map(|t| t.expect("the main scene shows unless the drop's does"));
        let (kick, impact) = (f64::from(now.kick) * f64::from(now.big), f64::from(now.impact));
        let lyrics = self.lyrics.as_mut().map(|l| l.at(&self.context, now.time, kick, impact)).transpose()?;
        self.finish(&now, shown, sides, mix, &post, shot, &disc, kick_light, ringed, lyrics.as_ref())
    }

    /// A frame of the dark before the song: nothing but the logo, which may go to the circle `main` begins with.
    pub fn before(&self, show: &Playback, main: &Scene, shot: &Shot) -> Result<Vec<u8>, String> {
        let disc = self.disc(show, 0, main, main, 0., shot.seed);
        self.finish(&show.at(0), [self.black; 2], [[0.; 2]; 2], 0., &main.post, shot, &disc, 0., None, None)
    }

    /// Where the cover's disc is in frame `i`, `mix` of the way from one scene to the other.
    fn disc(&self, show: &Playback, i: usize, main: &Scene, other: &Scene, mix: f64, seed: f64) -> Disc {
        let between = |a: &[f64], b: &[f64], k: usize| lerp(a[k], b[k], mix);
        let fx: [f64; 7] = std::array::from_fn(|k| between(&main.fx, &other.fx, k));
        let place = |s: &Scene| if s.has("climax") { show.climax().disc(i, show.frames.fps, s.disc) } else { s.disc };
        let (here, there) = (place(main), place(other));
        let [x, y, rest] = [0, 1, 2].map(|k| between(&here, &there, k));
        let mut disc = Disc { place: [x, y, show.radius(i, rest, fx[6])], rest, fx, circle: [0.; 3], own: 1. };
        if self.layout != (0., 1.) && self.channel.unwrap_or(main.is_channel()) {
            let ((lift, scale), [x, y, r]) = (self.layout, disc.place);
            (disc.place, disc.rest) = ([x * scale, y * scale + lift, r * scale], disc.rest * scale);
        }
        // Of two looks the one without a circle has the other's.
        let circle = |s: &Scene| match &s.eye {
            Some(eye) => {
                let [x, y, r] = eye.place(show.clock(i, s.pace).now, seed);
                Some(([x, y, if s.meta.get("disc").is_some() { r * disc.place[2] / disc.rest } else { r }], 0.))
            }
            None => s.has_disc().then_some((disc.place, 1.)),
        };
        let here = circle(main).or_else(|| circle(other)).unwrap_or((disc.place, 0.));
        let there = circle(other).unwrap_or(here);
        (disc.circle, disc.own) = ([0, 1, 2].map(|k| between(&here.0, &there.0, k)), lerp(here.1, there.1, mix));
        disc
    }

    /// Draw a full-screen pass or particles in pieces, each handed over at once (see `shaders::STRIPS`). The pieces keep
    /// the order of a single draw, so the picture is the same.
    fn in_pieces(&self, first: usize, count: usize, draw: impl Fn(std::ops::Range<usize>)) {
        let end = first + count;
        for start in (first..end).step_by(count.div_ceil(STRIPS)) {
            draw(start..end.min(start + count.div_ceil(STRIPS)));
            self.context.flush();
        }
    }

    /// Draw one scene into its own picture.
    fn draw(&self, show: &Playback, now: &Moment, scene: &mut Scene, shot: &Shot, around: &Around) -> Result<Texture, String> {
        let current = scene.next;
        scene.next = (current + 1) % scene.pictures.len();
        let picture = &scene.pictures[current];
        self.context.clear(picture);
        self.paint(show, now, scene, picture, 1., shot, around)?;
        Ok(picture.texture)
    }

    /// Add `share` of one scene to a picture.
    #[allow(clippy::too_many_arguments)]
    fn paint(&self, show: &Playback, now: &Moment, scene: &Scene, picture: &Target, share: f64, shot: &Shot, around: &Around) -> Result<(), String> {
        let gpu = &self.context;
        let &Around { disc, kick_light, ring, art } = around;
        let before = if scene.feedback { scene.pictures[scene.next].texture } else { self.black };
        gpu.aim(picture);
        for (unit, texture) in [self.spectrum, self.wave, before, art].into_iter().enumerate() {
            gpu.bind(unit as u32, texture);
        }
        gpu.bind_cube(4, self.noise);
        gpu.bind(5, ring.unwrap_or(self.black));

        // What a scene asks for, worked out once: it may have two programs.
        let discharge = scene.reads("u_discharge").then(|| show.discharge(now.index)).transpose()?;
        let growth = (scene.reads("u_memory") || scene.reads("u_grown")).then(|| show.growth());
        if let Some(growth) = growth {
            gpu.bind(6, self.memory); // first: writing binds it to the unit in use
            gpu.write(self.memory, growth::COLS as u32, growth::ROWS as u32, Format::Grey, &growth.rings);
        }
        let record = (scene.reads("u_land") || scene.reads("u_spin")).then(|| show.record());
        if let Some(record) = record {
            gpu.bind(7, self.land); // first, as above
            if self.landed.replace(record.id) != record.id {
                gpu.write(self.land, record::COLS as u32, record::ROWS as u32, Format::Rgba, &record.land);
                gpu.mipmap(self.land);
            }
        }
        for (k, map) in scene.maps.iter().enumerate() {
            gpu.bind(MAPS_AT + k as u32, map.drawn.map_or(self.black, |(texture, _)| texture));
        }
        let tape = scene.reads("u_tape").then(|| show.tape());
        if let Some(tape) = tape {
            gpu.bind(TAPE_AT, self.tape); // first, as above
            if self.taped.replace(tape.id) != tape.id {
                gpu.write(self.tape, tape::COLS as u32, tape::ROWS as u32, Format::Rgba, &tape.told);
            }
        }
        let mut filmed = None;
        if scene.reads("u_footage") {
            gpu.bind(8, self.film); // first, as above
            let mut footage = self.footage.borrow_mut();
            let shown = footage.at(now.time)?;
            if let Shown::New(frame) = shown {
                gpu.write(self.film, self.size.0, self.size.1, Format::Rgba, frame);
            }
            filmed = Some(shown != Shown::Nothing);
        }
        let mut sky = None;
        if scene.reads("u_sky") {
            gpu.bind(SKY_AT, self.opened); // first, as above
            let mut open = self.open.borrow_mut();
            let shown = open.at(now.time)?;
            if let Shown::New(frame) = shown {
                gpu.write(self.opened, self.size.0, self.size.1, Format::Rgba, frame);
            }
            sky = Sky::at(&self.skies, now.time).filter(|_| shown != Shown::Nothing);
        }
        let climax = scene.reads("u_rise").then(|| show.climax());
        let strokes = scene.reads("u_strokes").then(|| show.wingbeat().at(now.time));
        let page = ["u_quill", "u_weather", "u_banner"].iter().any(|name| scene.reads(name)).then(|| show.quill().at(now.index, show.frames.fps));
        let cue = ["u_act", "u_beat", "u_heard"].iter().any(|name| scene.reads(name)).then(|| show.muster().at(now.index, show.frames.fps));
        let clock = (scene.reads("u_clock") || scene.reads("u_clock_ago")).then(|| show.clock(now.index, scene.pace));

        let (fit, _, light) = self.framing;
        let [shade, rays, dust, shock, rim, reach, _] = disc.fx;
        let fps = show.frames.fps;
        for program in scene.programs() {
            let run = gpu.start(program);
            run.set("u_res", [f64::from(self.size.0), f64::from(self.size.1)])
                .set("u_dt", now.step)
                .set("u_dur", now.duration)
                .set("u_seed", shot.seed)
                .set("u_has_art", f64::from(u8::from(self.art[0].is_some())))
                .set("u_big", now.big)
                .set("u_kick_push", now.push)
                .set("u_badge_light", if ring.is_some() { i32::from(self.badge_light) } else { 0 })
                .set("u_cover_fit", fit)
                .set("u_cover_light", if scene.has("backdrop") { light } else { 1. })
                .set("u_disc", disc.place)
                .set("u_disc0", disc.rest)
                .set("u_marked", shot.logo.filter(|_| self.logo.is_some()).map_or(0., |l| l.home * l.shows))
                .set("u_fx", [shade, rays, dust, shock])
                .set("u_fx2", [rim, reach, 0.])
                .set("u_pal", &shot.palette[..])
                .set("u_hits", &now.rings[..])
                .set("u_soft", now.soft)
                .set("u_kick", f64::from(now.kick) * kick_light)
                .set("u_drop_age", f64::from(now.drop_age));
            for (name, value) in now.plain {
                run.set(name, value);
            }
            if let Some(discharge) = &discharge {
                run.set("u_discharge", &discharge[..]);
            }
            if let Some(growth) = growth {
                run.set("u_grown", growth.at(now.index, fps));
            }
            if let Some(record) = record {
                let at = record.at(now.index, fps);
                run.set("u_spin", at.spin).set("u_shot", at.shot).set("u_lean", at.lean);
            }
            if let Some(tape) = tape {
                run.set("u_tape_pace", tape.pace);
            }
            if let Some(filmed) = filmed {
                run.set("u_has_footage", f64::from(u8::from(filmed)));
            }
            if scene.reads("u_sky") {
                run.set("u_has_sky", f64::from(u8::from(sky.is_some())));
            }
            if let Some(sky) = &sky {
                run.set("u_view", sky.view).set("u_bolts", &sky.bolts[..]);
            }
            if let Some(climax) = climax {
                run.set("u_rise", climax.at(now.index, fps)).set("u_again", climax.again(now.index, fps)).set("u_next", climax.next_ball(now.index, fps));
                run.set("u_soar", climax.soar(now.index, fps)).set("u_woken", climax.woken(now.index, fps));
            }
            if let Some(strokes) = &strokes {
                run.set("u_strokes", &strokes[..]);
            }
            if let Some(page) = &page {
                run.set("u_quill", page.quill).set("u_weather", page.weather).set("u_banner", page.banner);
            }
            if let Some(cue) = &cue {
                run.set("u_act", cue.act).set("u_beat", cue.beat).set("u_heard", cue.heard);
            }
        }

        gpu.blend(Blend::Add);
        gpu.sized_points(scene.particles > 0);
        // Sub-frames apart in space and time, averaged by adding them up. A feedback scene is smooth in time already.
        // Footage is what it is.
        let mut samples = if scene.feedback || filmed == Some(true) { 1 } else { self.samples };
        // The ice that the eye sees in the middle of the frame. What moves within the frame are the eye and all of the ice together.
        let aspect = f64::from(self.size.0) / f64::from(self.size.1);
        let flown = scene.solids.as_ref().map(|solids| {
            let flight = show.flight();
            let view = flight.at(now.time, aspect);
            let moved = Flight::moved(&view, &flight.at(now.time + SHUTTER * now.step, aspect));
            samples = Flight::pictures(&view, moved, self.size.1, samples);
            let step = moved.map(|v| if samples > 1 { v / samples as f64 } else { 0. });
            let (copies, batches) = solid::seen(&view.eye, self.size, (solids.shapes, solids.levels), flight::NEAR, step, flight.ice(&view, now.time));
            gpu.place(&solids.models, &copies);
            (flight, view, batches)
        });
        for s in 0..samples {
            let off = ((s as f64 + 0.5) / samples as f64 - 0.5) * SHUTTER;
            let jitter = if samples > 1 { [halton(s + 1, 2) - 0.5, halton(s + 1, 3) - 0.5] } else { [0.; 2] };
            let weight = share / samples as f64;
            let begin = |program: &Program| {
                let run = gpu.start(program);
                run.set("u_time", now.time + off * now.step)
                    .set("u_flow", now.flow.0 + off * now.flow.1)
                    .set("u_jitter", jitter)
                    .set("u_weight", if scene.ribbons.is_some() || flown.is_some() { 1. } else { weight });
                if let Some((flight, middle, _)) = &flown {
                    fly(&run, &flight.at(now.time + off * now.step, aspect), middle);
                }
                if let Some(clock) = &clock {
                    let ago: [f32; CLOCKS] = clock.behind.map(|v| (v + off * clock.step) as f32);
                    run.set("u_clock", clock.now + off * clock.step).set("u_clock_ago", &ago[..]);
                }
            };
            if let Some(ribbons) = &scene.ribbons {
                gpu.clear(&ribbons.sheet);
                if let Some(hiding) = &ribbons.hiding {
                    begin(hiding);
                    gpu.hide(Hide::Mark);
                    gpu.triangles(0..RIBBON * ribbons.count);
                    gpu.hide(Hide::Behind);
                }
            }
            if let (Some(solids), Some((.., batches))) = (&scene.solids, &flown) {
                gpu.clear(&solids.sheet);
                begin(&solids.program);
                gpu.blend(Blend::Off);
                gpu.hide(Hide::Solid);
                gpu.solids(&solids.models, batches);
                gpu.flush();
                gpu.blend(Blend::Add);
                gpu.hide(Hide::Behind);
            }
            begin(&scene.program);
            self.in_pieces(0, FULL, |r| gpu.triangles(r));
            if let Some(ribbons) = &scene.ribbons {
                gpu.hide(Hide::Off);
                begin(&ribbons.program);
                gpu.blend(Blend::Glass);
                gpu.triangles(0..RIBBON * ribbons.count);
                gpu.blend(Blend::Add);
                gpu.start(&scene.program);
            }
            if scene.particles > 0 {
                self.in_pieces(FULL, scene.particles, |r| gpu.points(r));
            }
            if let Some(solids) = &scene.solids {
                if let Some(veil) = &solids.veil {
                    begin(veil);
                    gpu.hide(Hide::Before);
                    gpu.blend(Blend::Glass);
                    self.in_pieces(0, FULL, |r| gpu.triangles(r));
                    gpu.blend(Blend::Add);
                }
                gpu.hide(Hide::Off);
            }
            let sheet = scene.ribbons.as_ref().map(|r| &r.sheet).or(scene.solids.as_ref().map(|s| &s.sheet));
            if let Some(sheet) = sheet {
                gpu.aim(picture);
                gpu.bind(0, sheet.texture);
                gpu.start(&self.add).set("u_weight", weight);
                gpu.triangles(0..FULL);
                gpu.bind(0, self.spectrum);
            }
        }
        gpu.sized_points(false);
        gpu.blend(Blend::Off);
        Ok(())
    }

    /// Bloom, then the final picture. `sides` holds, for each of the two scenes, whether its alpha says how much of the
    /// disc shows, and whether it lights the badge.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        now: &Moment,
        shown: [Texture; 2],
        sides: [[f64; 2]; 2],
        mix: f64,
        post: &Post,
        shot: &Shot,
        disc: &Disc,
        kick_light: f64,
        ring: Option<Texture>,
        lyrics: Option<&Now>,
    ) -> Result<Vec<u8>, String> {
        let gpu = &self.context;
        let texel = |w: u32, h: u32| [1. / f64::from(w), 1. / f64::from(h)];
        let wipe = match shot.way {
            Way::Fade => 0.,
            Way::Open => 1.,
            Way::Close => -1.,
        };
        let (aspect, [x, y, _]) = (f64::from(self.size.0) / f64::from(self.size.1), disc.place);
        // Where the next look comes from or goes to, and the farthest corner from there.
        let hub = [x, y, (aspect + x.abs()).hypot(1. + y.abs())];
        let alpha = [sides[0][0], sides[1][0]];
        let ring = ring.unwrap_or(self.black);

        // Down the sizes, the ring joining in the first, from which the picture behind the logo at the end is made too ...
        let blur = shot.logo.filter(|_| self.logo.is_some()).map_or(0., |l| l.soft);
        let run = gpu.start(&self.down);
        let (mut from, mut size) = (shown, self.size);
        for (k, to) in self.bloom.iter().enumerate() {
            let first = k == 0;
            gpu.aim(to);
            gpu.bind(0, from[0]);
            gpu.bind(1, from[1]);
            gpu.bind(2, if first { ring } else { self.black });
            run.set("u_mix", if first { mix } else { 0. })
                .set("u_texel", texel(size.0, size.1))
                .set("u_inv_dst", texel(to.width, to.height))
                .set("u_threshold", if first { post.threshold } else { -1. })
                .set("u_wipe", if first { wipe } else { 0. })
                .set("u_hub", hub)
                .set("u_aspect", aspect)
                .set("u_vis_use", if first { alpha } else { [0.; 2] })
                .set("u_far", 0.);
            gpu.triangles(0..FULL);
            if first && blur > 0. {
                gpu.aim(&self.soft);
                run.set("u_far", OUT_OF_FOCUS * blur);
                gpu.triangles(0..FULL);
            }
            (from, size) = ([to.texture; 2], (to.width, to.height));
        }
        // ... and back up, each blended into the one above.
        gpu.blend(Blend::Over);
        let run = gpu.start(&self.up);
        for pair in self.bloom.windows(2).rev() {
            let (to, from) = (&pair[0], &pair[1]);
            gpu.aim(to);
            gpu.bind(0, from.texture);
            run.set("u_texel", texel(from.width, from.height)).set("u_inv_dst", texel(to.width, to.height)).set("u_r", 0.65);
            gpu.triangles(0..FULL);
        }
        gpu.blend(Blend::Off);

        gpu.aim(&self.out);
        let black = self.black;
        for (unit, texture) in
            [shown[0], shown[1], self.bloom[0].texture, self.overlay.unwrap_or(black), self.cover.unwrap_or(black), ring].into_iter().enumerate()
        {
            gpu.bind(unit as u32, texture);
        }
        let [kick, zoom, impact, build, big] = [now.kick, now.zoom, now.impact, now.build, now.big].map(f64::from);
        let (song, build) = (f64::from(now.song), build * post.build);
        let React { camera, flash, .. } = self.react;
        let kick = kick_light * kick;
        let hit = flash * impact;
        let punch = camera * (post.punch * house::PUNCH * zoom * big + post.punch_impact * house::PUNCH_IMPACT * impact * song);
        let run = gpu.start(&self.composite);
        run.set("u_res", [f64::from(self.size.0), f64::from(self.size.1)])
            .set("u_mix", mix)
            .set("u_wipe", wipe)
            .set("u_hub", hub)
            .set("u_aspect", aspect)
            .set("u_frame", now.index as f64)
            .set("u_fade", shot.fade)
            .set("u_overlay_a", [shot.overlay[0] * shot.fade, shot.overlay[1]])
            .set("u_disc_light", [sides[0][1], sides[1][1]])
            .set("u_meter_left", self.meter_colors.0)
            .set("u_meter_right", self.meter_colors.1)
            .set("u_disc", disc.place)
            .set("u_cover_k", self.cover_k)
            .set("u_vis_use", alpha)
            .set("u_cover_haze", house::COVER_HAZE)
            .set("u_bloom_k", post.bloom * (1. + house::BLOOM_KICK * kick * (0.2 + 0.8 * big) + house::BLOOM_IMPACT * hit))
            .set("u_exposure", post.exposure * (1. - house::BUILD_DIM * build))
            .set("u_vignette", post.vignette + house::BUILD_VIGNETTE * build)
            .set("u_vignette_k", self.framing.1)
            .set("u_ca", post.ca * (house::CA + house::CA_KICK * kick * big + house::CA_IMPACT * hit))
            .set("u_grain", post.grain * house::GRAIN)
            .set("u_sat", post.sat * (1. - house::BUILD_DESAT * build))
            .set("u_contrast", post.contrast)
            // About five frames: a flash, not a fog.
            .set("u_flash", house::FLASH * post.flash * flash * impact.powi(6))
            .set("u_punch", punch)
            .set("u_logo_on", 0.)
            .set("u_logo_circle", [0.; 2])
            .set("u_credit", [0.; 2])
            .set("u_lyr_on", 0.);
        for unit in 9..12 {
            gpu.bind(unit, black);
        }
        gpu.bind(12, self.soft.texture);
        if let (Some(mark), Some(now)) = (&self.logo, shot.logo) {
            // The circle in pixels, which goes with the picture as a kick zooms into it.
            let half = 0.5 * f64::from(self.size.1);
            let [x, y, r] = disc.circle.map(|v| v * half / (1. - punch));
            self.send_logo(mark, &now, [half * aspect + x, half - y, r], disc.own, shot, &run);
        }
        if let (Some(track), Some(now)) = (&self.lyrics, lyrics) {
            track.send(now, gpu, &run, 6, black);
        }
        gpu.triangles(0..FULL);
        gpu.read(&self.out)
    }

    /// What the final pass needs of the logo in this frame, with the `circle` it may be in, which is the cover's `own` disc
    /// or an eye.
    fn send_logo(&self, mark: &Mark, now: &logo::Now, circle: [f64; 3], own: f64, shot: &Shot, run: &Running) {
        for (unit, texture) in [Some(mark.plate), Some(mark.slopes), mark.arm].into_iter().enumerate() {
            self.context.bind(9 + unit as u32, texture.unwrap_or(self.black));
        }
        let [a, b, c] = logo::hues(&shot.palette);
        let ([x, y], scale) = now.place([mark.size[2], mark.size[3]], [f64::from(self.size.0), f64::from(self.size.1)], circle);
        run.set("u_logo_on", 1.)
            .set("u_logo_box", [x, y, scale, now.shows])
            .set("u_logo_circle", [now.home * own, now.home * now.shows * own])
            .set("u_logo_size", mark.size)
            .set("u_logo_light", [now.light[0], now.light[1], now.holds, now.glow])
            .set("u_logo_fill", [now.fill[0], now.fill[1], BENDS * scale * mark.size[3]])
            .set("u_logo_pivot", mark.pivot)
            .set("u_logo_swing", [now.angle.sin(), now.angle.cos(), if mark.arm.is_some() { mark.finer } else { 0. }, 0.])
            .set("u_logo_arm_size", mark.arm_size)
            .set("u_logo_turns", now.turns)
            .set("u_logo_a", a)
            .set("u_logo_b", b)
            .set("u_logo_c", c)
            .set("u_logo_dyed", f64::from(u8::from(mark.dyed)))
            .set("u_comet", [now.comet[0], now.comet[1], now.credit])
            .set("u_comet_way", &mark.way[..])
            .set("u_credit", [now.dims, now.soft]);
    }
}
