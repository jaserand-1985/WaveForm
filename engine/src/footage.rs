//! Videos made elsewhere (in Unreal Engine, with a camera) as the picture of a look: at every moment of the song the frame
//! that they have there. `[footage]` in the settings names each song's: one file that starts with the song
//! (`"<title>" = "<file>"`), or pieces and the second of the song where each begins (`"<title>" = [{ file = "<file>", at = 42.5 }]`).
//! A look shows them by reading `u_footage` (`shaders/scenes/footage.glsl`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, SystemTime};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

use crate::config;
use crate::encode;
use crate::hits::ease;
use crate::video::clock;

/// Frames read ahead while the last one is drawn.
const AHEAD: usize = 3;
/// A frame this far on is come to by reading: opening the file again takes longer.
const NEAR: usize = 90;
/// Footage may end this much sooner than its song, in seconds. Its last frame stays till then.
const SHORT: f64 = 1.;
/// Anywhere else a piece may end or begin only this much too soon or too late: a file can be a frame or two shorter than it was
/// meant to be, and a video of 30 frames a second has not every moment that one of 60 has.
const HELD: f64 = 0.1;
/// A file may have this many frames less than it says.
const FEWER: usize = 3;
/// A frame that comes this much later is shown already: some files round their times to thousandths of a second.
const SOON: f64 = 0.001;
/// Where a piece goes on after the next one has begun, it dissolves into it while both have pictures, at most for this long.
const BLEND: f64 = 1.;

/// One of the videos that are a song's footage.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub file: PathBuf,
    /// The second of the song where it begins.
    pub at: f64,
}

/// The pieces that the settings keep for a song, in the order in which they begin.
pub fn pieces(kept: &Value) -> Vec<Piece> {
    let file = |named: &Value| named.as_str().filter(|path| !path.is_empty()).map(PathBuf::from);
    let mut pieces: Vec<Piece> = match kept {
        Value::Array(list) => list.iter().filter_map(|one| Some(Piece { file: file(&one["file"])?, at: one["at"].as_f64().filter(|at| *at >= 0.)? })).collect(),
        one => file(one).map(|file| Piece { file, at: 0. }).into_iter().collect(),
    };
    pieces.sort_by(|a, b| a.at.total_cmp(&b.at));
    pieces
}

/// Pieces as the settings keep them. One that starts with the song is its file and no more.
pub fn kept(pieces: &[Piece]) -> Value {
    match pieces {
        [] => Value::Null,
        [one] if one.at == 0. => json!(one.file),
        all => all.iter().map(|piece| json!({ "file": piece.file, "at": piece.at })).collect(),
    }
}

/// A song's footage.
pub fn of(cfg: &Value, title: &str) -> Vec<Piece> {
    pieces(&cfg["footage"][title])
}

/// What a video file is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub size: (u32, u32),
    /// Its frames a second on average. When each of them comes is in `times`.
    pub fps: f64,
    pub seconds: f64,
    /// ffmpeg's word for how its colors are written, where the file does not say.
    matrix: Option<String>,
    /// When each frame comes, in seconds after the first one. They need not be evenly apart.
    times: Vec<f64>,
    /// How long after the file's own beginning the first one comes: its sound may begin before it.
    late: f64,
}

impl About {
    /// What a file is. To find out ffprobe reads all of it, seconds for a long one, so it is kept for as long as the file stays the same.
    pub fn of(root: &Path, file: &Path) -> Result<Self, String> {
        let place = || {
            let (bytes, _, stamp) = config::stat_key(file).ok()?;
            let key = Sha1::digest(format!("v1|{}|{bytes}|{stamp}", config::real_path(file).display()).as_bytes());
            Some(root.join(".cache").join("footage").join(format!("{key:x}.json")))
        };
        let kept = place();
        if let Some(about) = kept.as_ref().and_then(|at| std::fs::read(at).ok()).and_then(|text| serde_json::from_slice(&text).ok()) {
            return Ok(about);
        }
        let about = Self::read(file)?;
        // Not if the file was written to meanwhile.
        if let Some(at) = kept.filter(|at| place().as_ref() == Some(at)) {
            let _ = config::write_atomic(&at, json!(about).to_string().as_bytes());
        }
        Ok(about)
    }

    fn read(path: &Path) -> Result<Self, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !path.is_file() {
            return Err(format!("The footage \"{name}\" is not there any more. Choose it again."));
        }
        let mut cmd = encode::quiet_command("ffprobe");
        let wanted = "stream=width,height,avg_frame_rate,time_base,color_space,pix_fmt:format=start_time:packet=pts,duration,flags";
        cmd.args(["-v", "error", "-select_streams", "v:0", "-show_entries", wanted, "-of", "json"]).arg(path);
        let out = encode::run_with_timeout(cmd, Duration::from_secs(600)).map_err(|e| format!("The footage \"{name}\" could not be read ({e})."))?;
        let told: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        Self::parse(&told).ok_or_else(|| format!("\"{name}\" is no video that ffmpeg can read."))
    }

    fn parse(told: &Value) -> Option<Self> {
        let stream = &told["streams"][0];
        let side = |key: &str| stream[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
        let ratio = |key: &str| {
            let (over, under) = stream[key].as_str()?.split_once('/')?;
            let (over, under) = (over.parse::<f64>().ok()?, under.parse::<f64>().ok()?);
            (over > 0. && under > 0.).then_some((over, under))
        };
        let (fps, base) = (ratio("avg_frame_rate")?, ratio("time_base")?);
        let (fps, time) = (fps.0 / fps.1, |ticks: i64| ticks as f64 * base.0 / base.1);
        let size = (side("width")?, side("height")?);
        let written = |key: &str| stream[key].as_str().unwrap_or("");
        let rgb = ["rgb", "bgr", "gbr", "pal8", "gray"].iter().any(|kind| written("pix_fmt").contains(kind));
        // As players do: a file that does not say is taken for what files of its size are.
        let matrix = (!rgb && matches!(written("color_space"), "" | "unknown")).then(|| if size.1 >= 720 { "bt709" } else { "bt601" }.to_string());

        // One packet is one frame. Those marked D are only there for others to be made from.
        let shown: Vec<&Value> = told["packets"].as_array()?.iter().filter(|p| !p["flags"].as_str().unwrap_or("").contains('D')).collect();
        // When each comes and how long it stays. They are stored in the order in which they are read, which is another one.
        let mut come: Vec<(i64, i64)> = shown.iter().filter_map(|p| Some((p["pts"].as_i64()?, p["duration"].as_i64().unwrap_or(0)))).collect();
        come.sort_unstable();
        let (first, last) = (*come.first().unwrap_or(&(0, 0)), *come.last().unwrap_or(&(0, 0)));
        let (times, seconds, late): (Vec<f64>, f64, f64) = if come.len() == shown.len() {
            let stays = if last.1 > 0 { time(last.0 - first.0 + last.1) } else { time(last.0 - first.0) + 1. / fps };
            let begins = told["format"]["start_time"].as_str().and_then(|s| s.parse::<f64>().ok());
            (come.iter().map(|c| time(c.0 - first.0)).collect(), stays, begins.map_or(0., |begins| (time(first.0) - begins).max(0.)))
        } else {
            // Some files (.avi) do not say when: theirs are evenly apart.
            ((0..shown.len()).map(|n| n as f64 / fps).collect(), shown.len() as f64 / fps, 0.)
        };
        (!times.is_empty()).then_some(Self { size, fps, seconds, matrix, times, late })
    }

    pub fn told(&self) -> Value {
        json!({ "width": self.size.0, "height": self.size.1, "fps": (self.fps * 1000.).round() / 1000., "seconds": (self.seconds * 1000.).round() / 1000. })
    }
}

