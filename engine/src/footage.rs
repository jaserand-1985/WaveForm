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
use crate::projection;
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

impl Piece {
    /// The frame of a video of `fps` that it begins on: counted in whole thousandths of a second, as a drop set by ear is, so that
    /// the two meet where they are set to the same time.
    pub fn frame(&self, fps: usize) -> usize {
        projection::frame_at((self.at * 1000.).round() as usize, 1000, fps)
    }

    /// Whether it is this file from this moment on, however its path is written.
    pub fn is(&self, other: &Piece) -> bool {
        self.frame(1000) == other.frame(1000) && config::norm_case(&self.file) == config::norm_case(&other.file)
    }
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
    /// Whether ffmpeg finds a moment in it. In a file without a list of its frames (.ts, .avi) it lands on another one, so those are
    /// read from their first frame on, whichever is wanted.
    exact: bool,
}

impl About {
    /// What a file is. To find out ffprobe reads all of it, seconds for a long one, so it is kept for as long as the file stays the same.
    pub fn of(root: &Path, file: &Path) -> Result<Self, String> {
        let place = || {
            let (bytes, _, stamp) = config::stat_key(file).ok()?;
            let key = Sha1::digest(format!("v4|{}|{bytes}|{stamp}", config::real_path(file).display()).as_bytes());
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
        let ask = |wanted: &str, span: &[&str]| {
            let mut cmd = encode::quiet_command("ffprobe");
            // V: the cover that some files carry is a video of one frame, and not meant.
            cmd.args(["-v", "error", "-select_streams", "V:0"]).args(span).args(["-show_entries", wanted, "-of", "json"]).arg(path);
            let failed = |why: String| Unread::Other(format!("The footage \"{name}\" could not be read ({why})."));
            let out = encode::run_with_timeout(cmd, Duration::from_secs(600)).map_err(failed)?;
            Self::heard(out.status.success(), serde_json::from_slice(&out.stdout).unwrap_or_default())
        };
        let told = ask("stream=width,height,avg_frame_rate,time_base,color_space,pix_fmt:format=start_time,format_name:packet=pts,dts,duration,flags", &[]);
        // The frames as they come out of it, those of its beginning or all, for a file whose own account of them does not do.
        let decoded = |all: bool| ask("stream=width:frame=best_effort_timestamp,duration", if all { &[] } else { &["-read_intervals", "%+#90"] });
        told.and_then(|told| Self::parse(&told, decoded)).map_err(|why| match why {
            Unread::Video => format!("\"{name}\" is no video that ffmpeg can read."),
            Unread::Times => {
                format!("The footage \"{name}\" does not say when each of its pictures comes, so it cannot go with the song. Save it as an .mp4 again.")
            }
            Unread::Broken => format!("The footage \"{name}\" could not be read to its end. Is the file whole?"),
            Unread::Other(why) => why,
        })
    }

    /// What ffprobe told, if it got to the end. What it said before it failed is a part of the file, and not taken for all of it.
    fn heard(well: bool, told: Value) -> Result<Value, Unread> {
        match well {
            true => Ok(told),
            false if ["streams", "packets", "frames"].iter().all(|what| told[what][0].is_null()) => Err(Unread::Video),
            false => Err(Unread::Broken),
        }
    }

    fn parse(told: &Value, decoded: impl Fn(bool) -> Result<Value, Unread>) -> Result<Self, Unread> {
        let stream = &told["streams"][0];
        let side = |key: &str| stream[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0).ok_or(Unread::Video);
        let ratio = |key: &str| {
            let (over, under) = stream[key].as_str()?.split_once('/')?;
            let (over, under) = (over.parse::<f64>().ok()?, under.parse::<f64>().ok()?);
            (over > 0. && under > 0.).then_some((over, under))
        };
        let (fps, base) = (ratio("avg_frame_rate").ok_or(Unread::Video)?, ratio("time_base").ok_or(Unread::Video)?);
        let (fps, time) = (fps.0 / fps.1, |ticks: i64| ticks as f64 * base.0 / base.1);
        let size = (side("width")?, side("height")?);
        let written = |key: &str| stream[key].as_str().unwrap_or("");
        let rgb = ["rgb", "bgr", "gbr", "pal8", "gray"].iter().any(|kind| written("pix_fmt").contains(kind));
        // As players do: a file that does not say is taken for what files of its size are.
        let matrix = (!rgb && matches!(written("color_space"), "" | "unknown")).then(|| if size.1 >= 720 { "bt709" } else { "bt601" }.to_string());
        let format = told["format"]["format_name"].as_str().unwrap_or("");
        let exact = format.contains("mp4") || format.contains("matroska");

        // One packet is one frame. Those marked D are only there for others to be made from.
        let packets: Vec<&Value> = told["packets"].as_array().into_iter().flatten().filter(|p| !p["flags"].as_str().unwrap_or("").contains('D')).collect();
        // How many a second there are is no help where a file only has places for frames: of an .avi that was made by copying ffmpeg
        // says 600, and of a bare stream 25.
        let step = if exact { None } else { Self::steps(&packets) };
        // An .avi has places for its frames, one after another, and some of them may be empty.
        let place = step.or_else(|| {
            let steps = packets.windows(2).filter_map(|two| two[1]["dts"].as_i64()?.checked_sub(two[0]["dts"].as_i64()?));
            steps.filter(|step| *step > 0 && format == "avi").min()
        });
        let fps = place.map_or(fps, |place| 1. / time(place));
        // When each comes and how long it stays, if all of them say so.
        let when = |one: &Value, key: &str| Some((one[key].as_i64()?, one["duration"].as_i64().unwrap_or(0)));
        let list = |told: &Value| told["frames"].as_array().map(|list| list.iter().map(|one| when(one, "best_effort_timestamp")).collect::<Vec<_>>());
        let all = |told: &Value| list(told)?.into_iter().collect::<Option<Vec<_>>>();
        let mut come: Vec<(i64, i64)> = match packets.iter().map(|p| when(p, "pts")).collect() {
            Some(come) => come,
            // Some say when and some do not, or none does. They are in even steps if they are read in even steps, as in most .avi files.
            None if let Some(step) = step => (0..packets.len() as i64).map(|n| (n * step, step)).collect(),
            // What comes out of the decoder may still know, and nothing is made up here. In an .avi with frames left out it does but for
            // the last ones: it takes the time from a frame that is read later. They follow one place after another.
            None => {
                let told = decoded(true)?;
                match (list(&told), place) {
                    (Some(mut frames), Some(place)) => {
                        let known = frames.iter().rposition(Option::is_some).ok_or(Unread::Times)?;
                        for k in known..frames.len() {
                            frames[k] = Some((frames[k].map_or_else(|| frames[k - 1].map_or(0, |before| before.0 + place), |own| own.0), place));
                        }
                        // Not if the file says of one that it comes later than that.
                        let said = packets.iter().filter_map(|p| p["pts"].as_i64()).max();
                        frames.into_iter().collect::<Option<Vec<_>>>().filter(|come| said <= come.iter().map(|c| c.0).max())
                    }
                    _ => all(&told),
                }
                .ok_or(Unread::Times)?
            }
        };
        // Frames that come before the one that is stored first are those that a cut left without the ones they are made from. So are
        // the first ones of all where none of them is a whole picture.
        let stored_first = come.first().ok_or(Unread::Video)?.0;
        if come.iter().any(|c| c.0 < stored_first) || !packets[0]["flags"].as_str().unwrap_or("").contains('K') {
            let begins = all(&decoded(false)?).ok_or(Unread::Times)?.iter().map(|c| c.0).min().ok_or(Unread::Times)?;
            come.retain(|c| c.0 >= begins);
        }
        // They are stored in the order in which they are read, which is another one.
        come.sort_by_key(|c| c.0);
        let (first, last) = (*come.first().ok_or(Unread::Times)?, *come.last().ok_or(Unread::Times)?);
        let stays = place.unwrap_or(last.1);
        let seconds = if stays > 0 { time(last.0 - first.0 + stays) } else { time(last.0 - first.0) + 1. / fps };
        // ffmpeg counts from there when it is told where to begin, and from nought where the file does not say.
        let begins = told["format"]["start_time"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.);
        Ok(Self { size, fps, seconds, matrix, times: come.iter().map(|c| time(c.0 - first.0)).collect(), late: time(first.0) - begins, exact })
    }

    /// How far apart the frames are read, if that is the same all through and what is said of when some of them come agrees: each of these
    /// has a place of its own, and they lie no further apart than there are frames. (They come in another order than they are read.)
    fn steps(packets: &[&Value]) -> Option<i64> {
        let read = packets.iter().map(|p| p["dts"].as_i64()).collect::<Option<Vec<_>>>()?;
        let step = read.get(1)?.checked_sub(read[0]).filter(|step| *step > 0)?;
        let mut come: Vec<_> = packets.iter().filter_map(|p| p["pts"].as_i64()).collect();
        come.sort_unstable();
        let far = come.last().zip(come.first()).map_or(0, |(last, first)| (last - first) / step);
        let placed = come.iter().all(|at| (at - read[0]) % step == 0) && come.windows(2).all(|two| two[0] < two[1]) && far < read.len() as i64;
        (placed && read.windows(2).all(|two| two[1] - two[0] == step)).then_some(step)
    }

    pub fn told(&self) -> Value {
        json!({ "width": self.size.0, "height": self.size.1, "fps": (self.fps * 1000.).round() / 1000., "seconds": (self.seconds * 1000.).round() / 1000. })
    }
}

/// Why a file cannot be footage.
#[derive(Debug, PartialEq)]
enum Unread {
    /// There is no video in it.
    Video,
    /// It does not say when its frames come.
    Times,
    /// It ends before it should, or is broken.
    Broken,
    Other(String),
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
    /// The frame of the video that it begins on, and the second of the song that this is.
    start: usize,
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
        if reading.next <= wanted {
            // It ended before that one. What it gave last is another one, and nothing more comes.
            (self.reading, frame) = (None, None);
            if wanted + FEWER > last {
                // The file says it is a frame or two longer than it is. The last one that it has is the same whoever asks for it.
                let from = wanted.saturating_sub(FEWER);
                frame = self.read(from)?.frames.iter().take(wanted - from).last();
            }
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
        // Halfway from the frame before it, so that rounding never lands on the wrong side. Of several that come at one moment that is
        // the first: ffmpeg only knows moments.
        let from = about.times.partition_point(|comes| *comes < about.times[first]);
        let moment = from.checked_sub(1).map(|before| about.late + (about.times[before] + about.times[from]) / 2.);
        let skip = match moment.filter(|at| about.exact && *at > 0.) {
            Some(at) => {
                cmd.args(["-ss", &format!("{at:.6}")]);
                first - from
            }
            None => first,
        };
        let skip = if skip > 0 { format!("trim=start_frame={skip},") } else { String::new() };
        let matrix = about.matrix.as_ref().map(|m| format!(":in_color_matrix={m}")).unwrap_or_default();
        // It fills the frame. What is too much on one side is cut off. The frames go out numbered: ffmpeg complains of two that come
        // closer to each other than the average.
        let fill = format!(
            "{skip}scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos+accurate_rnd+full_chroma_int+full_chroma_inp{matrix}:out_range=pc,crop={w}:{h},format=rgba,setpts=N/TB"
        );
        cmd.arg("-i").arg(&self.path).args(["-map", "0:V:0", "-fps_mode", "passthrough", "-vf", &fill, "-f", "rawvideo", "-"]);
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
            start: piece.frame(fps),
            begins: piece.frame(fps) as f64 / fps as f64,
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

    /// Two pieces that begin on the same frame of a video at this rate, and the look is on screen before the next one begins: the
    /// first of the two would never show.
    fn crowded(&self, on_screen: &[bool]) -> Option<String> {
        let start = |k: usize| self.rolls.get(k).map_or(on_screen.len(), |roll| roll.start.min(on_screen.len()));
        let meet = |k: &usize| self.rolls[k - 1].start == self.rolls[*k].start;
        // Of three on one frame the last one has the frames that follow.
        let seen = |k: &usize| (k + 1..=self.rolls.len()).find(|j| start(*j) > start(*k)).is_some_and(|j| on_screen[start(*k)..start(j)].contains(&true));
        let k = (1..self.rolls.len()).filter(meet).find(seen)?;
        let (two, frame, fps) = (&self.rolls[k - 1..=k], self.rolls[k].start, self.fps);
        Some(format!(
            "\"{}\" and \"{}\" begin on the same frame of the video ({frame} at {fps} a second, {}), so the first would never show. Remove one, or let it begin elsewhere.",
            two[0].name(),
            two[1].name(),
            clock(two[0].begins)
        ))
    }

    /// Why no video can be made with it, in words for the owner: they name the seconds of the song that have no footage.
    pub fn problem(&self, on_screen: &[bool]) -> Option<String> {
        if let Some(why) = self.crowded(on_screen) {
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
                    "format": { "format_name": "mov,mp4,m4a,3gp,3g2,mj2" },
                    "packets": (0..600).map(|n| json!({ "pts": n * 1001, "duration": 1001, "flags": if n == 0 { "K__" } else { "___" } })).collect::<Vec<_>>() })
        };
        // The decoder is not asked where the file itself says all.
        let parse = |told: &Value| About::parse(told, |_| panic!("nothing to ask"));
        let about = parse(&told("bt709", "yuv420p", 1440)).unwrap();
        assert_eq!((about.size, about.seconds, about.matrix, about.times.len(), about.exact), ((2560, 1440), 10.01, None, 600, true));
        assert!((about.fps - 59.94).abs() < 0.001);
        assert_eq!(parse(&told("unknown", "yuv420p", 1440)).unwrap().matrix.as_deref(), Some("bt709"));
        assert_eq!(parse(&told("", "yuv420p", 480)).unwrap().matrix.as_deref(), Some("bt601"));
        assert_eq!(parse(&told("unknown", "gbrp", 1440)).unwrap().matrix, None);
        assert_eq!(parse(&json!({ "streams": [] })), Err(Unread::Video));
        // What was told before it failed is not taken for all of it, whatever is missing in it.
        let part = |what: &str| json!({ what: [{ "best_effort_timestamp": 0 }] });
        assert_eq!(About::heard(true, part("frames")), Ok(part("frames")));
        assert_eq!(["frames", "packets", "streams"].map(|what| About::heard(false, part(what)).unwrap_err()), [Unread::Broken, Unread::Broken, Unread::Broken]);
        assert_eq!(About::heard(false, json!({ "streams": [], "packets": [] })), Err(Unread::Video));

