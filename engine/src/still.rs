//! Pictures of a song's looks: one request (`still`), or one after another (`stills`), as the app's gallery asks for them.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use serde_json::{Value, json};

use crate::api::{self, say};
use crate::config;
use crate::cover;
use crate::drums;
use crate::looks::{self, Look};
use crate::onsets::percentile;
use crate::pillow;
use crate::projection::frame_at;
use crate::scenes;
use crate::stage::{Act, Song, Stage};
use crate::story::{self, Part, Role, Roles};

const FPS: usize = 60;

/// Answer one request: a line per picture as it is written. A picture that fails says why, and the others go on.
pub fn still(root: &Path, req: &Value) -> Result<i32, String> {
    Lane::default().answer(root, req)?;
    Ok(0)
}

/// Answer requests, one JSON object a line, until standard input ends. What one request sets up stays for the next.
/// While none waits, the scenes are compiled, one at a time.
pub fn stills(root: &Path) -> i32 {
    let mut lane = Lane::default();
    let mut lines = Lines::of_stdin();
    let mut ready = false;
    loop {
        let line = match lines.next(ready) {
            Next::Nothing => {
                ready = !lane.warm_up(root);
                continue;
            }
            Next::End => return 0,
            Next::Line(line) => line,
        };
        let answered = api::request(&String::from_utf8_lossy(&line)).and_then(|req| lane.answer(root, &req));
        if let Err(message) = answered {
            say(&json!({ "event": "error", "message": message }));
        }
        say(&json!({ "event": "batch" }));
    }
}

/// What a request sets up. Each part is made again only when what it came from has changed.
#[derive(Default)]
pub(crate) struct Lane {
    song: Option<(SongKey, Song)>,
    stage: Option<(StageKey, Stage)>,
    /// The scenes to compile before the first request. `None` before that has begun.
    cold: Option<VecDeque<String>>,
}

/// The file, its size and date, and whether silence at the end is cut off.
type SongKey = (PathBuf, (u64, i64, i128), bool, bool);
/// The picture's size, the samples and every shader file with its size and date.
type StageKey = ((u32, u32), usize, Vec<(PathBuf, u64, Option<SystemTime>)>);

impl Lane {
    fn answer(&mut self, root: &Path, req: &Value) -> Result<(), String> {
        let cfg = config::load(None, root, true)?;
        let items = match req.get("items").and_then(Value::as_array) {
            Some(items) if !items.is_empty() => items.clone(),
            _ => vec![json!({
                "look": req.get("look").unwrap_or(&json!("default")),
                "at": req.get("at").unwrap_or(&json!("drop")),
                "out": req.get("out").ok_or("missing: 'out'")?,
            })],
        };
        let samples = req.get("samples").and_then(Value::as_u64).unwrap_or(2) as usize;
        let (song, stage) = self.set_up(root, &cfg, req, size(req)?, samples)?;
        let man = scenes::manifest(root);
        let asked = Asked::new(root, &cfg, req, &man, song);
        for item in &items {
            let mut look = item.get("look").and_then(Value::as_str).unwrap_or("default").to_string();
            let at = match item.get("at") {
                None => "drop".to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
            };
            let made = asked.picture(item, &mut look, &at, song, stage);
            say(&match made {
                Ok(path) => json!({ "path": path, "look": look, "at": at }),
                Err(message) => json!({ "path": null, "look": look, "at": at, "message": message }),
            });
        }
        Ok(())
    }

    /// The song a request names, heard, and a stage for its pictures.
    pub(crate) fn set_up(&mut self, root: &Path, cfg: &Value, req: &Value, size: (u32, u32), samples: usize) -> Result<(&Song, &mut Stage), String> {
        let asked = req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?;
        self.hear(root, &find(root, cfg, asked)?, cfg)?;
        self.open(root, size, samples)?;
        let (Some((_, song)), Some((_, stage))) = (&self.song, &mut self.stage) else { unreachable!("both were just set up") };
        Ok((song, stage))
    }