/// ffmpeg at work, and the frames that come from it. Dropping it stops it.
struct Reading {
    ffmpeg: Child,
    frames: Receiver<Vec<u8>>,
    /// The number of the frame that comes next.
    next: usize,
}

impl Drop for Reading {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
    }
}

/// A piece that is being shown, at the size it is shown at.
struct Roll {
    path: PathBuf,
    /// What it is, or why it cannot be read.
    about: Result<About, String>,
    /// The second of the song where it begins, on a frame of the video.
    begins: f64,
    size: (u32, u32),
    reading: Option<Reading>,
    /// The number of the frame that it shows, and the frame as RGBA from the top row down.
    shown: Option<usize>,
    frame: Vec<u8>,
}

impl Roll {
    fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// The second of the song where its pictures end.
    fn ends(&self) -> f64 {
        self.begins + self.about.as_ref().map_or(0., |about| about.seconds)
    }

    /// The number of its frame at `t` seconds of the song, and of its last one.
    fn number(&self, t: f64) -> Result<(usize, usize), String> {
        let times = &self.about.as_ref().map_err(String::clone)?.times;
        let t = (t - self.begins).max(0.) + SOON;
        Ok((times.partition_point(|comes| *comes <= t).saturating_sub(1), times.len().saturating_sub(1)))
    }

    /// Have ffmpeg at work where frame `wanted` comes soon.
    fn open(&mut self, wanted: usize) -> Result<&mut Reading, String> {
        if !self.reading.as_ref().is_some_and(|r| (r.next..=r.next + NEAR).contains(&wanted)) {
            self.reading = None;
            self.reading = Some(self.read(wanted)?);
        }
        Ok(self.reading.as_mut().expect("just opened"))
    }

    /// Show the frame at `t` seconds of the song, and say its number.
    fn turn_to(&mut self, t: f64) -> Result<usize, String> {
        let (wanted, last) = self.number(t)?;
        if self.shown == Some(wanted) {
            return Ok(wanted);
        }
        let reading = self.open(wanted)?;
        let mut frame = None;
        while reading.next <= wanted {
            let Ok(next) = reading.frames.recv() else { break };
            frame = Some(next);
            reading.next += 1;
        }
        if reading.next <= wanted && wanted + FEWER > last {
            // The file says it is a frame or two longer than it is. The last one that it has is the same whoever asks for it.
            let from = wanted.saturating_sub(FEWER);
            frame = self.read(from)?.frames.iter().take(wanted - from).last();
        }
        self.frame = frame.ok_or_else(|| format!("The footage \"{}\" could not be read at {} of the song. Is the file whole?", self.name(), clock(t)))?;
        self.shown = Some(wanted);
        Ok(wanted)
    }

    /// Stop reading, and let go of what was read.
    fn rest(&mut self) {
        (self.reading, self.shown, self.frame) = (None, None, vec![]);
    }

    /// Read from frame `first` on.
    fn read(&self, first: usize) -> Result<Reading, String> {
        let about = self.about.as_ref().map_err(String::clone)?;
        let (w, h) = self.size;
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-nostdin"]);
        if first > 0 {
            // Halfway from the frame before it, so that rounding never lands on the wrong side.
            cmd.args(["-ss", &format!("{:.6}", about.late + (about.times[first - 1] + about.times[first]) / 2.)]);
        }
        let matrix = about.matrix.as_ref().map(|m| format!(":in_color_matrix={m}")).unwrap_or_default();
        // It fills the frame. What is too much on one side is cut off.
        let fill = format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos+accurate_rnd+full_chroma_int+full_chroma_inp{matrix}:out_range=pc,crop={w}:{h},format=rgba"
        );
        cmd.arg("-i").arg(&self.path).args(["-map", "0:v:0", "-fps_mode", "passthrough", "-vf", &fill, "-f", "rawvideo", "-"]);
        let mut ffmpeg = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e}"))?;
        let mut pipe = ffmpeg.stdout.take().expect("piped");
        let (send, frames) = sync_channel(AHEAD);
        let bytes = 4 * w as usize * h as usize;
        std::thread::spawn(move || {
            loop {
                let mut frame = vec![0; bytes];
                if pipe.read_exact(&mut frame).is_err() || send.send(frame).is_err() {
                    return;
                }
            }
        });
        Ok(Reading { ffmpeg, frames, next: first })
    }
}

/// What there is of the footage at a moment of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
enum There {
    /// A picture of this piece.
    Film(usize),
    /// The last picture of this piece, which has only just ended.
    Held(usize),
    /// The first picture of this piece, which begins in a moment.
    Early(usize),
    /// Nothing. This piece began last, and it has ended or cannot be read.
    Not(Option<usize>),
}