        // Frames that are not evenly apart, in the order in which they are read, after two that are not shown and a sound that begins
        // half a second earlier.
        let mut uneven = told("bt709", "yuv420p", 1440);
        (uneven["streams"][0]["time_base"], uneven["format"]["start_time"]) = (json!("1/1000"), json!("1.000000"));
        let packet = |(pts, long, flags): (i64, i64, &str)| json!({ "pts": pts, "duration": long, "flags": flags });
        uneven["packets"] = [(1450, 25, "KD_"), (1475, 25, "_D_"), (1500, 40, "K__"), (1700, 300, "___"), (1540, 160, "___")].map(packet).into();
        let about = parse(&uneven).unwrap();
        assert_eq!((&about.times[..], about.seconds, about.late), (&[0., 0.04, 0.2][..], 0.5, 0.5));
        // ffmpeg counts from nought where a file does not say when it begins, and a picture may come before the sound.
        uneven["format"]["start_time"] = Value::Null;
        assert_eq!(parse(&uneven).unwrap().late, 1.5);
        uneven["format"]["start_time"] = json!("1.7");
        assert!((parse(&uneven).unwrap().late + 0.2).abs() < 1e-9);
        uneven["packets"] = json!([]);
        assert_eq!(parse(&uneven), Err(Unread::Video));
    }