    /// Keep the song when it is the same file, with the drops the settings give it now.
    fn hear(&mut self, root: &Path, path: &Path, cfg: &Value) -> Result<(), String> {
        let stat = config::stat_key(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let real_drums = cfg["timing"]["real_drums"] == true && drums::ready();
        let key = (config::real_path(path), stat, cfg["timing"]["trim_silence"].as_bool().unwrap_or(true), real_drums);
        if let Some((held, song)) = &mut self.song
            && *held == key
        {
            song.events = song.track.analysis.events(path, cfg)?;
            return Ok(());
        }
        self.song = None;
        self.song = Some((key, Song::open(root, path, cfg)?));
        Ok(())
    }

    fn open(&mut self, root: &Path, size: (u32, u32), samples: usize) -> Result<(), String> {
        let mut files = vec![];
        list(&root.join("shaders"), &mut files);
        files.sort();
        let key = (size, samples, files);
        if self.stage.as_ref().is_some_and(|(held, _)| *held == key) {
            return Ok(());
        }
        if self.stage.take().is_some()
            && let Some(cold) = &mut self.cold
        {
            cold.clear();
        }
        self.stage = Some((key, Stage::new(root, size.0, size.1, samples)?));
        Ok(())
    }

    /// One step of getting ready for the app's pictures, and whether there are more.
    fn warm_up(&mut self, root: &Path) -> bool {
        let Some(cold) = &mut self.cold else {
            if self.stage.is_none() && self.open(root, (640, 360), 2).is_err() {
                return false;
            }
            let order = ["optin", "circle", "main", "pick", "legacy"];
            let rank = |meta: &Value| {
                let roles = meta["roles"].as_array()?;
                roles.iter().filter_map(|r| order.iter().position(|o| r == o)).min()
            };
            let mut scenes: Vec<_> = scenes::manifest(root).into_iter().filter_map(|(id, meta)| Some((rank(&meta)?, id))).collect();
            scenes.sort();
            self.cold = Some(scenes.into_iter().map(|(_, id)| id).collect());
            return true;
        };
        // One that does not compile is left for its picture to report.
        if let (Some(id), Some((_, stage))) = (cold.pop_front(), &mut self.stage) {
            let _ = stage.scene(&id);
        }
        !cold.is_empty()
    }
}

/// The size of the pictures a request asks for.
pub(crate) fn size(req: &Value) -> Result<(u32, u32), String> {
    let whole = |key: &str, default: u32| match req.get(key) {
        None => Ok(default),
        Some(v) => v.as_f64().filter(|x| (1. ..=16384.).contains(x)).map(|x| x as u32).ok_or(format!("\"{key}\" must be a number of pixels")),
    };
    Ok((whole("width", 960)?, whole("height", 540)?))
}

fn list(folder: &Path, files: &mut Vec<(PathBuf, u64, Option<SystemTime>)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.metadata() {
            Ok(m) if m.is_dir() => list(&entry.path(), files),
            Ok(m) => files.push((entry.path(), m.len(), m.modified().ok())),
            Err(_) => {}
        }
    }
}

/// A song by its file's path or by its title.
fn find(root: &Path, cfg: &Value, asked: &str) -> Result<PathBuf, String> {
    if Path::new(asked).is_file() {
        return Ok(PathBuf::from(asked));
    }
    let title = asked.to_lowercase();
    let (_, _, songs, _) = config::world(root, cfg);
    songs.into_iter().find(|s| config::stem_str(s).to_lowercase() == title).ok_or_else(|| format!("No song called \"{asked}\"."))
}

/// What every picture of a request shares.
pub(crate) struct Asked<'a> {
    root: &'a Path,
    cfg: &'a Value,
    req: &'a Value,
    man: &'a BTreeMap<String, Value>,
    mood: Option<[f64; 2]>,
}

impl<'a> Asked<'a> {
    pub(crate) fn new(root: &'a Path, cfg: &'a Value, req: &'a Value, man: &'a BTreeMap<String, Value>, song: &Song) -> Self {
        // How hard the song's hits land comes from its own mood. Without one they land as in any song.
        Self { root, cfg, req, man, mood: song.mood().ok() }
    }

    /// Draw one item and write it. `look` becomes the id of the look it names.
    fn picture(&self, item: &Value, look: &mut String, at: &str, song: &Song, stage: &mut Stage) -> Result<String, String> {
        let (dressed, own) = self.dress(item, look, song)?;
        let out = item.get("out").and_then(Value::as_str).ok_or("missing: 'out'")?;
        let act = stage.prepare(self.cfg, song, &dressed, own.as_ref(), FPS)?;
        let rgb = stage.still(&act, moment(&act, song, at)?)?;
        save(Path::new(out), &rgb, stage.size)?;
        Ok(out.to_string())
    }