/// The footage's picture at a moment.
#[derive(Debug, PartialEq)]
pub enum Shown<'a> {
    /// There is none.
    Nothing,
    /// The one that was given last.
    Same,
    /// This one: RGBA from the top row down.
    New(&'a [u8]),
}

/// Some seconds in which the look is on screen and the song has no footage.
#[derive(Debug, PartialEq)]
pub struct Gap {
    pub from: f64,
    pub to: f64,
    /// The piece that began last before it.
    after: Option<usize>,
}

/// Which file it was: its size, and when it was written.
type Stamp = Option<(u64, Option<SystemTime>)>;

fn stamps(pieces: &[Piece]) -> Vec<Stamp> {
    pieces.iter().map(|piece| std::fs::metadata(&piece.file).ok().map(|m| (m.len(), m.modified().ok()))).collect()
}

/// A song's footage that is being shown. What it shows depends on the moment alone. The piece that began last shows.
pub struct Footage {
    pieces: Vec<Piece>,
    stamps: Vec<Stamp>,
    rolls: Vec<Roll>,
    size: (u32, u32),
    /// The video's frames a second, and how long the song is.
    fps: usize,
    seconds: f64,
    /// The piece and the number of the frame that was given last. `None` when it was two of them, or none yet.
    given: Option<(usize, usize)>,
    /// The piece that `ready` opened.
    coming: Option<usize>,
    mixed: Vec<u8>,
}

impl Footage {
    /// The footage of a song of `seconds` in a video of `fps` frames a second. `pieces` are in the order in which they begin.
    /// `root` is WaveForm's folder, where it keeps what it found out about them.
    pub fn open(root: &Path, pieces: &[Piece], size: (u32, u32), fps: usize, seconds: f64) -> Self {
        let roll = |piece: &Piece| Roll {
            path: piece.file.clone(),
            about: About::of(root, &piece.file),
            begins: (piece.at * fps as f64).round() / fps as f64,
            size,
            reading: None,
            shown: None,
            frame: vec![],
        };
        let rolls = pieces.par_iter().map(roll).collect();
        Self { pieces: pieces.to_vec(), stamps: stamps(pieces), rolls, size, fps, seconds, given: None, coming: None, mixed: vec![] }
    }

    /// Whether this is what `open` would give.
    pub fn is(&self, pieces: &[Piece], size: (u32, u32), fps: usize, seconds: f64) -> bool {
        (self.size, self.fps, self.seconds) == (size, fps, seconds) && self.pieces == pieces && self.stamps == stamps(pieces)
    }

    fn there(&self, t: f64) -> There {
        let t = t + 1e-6;
        let begun = self.rolls.iter().rposition(|roll| roll.begins <= t);
        if let Some(k) = begun {
            let (roll, ends) = (&self.rolls[k], self.rolls[k].ends());
            match roll.about {
                Err(_) => return There::Not(begun),
                Ok(_) if t < ends => return There::Film(k),
                Ok(_) if t < ends + HELD || ends + SHORT >= self.seconds => return There::Held(k),
                Ok(_) => {}
            }
        }
        let next = begun.map_or(0, |k| k + 1);
        match self.rolls.get(next) {
            Some(roll) if t + HELD > roll.begins && roll.about.is_ok() => There::Early(next),
            _ => There::Not(begun),
        }
    }

    /// The piece that shows at `t` seconds.
    fn shows(&self, t: f64) -> Option<usize> {
        match self.there(t) {
            There::Film(k) | There::Held(k) | There::Early(k) => Some(k),
            There::Not(_) => None,
        }
    }

    /// How far piece `k` has come at `t` seconds, if the one before it goes on. 1: it is there, and so it is with the last
    /// picture that both of them have.
    fn come(&self, k: usize, t: f64) -> f64 {
        let Some(before) = k.checked_sub(1).map(|b| &self.rolls[b]) else { return 1. };
        let (begins, ends) = (self.rolls[k].begins, self.rolls[k].ends());
        let next = self.rolls.get(k + 1).map_or(f64::INFINITY, |roll| roll.begins);
        let long = (before.ends().min(ends).min(next) - begins).min(BLEND);
        // The first frame has a part of the way behind it, as when one look gives way to the next (`story::cues`).
        if long < 1e-6 { 1. } else { ease((t - begins + 1. / self.fps as f64) / long + 1e-6) }
    }

