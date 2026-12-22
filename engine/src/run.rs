//! A batch of videos: which songs, which look each one gets, and what the app hears meanwhile (`stviz/__main__.py`,
//! `render` in `stviz/api.py`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rand::rngs::ThreadRng;
use rayon::prelude::*;
use serde_json::{Value, json};

use crate::api::{self, MB_PER_S, say};
use crate::config;
use crate::cover;
use crate::encode;
use crate::looks::{self, Look, Want};
use crate::scenes;
use crate::stage::Song;
use crate::timing;
use crate::video::{Film, Made};

/// What happens to a song that has a video already.
#[derive(Clone, Copy, PartialEq)]
enum Redo {
    Skip,
    /// Again, with a new look.
    New,
    /// Again, with the look it has.
    Keep,
}

pub fn render(root: &Path, job: &Value) -> Result<i32, String> {
    let given = |key: &str| job.get(key).filter(|v| !v.is_null());
    let over = api::clean(given("settings").unwrap_or(&json!({})))?;
    let mut cfg = config::load(Some(&over), root, true)?;
    // The job's own rings replace the settings' as a whole. A ring chosen in the settings since is not the job's.
    if let Some(rings) = over.pointer("/look/rings") {
        cfg["look"]["rings"] = rings.clone();
    }
    let (songs_dir, out_dir, songs, done) = config::world(root, &cfg);
    let quality = given("quality").unwrap_or(&cfg["video"]["quality"]).as_str().ok_or("\"quality\" must be a name")?.to_string();
    let problems = api::preflight(root, &cfg, songs_dir.as_deref(), &quality, api::has_added(&songs, songs_dir.as_deref()));
    if !problems.is_empty() || songs.is_empty() {
        let none = || format!("No songs in {}", songs_dir.map_or("the list".into(), |d| d.display().to_string()));
        say(&json!({ "event": "error", "message": if problems.is_empty() { none() } else { problems.join("\n") } }));
        return Ok(1);
    }
    let picked = pick(job.get("songs"), songs, &done)?;
    let man = scenes::manifest(root);
    let text = |key: &str| given(key).and_then(Value::as_str);
    let look = looks::resolve(text("look"), &cfg, &man)?;
    let want = Want {
        drop: looks::resolve_drop(text("drop_look"), look.as_deref().unwrap_or_default(), &cfg, &man)?,
        appearance: cover::tuning(root, given("colors"))?,
        parts: looks::resolve_parts(given("parts"), &cfg, &man)?,
        look,
    };
    if want.look.is_none() && (want.drop.is_some() || want.appearance.is_some() || !want.parts.is_empty()) {
        return Err("\"drop_look\", \"parts\" and \"colors\" go with a \"look\" that is asked for".into());
    }
    let redo = match given("redo").map(|r| r.as_str().unwrap_or("?")) {
        None | Some("") if want.look.is_some() => Redo::New,
        None | Some("" | "skip") => Redo::Skip,
        Some("new") => Redo::New,
        Some("keep") if want.look.is_some() => {
            return Err("\"redo\": \"keep\" keeps each song's saved look; \"look\" asks for another. Use one of them.".into());
        }
        Some("keep") => Redo::Keep,
        Some(_) => return Err("\"redo\" must be skip, new or keep".into()),
    };
    cfg["video"]["quality"] = json!(quality);
    Batch { root, cfg, quality, out_dir, done, man, want, redo }.run(picked)
}

/// The songs a job asks for: "all", "new" (those without a video) or a list of titles.
fn pick(asked: Option<&Value>, songs: Vec<PathBuf>, done: &HashMap<PathBuf, PathBuf>) -> Result<Vec<PathBuf>, String> {
    let wrong = || "\"songs\" must be \"all\", \"new\" or a list of titles".to_string();
    let titles = match asked {
        None => return Ok(songs.into_iter().filter(|s| !done.contains_key(s)).collect()),
        Some(v) if v == "new" => return Ok(songs.into_iter().filter(|s| !done.contains_key(s)).collect()),
        Some(v) if v == "all" => return Ok(songs),
        Some(v) => v.as_array().and_then(|a| a.iter().map(Value::as_str).collect::<Option<Vec<_>>>()).ok_or_else(wrong)?,
    };
    let find = |title: &str| songs.iter().find(|s| config::stem_str(s).to_lowercase() == title.to_lowercase());
    let missing: Vec<_> = titles.iter().filter(|t| find(t).is_none()).map(|t| format!("\"{t}\"")).collect();
    if !missing.is_empty() {
        return Err(format!("no song called {}", missing.join(", ")));
    }
    let mut seen = HashSet::new();
    Ok(titles.iter().filter_map(|t| find(t)).filter(|s| seen.insert(*s)).cloned().collect())
}