    /// Where a file leaves out when some of its frames come, the decoder is asked, and nothing is made up.
    #[test]
    fn a_file_that_does_not_say_when_its_frames_come() {
        let told_read = |format: &str, packets: &[(Option<i64>, &str)], read: &dyn Fn(i64) -> Option<i64>| {
            let one = |(n, (pts, flags)): (usize, &(Option<i64>, &str))| json!({ "pts": pts, "dts": read(n as i64), "duration": 40, "flags": flags });
            let packets: Vec<Value> = packets.iter().enumerate().map(one).collect();
            json!({ "streams": [{ "width": 64, "height": 36, "avg_frame_rate": "25/1", "time_base": "1/1000", "pix_fmt": "yuv420p" }],
                    "format": { "format_name": format, "start_time": "0.000000" }, "packets": packets })
        };
        let told = |format: &str, packets: &[(Option<i64>, &str)]| told_read(format, packets, &|_| None);
        let frames =
            |times: &[Option<i64>]| json!({ "frames": times.iter().map(|t| json!({ "best_effort_timestamp": t, "duration": 40 })).collect::<Vec<_>>() });
        let some = [(Some(0), "K__"), (Some(100), "___"), (None, "___"), (Some(140), "___")];
        // One is late, so frames that are evenly apart would be other ones.
        let about = About::parse(&told("matroska,webm", &some), |all| {
            assert!(all);
            Ok(frames(&[0, 40, 100, 140].map(Some)))
        });
        assert_eq!(about.unwrap().times, [0., 0.04, 0.1, 0.14]);
        assert_eq!(About::parse(&told("matroska,webm", &some), |_| Ok(frames(&[Some(0), None, Some(100), Some(140)]))), Err(Unread::Times));
        assert_eq!(About::parse(&told("matroska,webm", &some), |_| Err(Unread::Broken)), Err(Unread::Broken));
        // The frames of an .avi are in the even steps in which they are read, whatever number a second it claims, and ffmpeg does not
        // find a moment in it.
        let ask = |_: bool| -> Result<Value, Unread> { panic!("nothing to ask") };
        let none = some.map(|(_, flags)| (None, flags));
        for packets in [none, [(Some(0), "K__"), (Some(120), "___"), (None, "___"), (None, "___")]] {
            let about = About::parse(&told_read("avi", &packets, &|n| Some(n * 40 - 40)), ask).unwrap();
            assert_eq!((&about.times[..], about.fps, about.seconds, about.late, about.exact), (&[0., 0.04, 0.08, 0.12][..], 25., 0.16, 0., false));
        }
        // Not where some were left out: two after the first. The decoder knows it, but for the time of the last one.
        let left_out = told_read("avi", &none, &|n| Some(if n < 1 { 0 } else { n * 40 + 80 }));
        let about = About::parse(&left_out, |_| Ok(frames(&[Some(40), Some(160), Some(200), None]))).unwrap();
        assert_eq!((&about.times[..], about.seconds), (&[0., 0.12, 0.16, 0.2][..], 0.24));
        assert_eq!(About::parse(&left_out, |_| Ok(frames(&[Some(40), None, Some(200), None]))), Err(Unread::Times));
        // Nor where something else is said of when one comes, and nothing is known of a bare stream.
        let other = [(Some(0), "K__"), (Some(50), "___"), (None, "___"), (None, "___")];
        assert_eq!(About::parse(&told_read("mpeg", &other, &|n| Some(n * 40)), |_| Ok(frames(&[Some(0), None, None, None]))), Err(Unread::Times));
        assert_eq!(About::parse(&told("h264", &none), |_| Ok(frames(&[None; 4]))), Err(Unread::Times));
        // Even steps with a time that is further on than they go: one was left out, and what the file does say stays. The same with two at
        // one time. Nothing is made up that would come before it.
        let gap = [(Some(0), "K__"), (Some(40), "___"), (None, "___"), (Some(200), "___")];
        let twice = [(Some(0), "K__"), (Some(40), "___"), (None, "___"), (Some(40), "___")];
        for format in ["mpeg", "avi"] {
            let read = |packets| told_read(format, packets, &|n| Some(n * 40));
            let decoded = |times: [Option<i64>; 4]| move |all: bool| if all { Ok(frames(&times)) } else { Err(Unread::Broken) };
            let about = About::parse(&read(&gap), decoded([0, 40, 80, 200].map(Some))).unwrap();
            assert_eq!((&about.times[..], about.seconds, about.fps), (&[0., 0.04, 0.08, 0.2][..], 0.24, 25.), "{format}");
            assert_eq!(About::parse(&read(&twice), decoded([0, 40, 40, 80].map(Some))).unwrap().times, [0., 0.04, 0.04, 0.08], "{format}");
            assert_eq!(About::parse(&read(&gap), decoded([Some(0), Some(40), Some(80), None])), Err(Unread::Times), "{format}");
            // As far on as they go is no further, whichever is read first.
            let last = [(Some(120), "K__"), (Some(0), "___"), (None, "___"), (Some(80), "___")];
            assert_eq!(About::steps(&read(&last)["packets"].as_array().unwrap().iter().collect::<Vec<_>>()), Some(40), "{format}");
        }
        // A cut that left the two frames before its first whole picture without those that they are made from: they never come.
        let cut = [(Some(200), "K__"), (Some(120), "___"), (Some(160), "___"), (Some(280), "___"), (Some(240), "___")];
        let decoded = |all: bool| {
            assert!(!all, "its beginning will do");
            Ok(frames(&[200, 240, 280].map(Some)))
        };
        let about = About::parse(&told("matroska,webm", &cut), decoded).unwrap();
        assert_eq!((&about.times[..], about.late), (&[0., 0.04, 0.08][..], 0.2));
        assert_eq!(
            About::parse(&told("mpegts", &[(Some(120), "___"), (Some(160), "___"), (Some(200), "K__"), (Some(240), "___"), (Some(280), "___")]), decoded)
                .unwrap()
                .times
                .len(),
            3
        );
        // Two at one moment are two.
        assert_eq!(About::parse(&told("matroska,webm", &[(Some(0), "K__"), (Some(0), "K__"), (Some(66), "K__")]), ask).unwrap().times, [0., 0., 0.066]);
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
            let about = long.map(|seconds| About { size: (16, 16), fps: 30., seconds, matrix: None, times: times(seconds), late: 0., exact: true });
            let about = about.ok_or(format!("\"{name}\" is gone."));
            let start = piece(name, at).frame(fps);
            film.pieces.push(piece(name, at));
            film.rolls.push(Roll {
                path: name.into(),
                about,
                start,
                begins: start as f64 / fps as f64,
                size: (16, 16),
                reading: None,
                shown: None,
                frame: vec![],
            });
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
        // Halfway between two frames is the later one: these are 8.075 s and frame 484.5, 8.45 s and frame 253.5, 0.58 s and 14.5.
        for (two, fps, frame) in [([8.075, 8.08], 60, 485), ([8.45, 8.46], 30, 254), ([0.58, 0.6], 25, 15)] {
            assert_eq!(two.map(|at| piece("a.mp4", at).frame(fps)), [frame; 2]);
            assert!(says(two, fps).unwrap().contains(&format!("({frame} at {fps} a second")), "{two:?} at {fps}");
        }
    }