    /// The picture at `t` seconds of the song. A piece that cannot be read is an error only where it would show.
    pub fn at(&mut self, t: f64) -> Result<Shown<'_>, String> {
        let k = match self.there(t) {
            There::Film(k) | There::Held(k) | There::Early(k) => k,
            There::Not(Some(k)) if self.rolls[k].about.is_err() => return Err(self.rolls[k].about.clone().unwrap_err()),
            There::Not(_) => return Ok(Shown::Nothing),
        };
        let come = self.come(k, t);
        for (i, roll) in self.rolls.iter_mut().enumerate() {
            if i != k && !(come < 1. && i + 1 == k) && self.coming != Some(i) {
                roll.rest();
            }
        }
        let wanted = (k, self.rolls[k].turn_to(t)?);
        if come < 1. {
            self.rolls[k - 1].turn_to(t)?;
            let share = (come * 256.).round() as u16;
            let mix = |(&a, &b): (&u8, &u8)| ((u16::from(a) * (256 - share) + u16::from(b) * share + 128) >> 8) as u8;
            self.mixed.clear();
            self.mixed.extend(self.rolls[k - 1].frame.iter().zip(&self.rolls[k].frame).map(mix));
            self.given = None;
            return Ok(Shown::New(&self.mixed));
        }
        if self.given.replace(wanted) == Some(wanted) {
            return Ok(Shown::Same);
        }
        Ok(Shown::New(&self.rolls[k].frame))
    }

    /// Open the piece that comes on screen within a second of frame `i`, so that nobody waits for it then, and close all that are
    /// neither that one nor on screen. `on_screen` says for each frame of the video whether a look shows the footage.
    pub fn ready(&mut self, on_screen: &[bool], i: usize) {
        let shows = |j: usize| self.shows(j as f64 / self.fps as f64).filter(|_| on_screen.get(j) == Some(&true));
        let comes = (i + 1..=i + self.fps).find_map(|j| shows(j).filter(|_| shows(j) != shows(j - 1)).map(|k| (j, k)));
        let now = shows(i).map(|k| (k, self.come(k, i as f64 / self.fps as f64) < 1.));
        self.coming = comes.map(|(_, k)| k);
        for (k, roll) in self.rolls.iter_mut().enumerate() {
            if self.coming != Some(k) && !now.is_some_and(|(on, mixed)| k == on || mixed && k + 1 == on) {
                roll.rest();
            }
        }
        if let Some((j, k)) = comes {
            let roll = &mut self.rolls[k];
            // What is wrong with it is said when it is to be shown.
            let _ = roll.number(j as f64 / self.fps as f64).and_then(|(wanted, _)| roll.open(wanted).map(|_| ()));
        }
    }

    /// Where it is on screen and has no picture.
    pub fn gaps(&self, on_screen: &[bool]) -> Vec<Gap> {
        let time = |i: usize| i as f64 / self.fps as f64;
        let mut gaps: Vec<(Gap, bool)> = vec![];
        for (i, _) in on_screen.iter().enumerate().filter(|(_, on)| **on) {
            let (after, bare) = match self.there(time(i)) {
                There::Film(_) => continue,
                There::Held(k) => (Some(k), false),
                There::Early(k) => (k.checked_sub(1), false),
                There::Not(k) => (k, true),
            };
            match gaps.last_mut() {
                Some((gap, all_held)) if gap.to == time(i) && gap.after == after => (gap.to, *all_held) = (time(i + 1), *all_held && !bare),
                _ => gaps.push((Gap { from: time(i), to: time(i + 1), after }, !bare)),
            }
        }
        gaps.into_iter().filter(|(_, all_held)| !all_held).map(|(gap, _)| gap).collect()
    }

    /// Two pieces that begin on the same frame of a video at this rate: the first of them would never show.
    fn crowded(&self) -> Option<String> {
        let two = self.rolls.windows(2).find(|two| two[0].begins == two[1].begins)?;
        let (frame, fps) = ((two[0].begins * self.fps as f64).round(), self.fps);
        Some(format!(
            "\"{}\" and \"{}\" begin on the same frame of the video ({frame} at {fps} a second, {}), so the first would never show. Remove one, or let it begin elsewhere.",
            two[0].name(),
            two[1].name(),
            clock(two[0].begins)
        ))
    }

    /// Why no video can be made with it, in words for the owner: they name the seconds of the song that have no footage.
    pub fn problem(&self, on_screen: &[bool]) -> Option<String> {
        if let Some(why) = self.crowded().filter(|_| on_screen.contains(&true)) {
            return Some(why);
        }
        let gaps = self.gaps(on_screen);
        let when = |gap: &Gap| format!("from {} to {}", clock(gap.from), clock(gap.to));
        gaps.first()?;
        if self.pieces.is_empty() {
            let when = listed(gaps.iter().map(when).collect());
            return Some(format!(
                "The look \"Footage\" shows a video of your own, and this song has none yet. It is on screen {when}. Choose one under the look."
            ));
        }
        if let Some((gap, why)) = gaps.iter().find_map(|gap| Some((gap, self.rolls[gap.after?].about.as_ref().err()?))) {
            return Some(format!("{why} The look \"Footage\" shows it {}.", when(gap)));
        }
        let why = |gap: &Gap| match gap.after {
            Some(k) => format!("{} (\"{}\" ends at {})", when(gap), self.rolls[k].name(), clock(self.rolls[k].ends())),
            None => format!("{} (\"{}\" begins at {})", when(gap), self.rolls[0].name(), clock(self.rolls[0].begins)),
        };
        Some(format!("The look \"Footage\" is on screen and has no video {}.", listed(gaps.iter().map(why).collect())))
    }

    /// The files that it shows, for the note beside a video: another film may have the same name later, so each has its size and when
    /// it was written, in seconds since 1970.
    pub fn made_with(&self) -> Value {
        let since = |time: SystemTime| time.duration_since(SystemTime::UNIX_EPOCH).ok().map(|t| (t.as_secs_f64() * 1000.).round() / 1000.);
        let one = |(piece, stamp): (&Piece, &Stamp)| json!({ "file": piece.file, "at": piece.at, "bytes": stamp.map(|s| s.0), "written": stamp.and_then(|s| s.1).and_then(since) });
        self.pieces.iter().zip(&self.stamps).map(one).collect()
    }

    /// Each piece as the `footage` command tells it: its file, where it begins, what it is or why it cannot be read.
    pub fn told(&self) -> Vec<Value> {
        let one = |(piece, roll): (&Piece, &Roll)| {
            let (about, problem) = (roll.about.as_ref().ok().map(About::told), roll.about.as_ref().err());
            json!({ "file": piece.file, "at": piece.at, "about": about, "problem": problem })
        };
        self.pieces.iter().zip(&self.rolls).map(one).collect()
    }
}