struct Batch<'a> {
    root: &'a Path,
    cfg: Value,
    quality: String,
    out_dir: PathBuf,
    /// The songs that have a video.
    done: HashMap<PathBuf, PathBuf>,
    man: BTreeMap<String, Value>,
    /// Without a look here each song gets one that fits it.
    want: Want,
    redo: Redo,
}

impl Batch<'_> {
    fn run(&self, picked: Vec<PathBuf>) -> Result<i32, String> {
        let started = Instant::now();
        let all = picked.len();
        let todo: Vec<_> = picked.into_iter().filter(|s| self.redo != Redo::Skip || !self.done.contains_key(s)).collect();
        let skipped = all - todo.len();
        if todo.is_empty() {
            say(&json!({ "event": "end", "rendered": 0, "skipped": skipped, "failed": 0, "checks": 0, "seconds": 0.0 }));
            return Ok(0);
        }
        fs::create_dir_all(&self.out_dir).map_err(|e| format!("{}: {e}", self.out_dir.display()))?;
        say(&json!({
            "event": "plan", "songs": todo.iter().map(|s| config::stem_str(s)).collect::<Vec<_>>(), "skipped": skipped, "quality": self.quality,
            "need_bytes": self.need(&todo) as u64, "free_bytes": api::free_bytes(&self.out_dir), "output_dir": self.out_dir.to_string_lossy(),
        }));

        let _awake = Awake::new();
        let (mut rng, mut state) = (rand::thread_rng(), looks::load_state(&self.root.join("state.json")));
        let (mut rendered, mut failed, mut checks) = (0, 0, 0);
        for (k, path) in todo.iter().enumerate() {
            let (index, title) = (k + 1, config::stem_str(path));
            say(&json!({ "event": "song", "index": index, "of": todo.len(), "title": title }));
            // Whatever goes wrong with one song, the others are made.
            let made = catch_unwind(AssertUnwindSafe(|| self.song(index, path, &mut state, &mut rng)));
            match made.unwrap_or_else(|_| Err("the engine stopped working on this song (its log says where)".into())) {
                Ok(made) => {
                    rendered += 1;
                    checks += usize::from(made.flash_over > 0.);
                }
                Err(message) => {
                    failed += 1;
                    say(&json!({ "event": "failed", "index": index, "title": title, "message": message }));
                    self.log(path, &message);
                }
            }
        }
        let seconds = tenths(started.elapsed().as_secs_f64());
        say(&json!({ "event": "end", "rendered": rendered, "skipped": skipped, "failed": failed, "checks": checks, "seconds": seconds }));
        Ok(i32::from(failed > 0))
    }

    /// About how many bytes these songs' videos take.
    fn need(&self, songs: &[PathBuf]) -> f64 {
        let quality = &self.cfg["quality"][&self.quality];
        let of = |key: &str| quality[key].as_f64().unwrap_or(1.);
        // The bitrate grows slower than the pixels, and a graphics card's videos are larger at the same quality.
        let mut scale = (of("width") * of("height") * of("fps") / (2560. * 1440. * 60.)).powf(0.6);
        if self.cfg["video"]["encoder"] == "gpu" {
            scale *= of("gpu_size");
        }
        songs.par_iter().map(|s| encode::duration(s)).collect::<Vec<_>>().iter().sum::<f64>() * MB_PER_S * 1024. * 1024. * scale
    }

    fn song(&self, index: usize, path: &Path, state: &mut Value, rng: &mut ThreadRng) -> Result<Made, String> {
        let (root, title) = (self.root, config::stem_str(path));
        let own_name = self.out_dir.join(format!("{title}.mp4"));
        // A render that was killed leaves an unfinished file behind.
        clear(&own_name.with_extension("part.mp4"))?;
        let song = Song::open(root, path, &self.cfg)?;
        let look = self.look(&song, &own_name, state, rng)?;
        looks::save_state(&root.join("state.json"), state)?;
        // A song made again gets a new file beside the video that is there.
        let out = looks::video_name(&own_name, &look, &self.man)?;
        if out != own_name {
            clear(&out.with_extension("part.mp4"))?;
        }
        let fps = self.cfg["quality"][&self.quality]["fps"].as_u64().ok_or("the settings give no fps")? as usize;
        let mut told = json!({ "main": look.main, "drop": look.drop, "circle": look.circle, "palette": look.palette, "seed": look.seed, "mood": look.mood });
        told.as_object_mut().expect("an object").extend(look.asked());
        let duration = song.track.analysis.project(&song.events, fps)?.n as f64 / fps as f64;
        say(&json!({
            "event": "look", "index": index, "title": title, "out": out.to_string_lossy(), "text": describe(&look),
            "drops": song.drops(), "rings": song.rings(), "seconds": duration,
            "look": told,
        }));
        let mut listening = |x: f64| say(&json!({ "event": "lyrics", "index": index, "title": title, "frac": timing::rounded(x, 3) }));
        if let Some(note) = timing::prepare(root, path, &self.cfg, duration, &mut listening) {
            eprintln!("{title}: {note}");
        }

        let film = Film { root, cfg: &self.cfg, quality: &self.quality, song: &song, look: &look, out: &out };
        let made = film.make(&mut progress(index))?;
        if let Err(e) = looks::remember(root, &look, &title) {
            eprintln!("warning: the look of {title} was not kept in looks.json: {e}");
        }
        let bytes = fs::metadata(&out).map_err(|e| e.to_string())?.len();
        say(&json!({
            "event": "done", "index": index, "title": title, "path": out.to_string_lossy(), "seconds": tenths(made.seconds),
            "mb": tenths(bytes as f64 / 1024. / 1024.), "flash": (made.flash * 100.).round_ties_even() / 100.,
            "flash_over_s": tenths(made.flash_over), "encoder": made.encoder, "encoder_note": made.note,
        }));
        Ok(made)
    }

    /// The song's saved look when it is to keep it, or when only its video is gone. Else a new one.
    fn look(&self, song: &Song, own_name: &Path, state: &mut Value, rng: &mut ThreadRng) -> Result<Look, String> {
        let (root, title) = (self.root, song.title.as_str());
        let done = self.done.contains_key(&song.path);
        let known = done || looks::recall(root, title).is_some();
        let keeps = self.want.look.is_none() && known && (self.redo == Redo::Keep || self.redo == Redo::Skip && !done);
        let has_drops = !song.events.is_empty();
        if let Some(saved) = keeps.then(|| looks::saved_look(root, own_name)).flatten() {
            let mood = saved.mood.map_or_else(|| song.mood(), Ok)?;
            let of = looks::Song { title, has_drops, mood: Some(mood) };
            return looks::keep(root, &saved, of, &self.cfg, &self.man, state, rng);
        }
        let of = looks::Song { title, has_drops, mood: Some(song.mood()?) };
        looks::choose(root, of, &self.cfg, &self.man, state, rng, &self.want)
    }

    fn log(&self, song: &Path, message: &str) {
        let file = self.out_dir.join("_errors.log");
        let name = song.file_name().unwrap_or_default().to_string_lossy();
        let written = fs::OpenOptions::new().append(true).create(true).open(&file).and_then(|mut f| write!(f, "{}  {name}\n{message}\n\n", now()));
        if let Err(e) = written {
            eprintln!("{}: {e}", file.display());
        }
    }
}