    /// The look an item asks for, and the song's own colors. `look` becomes its id.
    pub(crate) fn dress(&self, item: &Value, look: &mut String, song: &Song) -> Result<(Look, Option<Value>), String> {
        let set = &self.cfg["look"];
        *look = looks::resolve(Some(look), self.cfg, self.man)?.unwrap_or_else(|| set["default"].as_str().unwrap_or("emblem").to_string());
        let own = cover::tuning(self.root, item.get("colors").or_else(|| self.cfg.get("colors")?.get(&song.title)))?;

        let meta = self.man.get(look).ok_or_else(|| format!("no visual called \"{look}\""))?;
        let palette = match self.req.get("palette").and_then(Value::as_str) {
            Some(asked) => asked,
            None if meta["disc_art"] == "emblem" => set["emblem_colors"].as_str().unwrap_or("cover"),
            None => "cover",
        };
        let (_, rings, _) = scenes::disc_spec(self.root, meta)?;
        let ring_of = |look: &str, rings: &[String], asked: Option<&str>| match asked {
            None if set["circle"] == false => "none".to_string(),
            None | Some("auto") => match set["rings"][look].as_str() {
                Some(chosen) if rings.iter().any(|r| r == chosen) => chosen.to_string(),
                _ => rings[0].clone(),
            },
            Some(asked) => asked.to_string(),
        };
        let given = |key: &str| item.get(key).and_then(Value::as_str);
        let ring = ring_of(look, &rings, given("ring").or_else(|| self.req.get("ring")?.as_str()));
        let drop = looks::resolve_drop(given("drop_look"), look, self.cfg, self.man)?;
        let drop_circle = match &drop {
            Some(id) => Some(format!("circle_{}", ring_of(id, &scenes::disc_spec(self.root, &self.man[id])?.1, given("drop_ring")))),
            None => None,
        };
        let mut parts = Roles::new();
        for (part, id) in looks::resolve_parts(item.get("parts"), self.cfg, self.man)? {
            let circle = format!("circle_{}", ring_of(&id, &scenes::disc_spec(self.root, &self.man[&id])?.1, None));
            parts.insert(part, Role { look: id, circle });
        }
        let seed = self.req.get("seed").and_then(Value::as_f64).unwrap_or(0.37);
        let circle = Some(format!("circle_{ring}"));
        let dressed = Look { main: look.clone(), drop, palette: palette.to_string(), seed, circle, mood: self.mood, drop_circle, parts, ..Look::default() };
        Ok((dressed, own))
    }
}

/// The frame shown at a time in seconds, at one of three moments ("calm", "groove", or "drop", a kick in the first one; a look
/// that saves something for the climax is shown there), or in one of the song's parts (`story::Part`). A part the song does not
/// have is shown at the moment most like it.
pub fn moment(act: &Act, song: &Song, at: &str) -> Result<usize, String> {
    let f = &act.show.frames;
    let s = &f.scalars;
    // Land on a hit, so that what moves with the music shows.
    let hit_near = |j: usize, reach: usize| {
        let end = (j + reach).min(f.n);
        let start = j.saturating_sub(reach).min(end - 1);
        (start..end).fold(start, |best, k| if s.kick[k] > s.kick[best] { k } else { best })
    };
    let pick = |share: f64| {
        let quiet = |&i: &usize| i > 3 * f.fps && s.drop[i] < 0.01 && s.level[i] > 0.15;
        let mut pool: Vec<usize> = (0..f.n).filter(quiet).collect();
        if pool.is_empty() {
            pool = (0..f.n).collect();
        }
        let target = percentile(&pool.iter().map(|&i| s.energy[i]).collect::<Vec<_>>(), share) as f32;
        let off = |i: usize| (s.energy[i] - target).abs();
        hit_near(pool[1..].iter().fold(pool[0], |best, &i| if off(i) < off(best) { i } else { best }), f.fps / 2)
    };
    if at != "drop"
        && let Some(part) = Part::named(at)
    {
        let Some(span) = story::spans(f).into_iter().find(|s| s.part == part) else {
            return moment(
                act,
                song,
                if part == Part::Last {
                    "drop"
                } else if part == Part::Build {
                    "groove"
                } else {
                    "calm"
                },
            );
        };
        // Where the part shows what it is: a drop open, a build near its top, the others past their first moments.
        let long = span.end - span.start;
        let into = match part {
            Part::Last => (5 * f.fps).min(long / 2),
            Part::Build => long * 3 / 4,
            Part::Open => long * 2 / 3,
            _ => long / 2,
        };
        return Ok(hit_near(span.start + into, f.fps / 2));
    }
    Ok(match at {
        "calm" => pick(0.2),
        "groove" => pick(0.8),
        "drop" => {
            let loudest = || (0..f.n).fold(0, |best, i| if s.energy[i] > s.energy[best] { i } else { best });
            let first = if act.climax { Some(act.show.climax().at) } else { song.drops().first().map(|d| d[0]) };
            hit_near(first.map_or_else(loudest, |at| ((at + 5.) * f.fps as f64) as usize), f.fps)
        }
        _ => {
            let ms = api::ms_of_str(at).ok_or_else(|| format!("\"{at}\" is not a moment: calm, groove, drop, a part of the song or a time in seconds"))?;
            frame_at(ms.max(0) as usize, 1000, f.fps).min(f.n - 1)
        }
    })
}