/// "a", "a and b", "a, b and c", "a, b, c and in 2 more places".
fn listed(mut words: Vec<String>) -> String {
    let more = words.len().saturating_sub(3);
    words.truncate(3);
    let last = match more {
        0 => words.pop().unwrap_or_default(),
        1 => "in 1 more place".into(),
        _ => format!("in {more} more places"),
    };
    if words.is_empty() { last } else { format!("{} and {last}", words.join(", ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_what_it_is() {
        let told = |space: &str, pixels: &str, height: u32| {
            json!({ "streams": [{ "width": 2560, "height": height, "avg_frame_rate": "60000/1001", "time_base": "1/60000", "color_space": space, "pix_fmt": pixels }],
                    "packets": (0..600).map(|n| json!({ "pts": n * 1001, "duration": 1001, "flags": "___" })).collect::<Vec<_>>() })
        };
        let about = About::parse(&told("bt709", "yuv420p", 1440)).unwrap();
        assert_eq!((about.size, about.seconds, about.matrix, about.times.len()), ((2560, 1440), 10.01, None, 600));
        assert!((about.fps - 59.94).abs() < 0.001);
        assert_eq!(About::parse(&told("unknown", "yuv420p", 1440)).unwrap().matrix.as_deref(), Some("bt709"));
        assert_eq!(About::parse(&told("", "yuv420p", 480)).unwrap().matrix.as_deref(), Some("bt601"));
        assert_eq!(About::parse(&told("unknown", "gbrp", 1440)).unwrap().matrix, None);
        assert_eq!(About::parse(&json!({ "streams": [] })), None);

        // Frames that are not evenly apart, in the order in which they are read, after two that are not shown and a sound that begins
        // half a second earlier.
        let mut uneven = told("bt709", "yuv420p", 1440);
        (uneven["streams"][0]["time_base"], uneven["format"]["start_time"]) = (json!("1/1000"), json!("1.000000"));
        let packet = |(pts, long, flags): (i64, i64, &str)| json!({ "pts": pts, "duration": long, "flags": flags });
        uneven["packets"] = [(1450, 25, "KD_"), (1475, 25, "_D_"), (1500, 40, "K__"), (1700, 300, "___"), (1540, 160, "___")].map(packet).into();
        let about = About::parse(&uneven).unwrap();
        assert_eq!((&about.times[..], about.seconds, about.late), (&[0., 0.04, 0.2][..], 0.5, 0.5));
        // A file that does not say when its frames come has them evenly apart.
        uneven["packets"][3]["pts"] = Value::Null;
        let about = About::parse(&uneven).unwrap();
        assert_eq!((about.times.len(), about.late), (3, 0.));
        assert!((about.times[2] - 2. * 1001. / 60000.).abs() < 1e-9 && (about.seconds - 3. * 1001. / 60000.).abs() < 1e-9);
        uneven["packets"] = json!([]);
        assert_eq!(About::parse(&uneven), None);
    }

    fn piece(file: &str, at: f64) -> Piece {
        Piece { file: file.into(), at }
    }

    #[test]
    fn the_settings_name_one_file_or_pieces() {
        let cfg = json!({ "footage": { "One": "a.mp4", "None": "", "Two": [{ "file": "b.mp4", "at": 42.5 }, { "file": "a.mp4", "at": 0 }], "Late": [{ "file": "a.mp4", "at": 3.25 }],
            "Odd": [{ "file": "" , "at": 1 }, { "file": "a.mp4" }, { "file": "a.mp4", "at": -1 }, "a.mp4", 7] } });
        assert_eq!(of(&cfg, "One"), [piece("a.mp4", 0.)]);
        assert_eq!(of(&cfg, "Two"), [piece("a.mp4", 0.), piece("b.mp4", 42.5)]);
        assert_eq!(["None", "Odd", "Other"].map(|title| of(&cfg, title)), [vec![], vec![], vec![]]);
        assert_eq!(of(&json!({}), "One"), []);
        // One that starts with the song is kept as it always was, so an older WaveForm reads it too.
        assert_eq!(kept(&of(&cfg, "One")), json!("a.mp4"));
        assert_eq!((kept(&of(&cfg, "Late")), kept(&[])), (cfg["footage"]["Late"].clone(), Value::Null));
        assert_eq!(kept(&of(&cfg, "Two")), json!([{ "file": "a.mp4", "at": 0. }, { "file": "b.mp4", "at": 42.5 }]));
    }

    /// Pieces that were not read from files: each a name, where it begins, and its seconds, if it can be read.
    fn told(pieces: &[(&str, f64, Option<f64>)], fps: usize, seconds: f64) -> Footage {
        let mut film = Footage::open(Path::new("."), &[], (16, 16), fps, seconds);
        for &(name, at, long) in pieces {
            let times = |seconds: f64| (0..(seconds * 30.).round() as usize).map(|n| n as f64 / 30.).collect();
            let about = long.map(|seconds| About { size: (16, 16), fps: 30., seconds, matrix: None, times: times(seconds), late: 0. });
            let about = about.ok_or(format!("\"{name}\" is gone."));
            let begins = (at * fps as f64).round() / fps as f64;
            film.pieces.push(piece(name, at));
            film.rolls.push(Roll { path: name.into(), about, begins, size: (16, 16), reading: None, shown: None, frame: vec![] });
        }
        film
    }

    #[test]
    fn only_what_is_on_screen_has_to_be_there() {
        // A song of 20 s at 30 frames a second. The look is on screen from 5 to 11 s and from 15 to 20 s.
        let on = |parts: &[(usize, usize)]| (0..600).map(|i| parts.iter().any(|&(a, b)| (a * 30..b * 30).contains(&i))).collect::<Vec<bool>>();
        let story = on(&[(5, 11), (15, 20)]);
        let says = |pieces: &[(&str, f64, Option<f64>)], on: &[bool]| told(pieces, 30, 20.).problem(on).unwrap_or_default();
        assert_eq!(says(&[("a.mp4", 5., Some(6.)), ("b.mp4", 15., Some(5.))], &story), "");
        assert_eq!(says(&[], &on(&[])), "");
        assert_eq!(
            says(&[], &story),
            "The look \"Footage\" shows a video of your own, and this song has none yet. It is on screen from 0:05.0 to 0:11.0 and from 0:15.0 to 0:20.0. Choose one under the look."
        );
        // Too short in the middle, at the song's end by more than a second, and by less.
        assert_eq!(
            says(&[("a.mp4", 5., Some(4.5)), ("b.mp4", 15., Some(5.))], &story),
            "The look \"Footage\" is on screen and has no video from 0:09.5 to 0:11.0 (\"a.mp4\" ends at 0:09.5)."
        );
        assert_eq!(says(&[("a.mp4", 5., Some(6.)), ("b.mp4", 15., Some(4.1))], &story), "");
        assert_eq!(says(&[("a.mp4", 0., Some(19.1))], &[true; 600]), "");
        assert_eq!(
            says(&[("a.mp4", 0., Some(5.))], &[true; 600]),
            "The look \"Footage\" is on screen and has no video from 0:05.0 to 0:20.0 (\"a.mp4\" ends at 0:05.0)."
        );
        // A frame less than it was meant to have is no gap, anywhere.
        assert_eq!(says(&[("a.mp4", 5., Some(3. - 1. / 30.)), ("b.mp4", 8., Some(12.))], &story), "");
        assert_eq!(
            says(&[("b.mp4", 6., Some(3.)), ("c.mp4", 17., Some(3.))], &story),
            "The look \"Footage\" is on screen and has no video from 0:05.0 to 0:06.0 (\"b.mp4\" begins at 0:06.0), from 0:09.0 to 0:11.0 (\"b.mp4\" ends at 0:09.0) and from 0:15.0 to 0:17.0 (\"b.mp4\" ends at 0:09.0)."
        );
        // Nor is one that begins on the next frame, as where a video of 30 frames a second rounds its beginning up.
        assert_eq!(says(&[("a.mp4", 5.03, Some(6.)), ("b.mp4", 15.05, Some(5.))], &story), "");
        assert_eq!(told(&[("a.mp4", 5.03, Some(6.))], 30, 20.).there(5.), There::Early(0));
        assert_eq!(
            says(&[("a.mp4", 5., Some(4.)), ("b.mp4", 10., Some(10.))], &story),
            "The look \"Footage\" is on screen and has no video from 0:09.0 to 0:10.0 (\"a.mp4\" ends at 0:09.0)."
        );
        // A file that is gone matters where it would show.
        let gone = [("a.mp4", 5., Some(6.)), ("x.mp4", 11.5, None), ("b.mp4", 15., Some(5.))];
        assert_eq!(says(&gone, &story), "");
        assert_eq!(says(&gone, &[true; 600]), "\"x.mp4\" is gone. The look \"Footage\" shows it from 0:11.5 to 0:15.0.");
        assert!(told(&gone, 30, 20.).at(12.).unwrap_err().contains("is gone"));
        assert_eq!(told(&gone, 30, 20.).at(1.), Ok(Shown::Nothing));
        assert_eq!(listed(["a", "b", "c", "d", "e"].map(String::from).to_vec()), "a, b, c and in 2 more places");
        assert_eq!((listed(vec!["a".into()]), listed(["a", "b", "c", "d"].map(String::from).to_vec())), ("a".into(), "a, b, c and in 1 more place".into()));
    }

    #[test]
    fn a_piece_begins_on_a_frame_and_dissolves_only_out_of_one_that_goes_on() {
        // 2.017 s is frame 121 of 60 a second, and frame 61 of 30 (2.0333 s).
        for (fps, frame) in [(60, 121), (30, 61)] {
            let film = told(&[("a", 0., Some(2.017)), ("b", 2.017, Some(9.))], fps, 11.);
            let there = |i: usize| film.there(i as f64 / fps as f64);
            assert_eq!((there(frame - 1), there(frame)), (There::Film(0), There::Film(1)));
            assert_eq!(film.come(1, frame as f64 / fps as f64), 1.);
        }
        let film = told(&[("a", 0., Some(9.)), ("b", 4., Some(1.)), ("c", 4.5, Some(5.)), ("d", 7., Some(4.))], 60, 11.);
        // For half a second only: then the next one begins.
        assert!(film.come(1, 4.) > 0. && film.come(1, 4.) < 0.01 && film.come(1, 4. + 29. / 60.) == 1.);
        assert!((film.come(2, 4.5 + 14. / 60.) - 0.5).abs() < 1e-5 && film.come(2, 5.) == 1.);
        assert!(film.come(3, 7.9) < 1. && film.come(3, 8.) == 1. && film.come(0, 0.) == 1.);

        // One that ends before the one it comes out of is there with its last picture, however short it is.
        for (fps, long) in [(60, 0.2), (30, 0.2), (60, 0.5), (30, 1. / 30.)] {
            let film = told(&[("long", 0., Some(9.)), ("short", 4., Some(long)), ("next", 4. + long, Some(5.))], fps, 9.);
            let come: Vec<f64> = (0..(long * fps as f64).round() as usize).map(|i| film.come(1, 4. + i as f64 / fps as f64)).collect();
            assert_eq!(come.last(), Some(&1.), "{long} s at {fps}: {come:?}");
            assert!(come.windows(2).all(|two| two[0] < two[1]), "{come:?}");
            let alone = told(&[("long", 0., Some(9.)), ("short", 4., Some(long))], fps, 9.);
            assert_eq!(alone.come(1, 4. + long - 1. / fps as f64), 1.);
        }
    }

    /// Two pieces on one frame of the video: one of them would never show. Which frame that is depends on the video's rate.
    #[test]
    fn two_pieces_cannot_begin_on_one_frame() {
        let says =
            |starts: [f64; 2], fps: usize| told(&[("a.mp4", starts[0], Some(9.)), ("b.mp4", starts[1], Some(9.))], fps, 14.).problem(&vec![true; 14 * fps]);
        let same = says([5., 5.005], 60).unwrap();
        assert!(same.contains("\"a.mp4\" and \"b.mp4\" begin on the same frame of the video (300 at 60 a second, 0:05.0)"), "{same}");
        assert!(says([5., 5.012], 30).unwrap().contains("(150 at 30 a second"));
        assert!(!says([5., 5.012], 60).unwrap().contains("same frame"));
        assert_eq!(told(&[("a.mp4", 5., Some(9.)), ("b.mp4", 5.005, Some(9.))], 60, 14.).problem(&[false; 840]), None, "nobody sees it");
    }

    /// Whatever order they are asked for in, and at whatever rate, each moment has its own frame.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn each_moment_has_its_own_frame() {
        let dir = std::env::temp_dir().join(format!("waveform-footage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let [clip, dark] = ["clip.mp4", "dark.mp4"].map(|name| dir.join(name));
        // Frame n is a gray that rises with n. In the other one it falls.
        for (light, out) in [("16+N*1.5", &clip), ("220-N*1.5", &dark)] {
            let mut cmd = encode::quiet_command("ffmpeg");
            let source = format!("color=black:s=160x90:r=30:d=4,geq=lum={light}:cb=128:cr=128");
            cmd.args(["-v", "error", "-f", "lavfi", "-i", &source, "-crf", "4", "-g", "50"]).arg(out);
            assert!(encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap().status.success());
        }
        let whole = |file: &Path| [Piece { file: file.to_path_buf(), at: 0. }];
        let mut film = Footage::open(&dir, &whole(&clip), (64, 48), 60, 9.);
        let about = film.rolls[0].about.clone().unwrap();
        assert_eq!(
            (about.size, about.fps, about.seconds, about.matrix.as_deref(), about.times.len(), about.late),
            ((160, 90), 30., 4., Some("bt601"), 120, 0.)
        );
        let gray = |light: f64| ((light - 16.) * 255. / 219.).round() as i32;
        let rising = |n: usize| gray(16. + n as f64 * 1.5);
        for (n, half) in [(0, 0), (0, 1), (1, 0), (2, 0), (50, 0), (7, 0), (7, 1), (8, 0), (119, 0), (30, 0), (31, 0)] {
            let same = film.given == Some((0, n));
            match film.at((2 * n + half) as f64 / 60.).unwrap() {
                Shown::Same => assert!(same, "nothing at {n}"),
                Shown::New(frame) => {
                    assert_eq!(frame.len(), 64 * 48 * 4);
                    assert!((i32::from(frame[4 * 1000]) - rising(n)).abs() <= 1 && !same, "{} is not {} at {n}", frame[4000], rising(n));
                }
                Shown::Nothing => panic!("no footage at {n}"),
            }
        }
        assert_eq!(film.at(9. - 1. / 60.), Ok(Shown::Nothing), "it ended long ago");
        // At the end of a song that is a little longer its last one stays.
        film = Footage::open(&dir, &whole(&clip), (64, 48), 60, 4.9);
        assert!(matches!(film.at(4.5), Ok(Shown::New(f)) if (i32::from(f[0]) - rising(119)).abs() <= 1));
        assert_eq!(film.at(4.85), Ok(Shown::Same));

        drop(film);

        // Three pieces, the first two end to end, and the second goes on for a second after the third has begun.
        let pieces = [Piece { file: clip.clone(), at: 0. }, Piece { file: dark.clone(), at: 4. }, Piece { file: clip.clone(), at: 7. }];
        let falling = |n: usize| gray(220. - n as f64 * 1.5);
        let open = || Footage::open(&dir, &pieces, (64, 48), 60, 11.);
        let seen = |film: &mut Footage, i: usize| match film.at(i as f64 / 60.).unwrap() {
            Shown::New(frame) => Some(i32::from(frame[4 * 1000])),
            Shown::Same => None,
            Shown::Nothing => panic!("no footage in frame {i}"),
        };
        let mut film = open();
        let half = (falling(104) + rising(14)) / 2; // 29 frames after the third has begun half of it has come
        let wanted = [(238, rising(119)), (240, falling(0)), (242, falling(1)), (418, falling(89)), (449, half), (480, rising(30)), (658, rising(119))];
        // On and on, then back and forth: a frame is what its time says.
        for (i, light) in wanted.iter().chain([5, 1, 4, 0, 3, 6, 2].map(|k| &wanted[k])) {
            let got = seen(&mut film, *i).unwrap();
            assert!((got - light).abs() <= 2, "frame {i} is {got}, not {light}");
            assert_eq!(seen(&mut open(), *i), Some(got), "frame {i} from the start and on its own");
        }
        // A file that says it has two frames more than it has: the last one stays, wherever one comes from.
        for before in [None, Some(3), Some(238)] {
            let mut film = Footage::open(&dir, &whole(&clip), (64, 48), 60, 9.);
            let about = film.rolls[0].about.as_mut().unwrap();
            about.times.extend([4., 4. + 1. / 30.]);
            about.seconds += 2. / 30.;
            before.map(|i| seen(&mut film, i));
            assert!((seen(&mut film, 242).unwrap() - rising(119)).abs() <= 1, "after {before:?}");
        }
        // Play has the next piece open before it comes, and what it has open goes on being read.
        film = open();
        let on = [true; 660];
        seen(&mut film, 200);
        film.ready(&on, 200);
        assert_eq!((film.coming, film.rolls[1].reading.as_ref().map(|r| r.next)), (Some(1), Some(0)));
        let ffmpeg = film.rolls[1].reading.as_ref().unwrap().ffmpeg.id();
        for i in 201..=240 {
            seen(&mut film, i);
            film.ready(&on, i);
        }
        assert_eq!((film.rolls[1].reading.as_ref().unwrap().ffmpeg.id(), film.given), (ffmpeg, Some((1, 0))));
        assert!(film.coming.is_none());
        seen(&mut film, 250);
        assert!(film.rolls[0].reading.is_none(), "what is over is closed");

        let read = |name: &str| Footage::open(&dir, &whole(&dir.join(name)), (64, 48), 60, 4.).problem(&[true; 240]).unwrap();
        assert!(read("none.mp4").contains("not there any more") && read("none.mp4").contains("from 0:00.0 to 0:04.0"));
        std::fs::write(dir.join("text.mp4"), "no video").unwrap();
        assert!(read("text.mp4").contains("no video"));
        drop(film);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// A file's frames come when it says, evenly apart or not, and the same moment has the same one however it is come to: on and
    /// on, by a jump, or by the first look into the file.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn uneven_frames_are_shown_when_they_come() {
        let dir = std::env::temp_dir().join(format!("waveform-uneven-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Frame n is a gray that rises with n. It comes at `when(n)`, a word of ffmpeg's for the same `time(n)`.
        let make = |name: &str, when: &str, late: f64, more: &[&str]| {
            let file = dir.join(name);
            let source = format!("color=black:s=64x36:r=30:d=4,geq=lum=16+N*1.5:cb=128:cr=128,settb=1/90000,setpts='({when})/TB'");
            let mut cmd = encode::quiet_command("ffmpeg");
            cmd.args(["-v", "error", "-itsoffset", &late.to_string(), "-f", "lavfi", "-i", &source]).args(more);
            cmd.args(["-fps_mode", "passthrough", "-enc_time_base", "1/90000", "-crf", "4", "-g", "50", "-pix_fmt", "yuv420p"]).arg(&file);
            let out = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            file
        };
        // A camera's: every third frame late, and one that stands for half a second. The average is no help there.
        let uneven = |n: usize| n as f64 / 30. + if n % 3 == 1 { 0.012 } else { 0. } + if n >= 50 { 0.5 } else { 0. };
        let words = "N/30+if(eq(mod(N,3),1),0.012)+if(gte(N,50),0.5)";
        // A sound that begins a third of a second before the picture and goes on for longer.
        let sound = ["-f", "lavfi", "-i", "sine=d=9", "-map", "0:v", "-map", "1:a"];
        type Time<'a> = &'a (dyn Fn(usize) -> f64 + Sync);
        let clips: [(&str, &str, &[&str], Time, f64); 6] = [
            ("uneven.mp4", words, &[], &uneven, 0.),
            ("uneven.mkv", words, &[], &uneven, 0.),
            ("sound.mkv", words, &sound, &uneven, 0.333),
            ("30.mkv", "N/30", &[], &|n| n as f64 / 30., 0.),
            ("60.mp4", "N/60", &[], &|n| n as f64 / 60., 0.),
            ("59.94.mp4", "N*1001/60000", &[], &|n| n as f64 * 1001. / 60000., 0.),
        ];
        std::thread::scope(|all| {
            for clip in &clips {
                all.spawn(|| made(&dir, clip.0, &make(clip.0, clip.1, clip.4, clip.2), &(0..120).map(|n| clip.3(n)).collect::<Vec<_>>(), clip.4));
            }
        });
        /// The file has its frames at `times`, and shows them then.
        fn made(root: &Path, name: &str, file: &Path, times: &[f64], late: f64) {
            let piece = [Piece { file: file.to_path_buf(), at: 0.5 }];
            let open = |fps: usize| Footage::open(root, &piece, (64, 36), fps, 9.);
            let about = open(60).rolls[0].about.clone().unwrap();
            assert!(about.times.len() == 120 && about.times.iter().zip(times).all(|(a, b)| (a - b).abs() < 0.0011), "{name}: {:?}", about.times);
            assert!((about.late - late).abs() < 0.03, "{name}: {}", about.late);
            assert!((about.seconds - times[119]).abs() < 0.05, "{name} lasts {}", about.seconds);
            for fps in [30, 60] {
                let mut on = open(fps);
                let end = ((0.5 + about.seconds) * fps as f64) as usize;
                let mut shown = 0;
                let mut seen = vec![];
                for i in fps / 2..end {
                    if let Shown::New(frame) = on.at(i as f64 / fps as f64).unwrap() {
                        shown = i32::from(frame[4 * 500]);
                    }
                    let t = i as f64 / fps as f64 - 0.5;
                    let wanted = times.iter().rposition(|comes| *comes <= t + 0.0005).unwrap();
                    let near = |n: usize| (shown - (n as f64 * 1.5 * 255. / 219.).round() as i32).abs() <= 1;
                    // Where a frame comes within a thousandth of this moment either is right.
                    assert!(
                        near(wanted) || wanted < 119 && times[wanted + 1] - t < 0.0016 && near(wanted + 1),
                        "{name} at {fps}: frame {i} is {shown}, not {wanted}"
                    );
                    seen.push(shown);
                }
                // Back and forth in one that is open, and in one that is opened there.
                let mut jumps = open(fps);
                for k in [seen.len() - 1, 3, seen.len() / 2, 2, seen.len() - 9, 51, 50, seen.len() / 3] {
                    let t = (fps / 2 + k) as f64 / fps as f64;
                    let one = |film: &mut Footage| {
                        assert_ne!(film.at(t).unwrap(), Shown::Nothing);
                        i32::from(film.rolls[0].frame[4 * 500])
                    };
                    assert_eq!((one(&mut jumps), one(&mut open(fps))), (seen[k], seen[k]), "{name} at {fps}: {k} after the beginning");
                }
            }
        }
        // What a file is was kept, and is asked for again when the file is another one.
        let file = dir.join("60.mp4");
        assert_eq!(std::fs::read_dir(dir.join(".cache").join("footage")).unwrap().count(), clips.len());
        assert_eq!(About::of(&dir, &file), About::read(&file));
        std::fs::copy(dir.join("uneven.mp4"), &file).unwrap();
        assert!(About::of(&dir, &file).unwrap().seconds > 4.);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whoever jumps about in the song has no more files open than those that show and the one that comes.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn only_what_shows_or_comes_is_open() {
        let dir = std::env::temp_dir().join(format!("waveform-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=64x36:r=30:d=3"]).arg(&clip);
        assert!(encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap().status.success());
        // Six pieces, one every 10 s. The look is on screen for the 3 s of each. The last two overlap for a second.
        let starts = [10., 20., 30., 40., 50., 52.];
        let pieces = starts.map(|at| Piece { file: clip.clone(), at });
        let mut film = Footage::open(&dir, &pieces, (16, 16), 60, 60.);
        let on: Vec<bool> = (0..3600).map(|i| starts.iter().any(|at| (at * 60. ..(at + 3.) * 60.).contains(&(i as f64)))).collect();
        let open = |film: &Footage| film.rolls.iter().enumerate().filter(|(_, roll)| roll.reading.is_some()).map(|(k, _)| k).collect::<Vec<_>>();
        for (k, at) in starts[..5].iter().enumerate() {
            film.ready(&on, ((at - 0.5) * 60.) as usize);
            assert_eq!(open(&film), [k], "just before {at}");
        }
        film.ready(&on, 5 * 60);
        assert_eq!(open(&film), [0; 0], "nothing comes");
        // Played on, the file that was opened ahead is the one that shows, and both of a dissolve stay open.
        let show = |film: &mut Footage, i: usize| {
            assert!(film.at(i as f64 / 60.).unwrap() != Shown::Nothing || !on[i]);
            film.ready(&on, i);
        };
        film.ready(&on, 49 * 60 + 30);
        let ffmpeg = film.rolls[4].reading.as_ref().unwrap().ffmpeg.id();
        (50 * 60..52 * 60 + 10).for_each(|i| show(&mut film, i));
        assert_eq!((film.rolls[4].reading.as_ref().unwrap().ffmpeg.id(), open(&film)), (ffmpeg, vec![4, 5]));
        show(&mut film, 53 * 60 + 5);
        assert_eq!(open(&film), [5]);
        film.ready(&on, 56 * 60);
        assert_eq!(open(&film), [0; 0], "the look has gone");
        drop(film);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