/// Removes a file that may not be there.
pub(crate) fn clear(file: &Path) -> Result<(), String> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", file.display())),
        _ => Ok(()),
    }
}

fn tenths(x: f64) -> f64 {
    (x * 10.).round_ties_even() / 10.
}

/// A look in words, for the app's log.
fn describe(look: &Look) -> String {
    let drop = look.drop.as_ref().map(|d| format!(" -> {d} on drops")).unwrap_or_default();
    let parts: Vec<_> = look.parts.iter().map(|(part, role)| format!("{} {}", part.word(), role.look)).collect();
    let drop = if parts.is_empty() { drop } else { format!("{drop} ({})", parts.join(", ")) };
    let ring = look.circle.as_ref().map(|c| format!(" + ring {}", c.strip_prefix("circle_").unwrap_or(c))).unwrap_or_default();
    let colors = match look.palette.as_str() {
        "cover" => "colors from the cover".to_string(),
        "emblem" => "the channel's own colors".to_string(),
        name => format!("palette {name}"),
    };
    let mood = look.mood.map(|[energy, light]| format!(" | song energy {energy:.2}, brightness {light:.2}")).unwrap_or_default();
    format!("{}{drop}{ring} | {colors} | seed {:.4}{mood}", look.main, look.seed)
}

/// Tell the app how far a video is, at most four times a second. The clock starts after the first frame.
fn progress(index: usize) -> impl FnMut(usize, usize) {
    let mut started = Instant::now();
    let mut last = started;
    move |frame, frames| {
        let now = Instant::now();
        if frame == 1 {
            (started, last) = (now, now);
        } else if frame == frames || now - last >= Duration::from_millis(250) {
            last = now;
            let fps = (frame - 1) as f64 / (now - started).as_secs_f64().max(1e-6);
            let left = (frames - frame) as f64 / fps.max(1e-6);
            say(&json!({ "event": "progress", "index": index, "frame": frame, "frames": frames, "fps": tenths(fps), "eta_s": tenths(left) }));
        }
    }
}