    /// Only where the look is on screen between the two of them and the next one is a picture lost.
    #[test]
    fn pieces_that_nobody_sees_may_begin_on_one_frame() {
        let film = told(&[("a.mp4", 5., Some(9.)), ("b.mp4", 5.005, Some(9.)), ("c.mp4", 10., Some(9.))], 60, 14.);
        let on = |from: usize, to: usize| (0..840).map(|i| (from..to).contains(&i)).collect::<Vec<bool>>();
        assert_eq!(film.problem(&on(0, 0)), None);
        assert_eq!(film.problem(&on(600, 840)), None, "the third one has begun by then");
        assert!(film.problem(&on(599, 840)).unwrap().contains("\"a.mp4\" and \"b.mp4\" begin on the same frame"));
        assert!(film.problem(&on(300, 301)).unwrap().contains("same frame"));
        // Three on one frame are two that never show.
        let three = told(&[("a.mp4", 5., Some(9.)), ("b.mp4", 5.004, Some(9.)), ("c.mp4", 5.008, Some(9.))], 60, 14.);
        assert!(three.problem(&on(400, 401)).unwrap().contains("\"a.mp4\" and \"b.mp4\""));
        assert_eq!(
            told(&[("a.mp4", 15., Some(9.)), ("b.mp4", 15.004, Some(9.)), ("c.mp4", 0., Some(14.))], 60, 14.).crowded(&[true; 840]),
            None,
            "after the song"
        );
    }