/// A JPEG for .jpg and .jpeg, else a PNG. Whole or not at all: the app takes a file that is there for a picture.
pub fn save(out: &Path, rgb: &[u8], (w, h): (u32, u32)) -> Result<(), String> {
    let kind = out.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let bytes = if kind == "jpg" || kind == "jpeg" {
        pillow::jpeg(rgb, w, h, 90)?
    } else {
        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(rgb, w, h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        png
    };
    config::write_atomic(out, &bytes).map_err(|e| format!("{}: {e}", out.display()))
}

pub(crate) enum Next {
    Line(Vec<u8>),
    /// No whole line has come yet.
    Nothing,
    End,
}

/// Lines of standard input, read on this thread and only when bytes are there. A thread waiting in a read of the pipe
/// would hold up Windows' loading of libraries, the graphics driver's among them.
pub(crate) struct Lines {
    pipe: std::mem::ManuallyDrop<File>,
    held: Vec<u8>,
    ended: bool,
}

impl Lines {
    #[cfg(windows)]
    pub(crate) fn of_stdin() -> Self {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        // SAFETY: standard input stays open for the whole process, and ManuallyDrop never closes it here.
        let pipe = unsafe { File::from_raw_handle(std::io::stdin().as_raw_handle()) };
        Self { pipe: std::mem::ManuallyDrop::new(pipe), held: vec![], ended: false }
    }

    /// Bytes, or the pipe's end, can be read without waiting.
    #[cfg(windows)]
    fn waiting(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use std::ptr::null_mut;
        let mut bytes = 0;
        // SAFETY: the handle is open, and only the count of waiting bytes is asked for.
        let ok = unsafe { windows_sys::Win32::System::Pipes::PeekNamedPipe(self.pipe.as_raw_handle(), null_mut(), 0, null_mut(), &mut bytes, null_mut()) };
        // An error means the pipe has ended or is no pipe. The read finds out which.
        ok == 0 || bytes > 0
    }

    #[cfg(not(windows))]
    pub(crate) fn of_stdin() -> Self {
        use std::os::fd::{AsRawFd, FromRawFd};
        // SAFETY: standard input stays open for the whole process, and ManuallyDrop never closes it here.
        let pipe = unsafe { File::from_raw_fd(std::io::stdin().as_raw_fd()) };
        Self { pipe: std::mem::ManuallyDrop::new(pipe), held: vec![], ended: false }
    }

    #[cfg(not(windows))]
    fn waiting(&self) -> bool {
        true
    }

    /// The next line, or `Nothing` while none is there. With `wait`, until there is one.
    pub(crate) fn next(&mut self, wait: bool) -> Next {
        loop {
            if let Some(end) = self.held.iter().position(|&b| b == b'\n') {
                return Next::Line(self.held.drain(..=end).collect());
            }
            if self.ended {
                return if self.held.is_empty() { Next::End } else { Next::Line(std::mem::take(&mut self.held)) };
            }
            if !wait && !self.waiting() {
                return Next::Nothing;
            }
            let mut bytes = [0; 1 << 16];
            match self.pipe.read(&mut bytes) {
                Ok(n) if n > 0 => self.held.extend(&bytes[..n]),
                _ => self.ended = true,
            }
        }
    }
}