/// The time here, for the error log.
#[cfg(windows)]
fn now() -> String {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: the call only fills `t`.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(not(windows))]
fn now() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{} s", since.as_secs())
}

/// Windows does not go to sleep while this lives.
struct Awake;

impl Awake {
    fn new() -> Self {
        Self::tell(true);
        Self
    }

    #[cfg(windows)]
    fn tell(on: bool) {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        // SAFETY: a plain call without pointers.
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }

    #[cfg(not(windows))]
    fn tell(_on: bool) {}
}

impl Drop for Awake {
    fn drop(&mut self) {
        Self::tell(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_in_words() {
        let mut look =
            Look { main: "ocean".into(), palette: "cover".into(), seed: 0.37, circle: Some("circle_bars".into()), mood: Some([0.5, 0.25]), ..Look::default() };
        assert_eq!(describe(&look), "ocean + ring bars | colors from the cover | seed 0.3700 | song energy 0.50, brightness 0.25");
        look = Look { drop: Some("clouds".into()), palette: "ember".into(), circle: None, mood: None, ..look };
        assert_eq!(describe(&look), "ocean -> clouds on drops | palette ember | seed 0.3700");
        look.parts.insert(crate::story::Part::Open, crate::story::Role { look: "blob".into(), circle: "circle_none".into() });
        assert_eq!(describe(&look), "ocean -> clouds on drops (open blob) | palette ember | seed 0.3700");
    }

    #[test]
    fn songs_are_picked_by_title_once_each() {
        let songs: Vec<PathBuf> = ["a/One.wav", "a/Two.wav"].map(PathBuf::from).to_vec();
        let done = HashMap::from([(songs[0].clone(), PathBuf::from("One.mp4"))]);
        let pick = |asked: Value| pick(Some(&asked), songs.clone(), &done);
        assert_eq!(pick(json!("all")).unwrap(), songs);
        assert_eq!(pick(json!("new")).unwrap(), songs[1..]);
        assert_eq!(pick(json!(["two", "ONE", "Two"])).unwrap(), [songs[1].clone(), songs[0].clone()]);
        assert_eq!(pick(json!(["Three", "Four", "one"])).unwrap_err(), "no song called \"Three\", \"Four\"");
        assert!(pick(json!([1])).is_err() && pick(json!("some")).is_err());
    }
}