    /// A piece that is set to the time of a drop begins on the drop's frame, at every rate and every thousandth of a second.
    #[test]
    fn a_piece_meets_the_drop_that_it_is_set_to() {
        use crate::projection::{EXACT, frame_at};
        for fps in [24, 25, 30, 50, 60] {
            for ms in 0..20_000_usize {
                // As the app sends it, and as a drop set by ear is counted (`drops::placed`, `projection::events_on`).
                let at = piece("a.mp4", ms as f64 / 1000.).frame(fps);
                assert_eq!(at, frame_at(ms * 3, EXACT, fps), "{ms} ms at {fps}");
                assert_eq!(at, (2 * ms * fps + 1000) / 2000, "{ms} ms at {fps}");
            }
        }
    }

    #[test]
    fn a_piece_is_the_same_however_its_path_is_written() {
        assert!(piece(r"C:\Clips\One.mp4", 5.).is(&piece(r"C:\Clips\One.mp4", 5.0004)));
        assert_eq!(piece(r"C:\Clips\One.mp4", 5.).is(&piece("c:/clips/one.MP4", 5.)), cfg!(windows));
        assert!(!piece("a.mp4", 5.).is(&piece("a.mp4", 5.001)) && !piece("a.mp4", 5.).is(&piece("b.mp4", 5.)));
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
        // One that is cut off in the middle: what was read last is not taken for what is missing, there or a moment later, and what
        // it has is still shown.
        film = Footage::open(&dir, &whole(&clip), (64, 48), 60, 9.);
        let about = film.rolls[0].about.as_mut().unwrap();
        about.times.extend((120..200).map(|n| n as f64 / 30.));
        about.seconds = 200. / 30.;
        seen(&mut film, 220);
        for i in [300, 300, 301, 238, 241] {
            if i == 238 {
                assert!((seen(&mut film, i).unwrap() - rising(119)).abs() <= 1);
                continue;
            }
            let why = film.at(i as f64 / 60.).unwrap_err();
            assert!(why.contains("\"clip.mp4\" could not be read at 0:0") && why.contains("Is the file whole?"), "frame {i}: {why}");
            assert!(film.rolls[0].reading.is_none(), "it starts anew after frame {i}");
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

    /// Files that are cut without being made anew, that do not say when some of their frames come, that have two at one moment, a
    /// cover, or no list of their frames: whichever frame is asked for is the one that comes there when the file is read through.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn odd_files_are_shown_right_after_a_jump() {
        let dir = std::env::temp_dir().join(format!("waveform-odd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |more: &[&str], out: &str| {
            let mut cmd = encode::quiet_command("ffmpeg");
            cmd.current_dir(&dir).args(["-v", "error", "-y"]).args(more).arg(out);
            let done = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap();
            assert!(done.status.success(), "{out}: {}", String::from_utf8_lossy(&done.stderr));
        };
        // Frame n is a gray that rises with n, so each one is another.
        let gray = "color=black:s=64x36:r=30:d=4,geq=lum=16+N*1.7:cb=128:cr=128";
        let open = ["-c:v", "libx264", "-crf", "4", "-g", "30", "-bf", "3", "-x264-params", "open-gop=1:scenecut=0", "-pix_fmt", "yuv420p"];
        run(&[&["-f", "lavfi", "-i", gray, "-f", "lavfi", "-i", "sine=d=5"][..], &open].concat(), "base.mp4");
        run(&[&["-f", "lavfi", "-i", gray][..], &open].concat(), "base.ts");
        run(&["-f", "lavfi", "-i", "color=red:s=200x200", "-frames:v", "1"], "cover.png");
        // The file, how it comes to be, and how many frames ffmpeg gives of it.
        let twice = format!("{gray},settb=1/1000,setpts='floor(N/2)*66'");
        // After frame 60 five were left out, as by a recorder that could not keep up.
        let left_out = format!("{gray},settb=1/30,setpts='N+if(gt(N,60),5)'");
        let as_it_is = ["-fps_mode", "passthrough", "-enc_time_base", "1/30"];
        run(&[&["-f", "lavfi", "-i", &left_out][..], &open, &as_it_is].concat(), "left out.mp4");
        // Where nothing is said here, only the number of frames is looked at.
        type Time<'a> = Option<&'a (dyn Fn(usize) -> f64 + Sync)>;
        let even: Time = Some(&|n| n as f64 / 30.);
        let gap: Time = Some(&|n| if n > 60 { n + 5 } else { n } as f64 / 30.);
        let odd: [(&str, &[&str], usize, Time); 11] = [
            ("cut.mp4", &["-ss", "1.5", "-i", "base.mp4", "-c", "copy"], 75, None),
            ("cut.mkv", &["-ss", "1.5", "-i", "base.mp4", "-c", "copy"], 90, None),
            ("cut.ts", &["-ss", "1.5", "-i", "base.ts", "-c", "copy"], 60, None),
            ("twice.mkv", &["-f", "lavfi", "-i", &twice, "-c:v", "ffv1", "-fps_mode", "passthrough", "-enc_time_base", "1/1000"], 120, None),
            ("plain.avi", &["-i", "base.mp4", "-map", "0:v", "-c:v", "mpeg4", "-q:v", "1"], 120, even),
            ("b.avi", &["-i", "base.mp4", "-map", "0:v", "-c:v", "mpeg4", "-bf", "2", "-q:v", "1"], 120, even),
            ("copy.avi", &["-i", "base.mp4", "-map", "0:v", "-c", "copy"], 120, even),
            ("left out.avi", &["-i", "left out.mp4", "-c:v", "mpeg4", "-bf", "2", "-q:v", "1", "-fps_mode", "passthrough"], 120, gap),
            ("left out copy.avi", &["-i", "left out.mp4", "-c", "copy"], 120, gap),
            ("again.ts", &["-i", "base.ts", "-c", "copy"], 120, even),
            // A cover is a video too, of one frame.
            ("cover.mp4", &["-i", "cover.png", "-i", "base.mp4", "-map", "0", "-map", "1:v", "-c", "copy", "-disposition:v:0", "attached_pic"], 120, even),
        ];
        std::thread::scope(|all| {
            for (name, how, frames, comes) in odd {
                let (dir, run) = (&dir, &run);
                all.spawn(move || {
                    run(how, name);
                    let piece = [Piece { file: dir.join(name), at: 0. }];
                    let open = || Footage::open(dir, &piece, (64, 36), 60, 9.);
                    let about = open().rolls[0].about.clone().unwrap();
                    // What ffmpeg gives when it reads the file from one end to the other.
                    let mut cmd = encode::quiet_command("ffmpeg");
                    cmd.args(["-v", "error", "-i"]).arg(&piece[0].file).args(["-map", "0:V:0", "-fps_mode", "passthrough", "-vf"]);
                    let matrix = about.matrix.as_deref().unwrap();
                    cmd.args([&format!("scale=in_color_matrix={matrix}:out_range=pc,format=rgba"), "-f", "rawvideo", "-"]);
                    let raw = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap().stdout;
                    let grays: Vec<i32> = raw.chunks_exact(64 * 36 * 4).map(|frame| i32::from(frame[4 * 500])).collect();
                    assert_eq!((grays.len(), about.times.len()), (frames, frames), "{name}");
                    assert!(grays.windows(2).all(|two| two[0] < two[1]), "{name}: {grays:?}");
                    if let Some(comes) = comes {
                        assert!(about.times.iter().enumerate().all(|(n, t)| (t - comes(n)).abs() < 0.001), "{name}: {:?}", about.times);
                        assert!((about.seconds - comes(frames)).abs() < 0.04 && (about.fps - 30.).abs() < 1.5, "{name}: {}, {}", about.seconds, about.fps);
                    }
                    let n = frames;
                    for wanted in [1, 2, 7, 31, n / 2, n - 3, n - 1, 0, 30, 40] {
                        let mut film = open();
                        // Of two at one moment the later one is shown.
                        let shown = about.times.partition_point(|comes| *comes <= about.times[wanted]) - 1;
                        assert_eq!(film.rolls[0].turn_to(about.times[wanted]).unwrap(), shown, "{name}");
                        let got = i32::from(film.rolls[0].frame[4 * 500]);
                        assert!((got - grays[shown]).abs() <= 1, "{name}: frame {shown} is {got}, not {}", grays[shown]);
                    }
                });
            }
        });
        // The first begins before nought, which the format cannot say: its first pictures have no time at all. The other says nothing.
        run(&["-itsoffset", "-0.2", "-i", "base.mp4", "-map", "0:v", "-c", "copy", "-avoid_negative_ts", "disabled"], "early.mkv");
        run(&["-i", "base.mp4", "-map", "0:v", "-c", "copy", "-bsf:v", "h264_mp4toannexb"], "bare.h264");
        for name in ["early.mkv", "bare.h264"] {
            let why = About::read(&dir.join(name)).unwrap_err();
            assert!(why.contains(&format!("\"{name}\" does not say when each of its pictures comes")), "{why}");
        }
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
