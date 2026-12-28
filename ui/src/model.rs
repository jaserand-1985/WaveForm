//! What the app knows: the engine's `info`, the events of a render, and the run in progress.
//! Everything here comes from the engine as JSON; every field has a default so a missing or new
//! field never takes the window down.

use std::collections::BTreeMap;
use std::time::Instant;

use serde::Deserialize;
use serde_json::Value;
use waveform_engine::footage::Piece;

use crate::sets::{Part, Set};

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Info {
    pub root: String,
    pub songs_dir: String,
    pub output_dir: String,
    pub songs: Vec<Song>,
    pub visuals: Vec<Visual>,
    pub default: String,
    pub quality: String,
    pub qualities: BTreeMap<String, Quality>,
    pub estimate: BTreeMap<String, Estimate>,
    /// Kept as JSON: the app sends the whole object back on every change.
    pub settings: Value,
    pub problems: Vec<String>,
    /// Free bytes on the videos folder's drive (0: not known).
    pub free_bytes: f64,
    /// Settings' badge has an equalizer printed above and below its name (the engine's cover.has_equalizer): a song's
    /// Colors sheet then offers to play it. False from an engine before 0.1.0.60.
    pub badge_has_equalizer: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Song {
    pub title: String,
    pub file: String,
    /// Added from another folder (dropped on the window), not in the songs folder.
    pub added: bool,
    pub done: bool,
    pub video: Option<String>,
    pub look: Option<SavedLook>,
    pub seconds: f64,
    /// The song's drop list by ear, as the engine reads it (null: the finder's). Part of a still's key.
    pub drops: Option<Value>,
    /// The drops of that list that are still the finder's own as it found them (`Kept`, the snapshot kept when its
    /// drops are accepted), as the engine uses them now; none when there are none. Part of a still's key.
    pub kept: Option<Value>,
    /// "timed" (its video shows them), "written" (not timed yet) or none. Part of a still's key.
    pub lyrics: Option<String>,
    /// Its lyrics are not turned off for it (the Lyrics sheet).
    pub lyrics_on: bool,
    /// When its timed lyrics were last written (0: none). Part of a still's key.
    pub lyrics_stamp: f64,
    /// Lines of its timing that are doubted and not left out: a mark on the Lyrics Edit… button.
    pub lyrics_checks: u32,
    /// Its timing by listening is from before doubtful lines were marked: how sure it is, is not known (a mark too).
    pub lyrics_unmarked: bool,
    /// Its own lyrics style (the Lyrics sheet); none: Settings'. Part of a still's key.
    pub lyrics_style: Option<String>,
    /// Its own colours (the Colours sheet, `colors::Own`); none: each look's own. Part of a still's key.
    pub colors: Option<Value>,
    /// The videos that are its picture in the look "Footage" (`engine/src/footage.rs`). Part of a still's key.
    #[serde(deserialize_with = "pieces")]
    pub footage: Vec<Piece>,
}

/// A song's footage as the engine tells it: a file that starts with the song, or a list of pieces, or null.
fn pieces<'de, D: serde::Deserializer<'de>>(told: D) -> Result<Vec<Piece>, D::Error> {
    Value::deserialize(told).map(|kept| waveform_engine::footage::pieces(&kept))
}

/// What a song's footage is, as the engine's `footage` command tells it.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Footage {
    pub title: String,
    #[serde(deserialize_with = "pieces")]
    pub footage: Vec<Piece>,
    /// The same, with what each file is.
    pub pieces: Vec<FootagePiece>,
    /// Seconds of the song in which the look asked about shows footage and there is none: from, to.
    pub missing: Vec<(f64, f64)>,
    /// Why no video can be made with it in that look.
    pub problem: Option<String>,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct FootagePiece {
    /// Its size, frames a second and length; none when it cannot be read.
    pub about: Option<FootageAbout>,
    /// Why it cannot be read.
    pub problem: Option<String>,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct FootageAbout {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub seconds: f64,
}

impl FootageAbout {
    pub fn words(&self) -> String {
        let s = self.seconds.round() as u64;
        format!("{} × {}, {} a second, {}:{:02}", self.width, self.height, (self.fps * 100.0).round() / 100.0, s / 60, s % 60)
    }
}

/// One song's lyrics as the engine's `lyrics` command tells them.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Lyrics {
    /// The timed lines: start in seconds, text.
    pub lines: Vec<(f64, String)>,
    /// "auto" (timed by listening), "hand" (set in the timing editor), "own" (timed lyrics given) or none.
    pub timed: Option<String>,
    /// The written lyrics, and where they are from: "app" (given here) or "song" (the file's tags).
    pub written: Option<String>,
    pub from: Option<String>,
    pub on: bool,
    /// The speech model is downloaded, and how much is left to download when it is not.
    pub model: bool,
    pub to_fetch: f64,
    /// The share of the words the model heard, when they were timed just now.
    pub heard: Option<f64>,
    /// The song's own style (none: Settings'), and Settings' style for every song.
    pub style: Option<String>,
    pub default_style: String,
    /// The song's words in ( ) are left out of its timed lyrics.
    pub skip_parens: bool,
    /// For the timing editor: every line in song order (a line without a time has none), and the written lines when
    /// nothing is timed yet.
    pub timed_lines: Vec<TimedLine>,
    pub written_lines: Vec<String>,
    /// The timing carries its doubts (false: timed by listening before they were marked).
    pub marked: bool,
    /// A timing by hand keeps the one it replaced ("Forget my timing" brings it back).
    pub before: bool,
}

/// One line of a song's lyrics as the timing editor gets it (`stviz.api lyrics` "timed_lines").
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TimedLine {
    /// Its start; none for a line kept without a time.
    pub t0: Option<f64>,
    pub text: String,
    /// Each word's start, when the timing has them (else the engine spreads the words over the line).
    pub words: Vec<f64>,
    /// When the line has been sung, when the timing says.
    pub end: Option<f64>,
    /// Why its time is doubted: "unheard", "odd" or "moved".
    pub check: Option<String>,
    /// Left out of the video (Leave out): too short to read, or sung over another line. It keeps its time.
    pub out: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct SavedLook {
    pub main: String,
    /// The look its drops switch to.
    pub drop: Option<String>,
    pub circle: Option<String>,
    /// The looks of a story's other parts.
    pub parts: BTreeMap<Part, Role>,
}

#[derive(Deserialize, Default, Clone)]
pub struct Role {
    pub look: String,
}

impl SavedLook {
    /// "Ocean, spikes ring, Voltage on drops", or "Ocean": the looks' titles as `info` names them.
    pub fn words(&self, info: &Info) -> String {
        let ring = self.circle.as_deref().map(|c| c.trim_start_matches("circle_").to_string()).filter(|r| !r.is_empty());
        Set { ring, ..self.pictured() }.words(info)
    }

    /// As its pictures are asked for.
    pub fn pictured(&self) -> Set {
        let parts = self.parts.iter().map(|(&part, role)| (part, role.look.clone())).collect();
        Set { drop: self.drop.clone(), parts, ..Set::of(&self.main) }
    }
}

impl Info {
    /// A visual's title ("Default v3" for default_v3); the id when this version does not have it.
    pub fn look_title(&self, id: &str) -> String {
        self.visuals.iter().find(|v| v.id == id).map_or(id.to_string(), |v| v.title.clone())
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Visual {
    pub id: String,
    pub title: String,
    /// default, channel, world or legacy.
    pub kind: String,
    /// A channel look (the emblem in its disc): its colours are the cover's or the channel's, as Settings say.
    pub emblem: bool,
    /// The look spreads the song's cover behind it: a song's own cover fit (the Appearance sheet) shows in it.
    pub backdrop: bool,
    /// The ring styles round the cover this look can have (its scene's "rings"), the first the one its pictures show
    /// unless one is chosen for it (Settings' look.rings, the Look column's Ring row).
    pub rings: Vec<String>,
}

/// What a song's colours start from (`stviz.api colors`): five colours each, "#rrggbb", background to hot accent.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Palettes {
    pub title: String,
    pub cover: Vec<String>,
    pub emblem: Vec<String>,
    pub palettes: BTreeMap<String, Vec<String>>,
    /// The song's own colours as saved, or null.
    pub colors: Option<Value>,
    /// The Oklab lightness of each stop the looks were tested with.
    pub lightness: Vec<f64>,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Quality {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub samples: u32,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Estimate {
    pub mb_per_s: f64,
    pub render_x: f64,
}

/// One song on the drop timeline (`stviz.api timeline`).
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Timeline {
    pub title: String,
    pub seconds: f64,
    /// The latest moment a drop can start: none is drawn in the 2 s after the music ends, and the engine refuses one
    /// there. None from an engine before 0.1.0.60: the end of the song.
    pub last: Option<f64>,
    /// Loudness, 0..1, evenly over the song.
    pub level: Vec<f32>,
    /// [seconds, strength] of the hard hits: a drop is put on one within 0.07 s.
    pub hits: Vec<[f64; 2]>,
    /// What the drop finder finds on its own.
    pub found: Vec<Found>,
    /// The song's list by ear (`73.4`, `\"113.0 soft\"`), or none.
    pub pinned: Option<Vec<Value>>,
    /// The drops of that list that are still the finder's, as it found them (saved with the list when it was accepted).
    pub kept: Option<Vec<Kept>>,
    /// The song file as the engine read it (its size and age): a snapshot saved with the list holds for this file only.
    pub file: Option<String>,
    /// `app` (placed in the app), `config` (config.toml) or none.
    pub source: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Found {
    pub t: f64,
    pub main: bool,
    /// How sure the finder is of it: "strong", or "check" (worth a listen). None from an engine before 0.1.0.60.
    pub confidence: Option<String>,
    /// Why it is worth a listen ("Two possible starts", "Main and soft are close", ...); with "check" only.
    pub reason: Option<String>,
    /// Where it starts and ends, and where the next drop the finder found starts, in the engine's ticks (60 a second;
    /// `t` is the start to the millisecond). None from an engine before 0.1.0.61.
    pub tick: Option<i64>,
    pub end: Option<i64>,
    pub next: Option<i64>,
}

/// A drop of the list that is still the finder's own, as found (docs/AUDIO_TIMING_REVIEW.md 3): `t` its time in the
/// list, its start and end ticks and the start tick of the drop that followed it when it was found. Saved with the
/// list, so that keeping the finder's drops (They're right, Use what the finder found) changes nothing in the picture:
/// the engine starts it on its tick and, while the drop after it is still the same, ends it where the finder did.
#[derive(Deserialize, serde::Serialize, Clone, Copy, PartialEq, Debug, Default)]
pub struct Kept {
    pub t: f64,
    pub tick: i64,
    pub end: i64,
    pub next: Option<i64>,
}

impl Kept {
    /// A found drop as the snapshot keeps it (none from an engine that gives no ticks).
    pub fn of(found: &Found) -> Option<Kept> {
        Some(Kept { t: found.t, tick: found.tick?, end: found.end?, next: found.next })
    }
}

impl Found {
    /// Why the finder is not sure of this drop, when it is not.
    pub fn doubt(&self) -> Option<&str> {
        (self.confidence.as_deref() == Some("check")).then(|| self.reason.as_deref().unwrap_or("Worth a listen"))
    }
}

/// One line of `render`.
#[derive(Deserialize, Debug)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    Plan {
        #[serde(default)]
        songs: Vec<String>,
        #[serde(default)]
        quality: String,
        #[serde(default)]
        need_bytes: f64,
        #[serde(default)]
        output_dir: String,
    },
    Song {
        index: usize,
        of: usize,
        title: String,
    },
    Look {
        index: usize,
        /// The video it is made into: the song's own name, or beside a video there already ("Song (Opal).mp4").
        #[serde(default)]
        out: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        seconds: f64,
    },
    Progress {
        index: usize,
        frame: f64,
        frames: f64,
        #[serde(default)]
        fps: f64,
        #[serde(default)]
        eta_s: f64,
    },
    Done {
        title: String,
        path: String,
        #[serde(default)]
        seconds: f64,
        #[serde(default)]
        flash: f64,
        #[serde(default)]
        flash_over_s: f64,
        /// The graphics card's video was not right and the song was made again on the CPU: why.
        #[serde(default)]
        encoder_note: Option<String>,
    },
    Failed {
        title: String,
        message: String,
    },
    End {
        #[serde(default)]
        rendered: usize,
        #[serde(default)]
        failed: usize,
    },
    Error {
        message: String,
    },
    /// The song's lyrics being timed by listening, before its frames.
    Lyrics {
        index: usize,
        #[serde(default)]
        frac: f64,
    },
    #[serde(other)]
    Other,
}

impl Current {
    /// What a render of it that stops now leaves, once the engine has said which video it is.
    pub fn left(&self) -> Option<Left> {
        let folder = waveform_engine::pieces::Unfinished::place(std::path::Path::new(self.out.as_ref()?));
        let percent = if self.frames > 0.0 { (self.frame / self.frames * 100.0) as u32 } else { 0 };
        Some(Left { folder, percent })
    }
}

/// What a stopped render of a song left: its next render goes on from there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct Left {
    /// The folder with what was made, beside the video it was to be.
    pub folder: std::path::PathBuf,
    pub percent: u32,
}

pub struct Current {
    pub index: usize,
    pub of: usize,
    pub title: String,
    /// None while the engine listens to the song (between `song` and `look`).
    pub look: Option<String>,
    /// The video it is made into, once the engine has said (`look`).
    pub out: Option<String>,
    pub song_seconds: f64,
    pub frame: f64,
    pub frames: f64,
    pub fps: f64,
    pub eta_s: f64,
    pub at: Instant,
    /// How far the timing of its lyrics is, while that runs.
    pub lyrics: Option<f64>,
}

pub struct Finished {
    pub title: String,
    pub path: Option<String>,
    pub seconds: f64,
    pub flash: f64,
    pub flash_over_s: f64,
    pub message: Option<String>,
    /// Said about a video that was made all the same (the graphics card's was not right: made on the CPU).
    pub note: Option<String>,
}

/// A song waiting in the render queue, with everything chosen for it when it was added: the look, what to do if it is
/// made already, the quality and the settings (reactions, title card, ring, fades). Changes made after it was added go
/// to the songs added after them. Its drops are its own anyway (saved per song); the folders are the app's.
#[derive(Clone, Debug, serde::Serialize, Deserialize)]
pub struct Queued {
    pub title: String,
    /// "random" (fits its mood, or the look the song keeps), "default", or a visual id.
    pub look: String,
    /// The look as the queue shows it.
    pub look_words: String,
    pub redo: crate::Redo,
    pub quality: String,
    /// The settings object as it was (stviz.api SETTINGS), without the folders.
    pub settings: Value,
    /// The look its drops switch to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_look: Option<String>,
    /// The looks of the song's other parts, in a story.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<Part, String>,
    /// The colors its set asks for, over the song's own as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<Value>,
    /// With `Redo::Part`: from and to, in seconds of the song.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<[f64; 2]>,
    /// Its render was stopped: how far it got.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<Left>,
}

/// Seconds of picture drawn to make this part of a song again: a little more on either side, to go with the rest.
pub fn part_seconds([from, to]: [f64; 2]) -> f64 {
    to - from + 4.0
}

/// The looks that show a song's own video. The second draws light of its own into the video's sky.
pub fn is_footage(look: &str) -> bool {
    matches!(look, "footage" | "footage_sky")
}

impl Queued {
    /// Whether its video may show the song's footage. Which look a song keeps, and which one a part made again has, only the engine knows.
    pub fn may_show_footage(&self) -> bool {
        let looks = [&self.look].into_iter().chain(&self.drop_look).chain(self.parts.values());
        self.part.is_some() || looks.into_iter().any(|look| is_footage(look) || matches!(look.as_str(), "random" | "default"))
    }

    /// The engine job that makes it.
    pub fn job(&self) -> Value {
        if let Some(part) = self.part {
            // The quality and the look are the video's own.
            return serde_json::json!({"songs": [self.title], "redo": self.redo.word(), "part": part, "settings": self.settings});
        }
        let mut job =
            serde_json::json!({"songs": [self.title], "look": self.look, "redo": self.redo.word(), "quality": self.quality, "settings": self.settings});
        if let Some(drop) = &self.drop_look {
            job["drop_look"] = Value::from(drop.as_str());
        }
        if !self.parts.is_empty() {
            job["parts"] = serde_json::json!(self.parts);
        }
        if let Some(colors) = &self.colors {
            job["colors"] = colors.clone();
        }
        job
    }

    /// What is made of the song, in the list of the queue.
    pub fn words(&self) -> String {
        let mut words = if self.part.is_some() { self.look_words.clone() } else { format!("{} · {}", self.look_words, self.quality) };
        if let Some(left) = self.left.as_ref().filter(|left| left.percent > 0) {
            words += &format!(" · {} % made", left.percent);
        }
        words
    }

    /// Seconds of picture still to be drawn, of a song this long.
    pub fn seconds(&self, song: f64) -> f64 {
        let made = self.left.as_ref().map_or(0.0, |left| f64::from(left.percent) / 100.0);
        self.part.map_or(song, part_seconds) * (1.0 - made)
    }

    /// What its render leaves if it stops now. A part is begun again: it is short.
    pub fn left_by(&self, current: &Current) -> Option<Left> {
        let left = current.left()?;
        Some(if self.part.is_some() { Left { percent: 0, ..left } } else { left })
    }

    /// Takes away what a stopped render of it left.
    pub fn forget(&self) {
        if let Some(left) = &self.left
            && let Err(message) = waveform_engine::pieces::discard(&left.folder)
        {
            crate::engine::log(&format!("an unfinished video could not be removed: {message}"));
        }
    }
}

/// A render, from Render until the queue is empty (or a stop): one engine job per song.
pub struct Run {
    /// The engine job in progress (Msg::Render carries it).
    pub id: u64,
    pub quality: String,
    pub output_dir: String,
    pub current: Option<Current>,
    pub finished: Vec<Finished>,
    pub rendered: usize,
    pub failed: usize,
    /// The whole run is over (the queue went empty, or it was stopped or broke).
    pub ended: bool,
    /// The next song's footage is being saved, and its video starts after that.
    pub waits: bool,
    /// The song it stopped at, because its footage could not be saved: whoever presses Render now has been told of that one.
    pub refused: Option<String>,
    /// The engine said `end` for the job in progress.
    pub job_done: bool,
    pub stopped: bool,
    pub error: Option<String>,
    /// Seconds of music per song, for the time left in the batch.
    pub lengths: BTreeMap<String, f64>,
    pub video_fps: f64,
}

impl Run {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Plan { quality, output_dir, .. } => {
                self.quality = quality;
                self.output_dir = output_dir;
            }
            Event::Song { index, of, title } => {
                let song_seconds = self.lengths.get(&title).copied().unwrap_or(180.0);
                self.current = Some(Current {
                    index,
                    of,
                    title,
                    look: None,
                    out: None,
                    song_seconds,
                    frame: 0.0,
                    frames: 0.0,
                    fps: 0.0,
                    eta_s: 0.0,
                    at: Instant::now(),
                    lyrics: None,
                });
            }
            Event::Look { index, out, text, seconds } => {
                if let Some(current) = self.current.as_mut().filter(|c| c.index == index) {
                    current.look = Some(text);
                    current.out = (!out.is_empty()).then_some(out);
                    current.song_seconds = seconds;
                }
            }
            Event::Progress { index, frame, frames, fps, eta_s } => {
                if let Some(current) = self.current.as_mut().filter(|c| c.index == index) {
                    (current.frame, current.frames, current.fps, current.eta_s, current.at) = (frame, frames, fps, eta_s, Instant::now());
                    current.lyrics = None;
                }
            }
            Event::Lyrics { index, frac } => {
                if let Some(current) = self.current.as_mut().filter(|c| c.index == index) {
                    (current.lyrics, current.at) = (Some(frac), Instant::now());
                }
            }
            Event::Done { title, path, seconds, flash, flash_over_s, encoder_note } => {
                self.finished.push(Finished { title, path: Some(path), seconds, flash, flash_over_s, message: None, note: encoder_note });
                self.rendered += 1;
                self.current = None;
            }
            Event::Failed { title, message } => {
                self.finished.push(Finished { title, path: None, seconds: 0.0, flash: 0.0, flash_over_s: 0.0, message: Some(message), note: None });
                self.failed += 1;
                self.current = None;
            }
            // One job of the queue: its songs were counted as they were done or failed.
            Event::End { .. } => (self.job_done, self.current) = (true, None),
            Event::Error { message } => {
                self.error = Some(message);
            }
            Event::Other => {}
        }
    }

    /// Seconds left for the song in progress and for it and the songs `waiting` after it, once the engine says.
    pub fn time_left(&self, waiting: &[Queued]) -> Option<(f64, f64)> {
        let current = self.current.as_ref()?;
        if current.fps <= 0.0 {
            return None;
        }
        let song = (current.eta_s - current.at.elapsed().as_secs_f64()).max(0.0);
        // The songs after this one, at the speed this one renders, plus the analysis of each.
        let length = |song: &Queued| song.seconds(self.lengths.get(&song.title).copied().unwrap_or(180.0));
        let rest: f64 = waiting.iter().map(|song| length(song) * self.video_fps / current.fps + 15.0).sum();
        Some((song, song + rest))
    }
}

/// "1:52", "1:04:10".
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// "14 min", "2 h 10 min", "under a minute".
pub fn duration_words(seconds: f64) -> String {
    let m = (seconds / 60.0).round() as u64;
    match m {
        0 => "under a minute".into(),
        1..=59 => format!("{m} min"),
        _ if m.is_multiple_of(60) => format!("{} h", m / 60),
        _ => format!("{} h {} min", m / 60, m % 60),
    }
}

/// "1.6 GB", "540 MB".
pub fn size_words(megabytes: f64) -> String {
    if megabytes >= 1000.0 { format!("{:.1} GB", megabytes / 1024.0) } else { format!("{:.0} MB", megabytes.max(1.0)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_lines_parse_and_unknown_ones_do_not_fail() {
        let plan: Event =
            serde_json::from_str(r#"{"event":"plan","songs":["A"],"skipped":0,"quality":"high","need_bytes":1e9,"free_bytes":2,"output_dir":"x"}"#).unwrap();
        assert!(matches!(plan, Event::Plan { ref songs, .. } if songs == &["A"]));
        let other: Event = serde_json::from_str(r#"{"event":"stopped"}"#).unwrap();
        assert!(matches!(other, Event::Other));
        assert!(serde_json::from_str::<Event>(r#"{"no":"event"}"#).is_err());
        let info: Info = serde_json::from_str(r#"{"songs":[{"title":"A","look":{"main":"ocean","circle":"circle_spikes","seed":1}}],"new_key":1}"#).unwrap();
        let mut look = info.songs[0].look.clone().unwrap();
        assert_eq!(look.words(&info), "ocean, spikes ring");
        look.drop = Some("voltage".into());
        assert_eq!(look.words(&info), "ocean, spikes ring, voltage on drops");
    }

    #[test]
    fn a_run_follows_the_events() {
        let mut run = Run {
            id: 1,
            quality: String::new(),
            output_dir: String::new(),
            current: None,
            finished: vec![],
            rendered: 0,
            failed: 0,
            ended: false,
            waits: false,
            refused: None,
            job_done: false,
            stopped: false,
            error: None,
            lengths: [("A".to_string(), 100.0), ("B".to_string(), 200.0)].into(),
            video_fps: 60.0,
        };
        for line in [
            r#"{"event":"plan","songs":["A","B"],"quality":"high","need_bytes":1,"output_dir":"o"}"#,
            r#"{"event":"song","index":1,"of":2,"title":"A"}"#,
            r#"{"event":"look","index":1,"title":"A","text":"ocean","seconds":100}"#,
            r#"{"event":"progress","index":1,"frame":300,"frames":6000,"fps":30,"eta_s":190}"#,
        ] {
            run.apply(serde_json::from_str(line).unwrap());
        }
        let waiting = |part, percent| Queued { title: "B".into(), part, left: Some(Left { folder: "B.part".into(), percent }), ..queued() };
        for (after, seconds) in [(waiting(None, 0), 200.0), (waiting(None, 40), 120.0), (waiting(Some([10.0, 16.0]), 0), 10.0)] {
            let (song, all) = run.time_left(&[after]).unwrap();
            assert!((song - 190.0).abs() < 1.0 && (all - (190.0 + seconds * 60.0 / 30.0 + 15.0)).abs() < 1.0, "{song} {all}");
        }
        run.apply(serde_json::from_str(r#"{"event":"failed","index":1,"title":"A","message":"no"}"#).unwrap());
        run.apply(serde_json::from_str(r#"{"event":"end","rendered":0,"skipped":0,"failed":1,"checks":0,"seconds":1}"#).unwrap());
        assert!(run.job_done && !run.ended && run.failed == 1 && run.finished[0].message.as_deref() == Some("no"));
    }

    fn queued() -> Queued {
        Queued {
            title: "A".into(),
            look: "ocean".into(),
            look_words: "Ocean".into(),
            redo: crate::Redo::New,
            quality: "draft".into(),
            settings: serde_json::json!({"react": {"flash": 0.5}, "title": {"show": "off"}}),
            drop_look: None,
            parts: BTreeMap::new(),
            colors: None,
            part: None,
            left: None,
        }
    }

    #[test]
    fn a_queued_song_keeps_its_own_choices() {
        let queued = queued();
        let settings = queued.settings.clone();
        let job = queued.job();
        assert_eq!(job, serde_json::json!({"songs": ["A"], "look": "ocean", "redo": "new", "quality": "draft", "settings": settings}));
        // Kept across a restart (main.rs Saved.queue).
        let back: Vec<Queued> = serde_json::from_str(&serde_json::to_string(&[&queued]).unwrap()).unwrap();
        assert_eq!(back[0].job(), job);
        let pair = Queued {
            parts: [(Part::Open, "clouds".to_string())].into(),
            drop_look: Some("voltage".into()),
            colors: Some(serde_json::json!({"hue": 40.0})),
            ..queued
        };
        let job = pair.job();
        assert_eq!(job["parts"], serde_json::json!({"open": "clouds"}));
        assert_eq!((&job["drop_look"], &job["colors"]), (&serde_json::json!("voltage"), &serde_json::json!({"hue": 40.0})));
        let back: Queued = serde_json::from_str(&serde_json::to_string(&pair).unwrap()).unwrap();
        assert_eq!(back.job(), job);
        // A part of it again: the look and the quality are its video's.
        let part = Queued { redo: crate::Redo::Part, part: Some([70.0, 80.5]), look_words: "1:10.0 to 1:20.5 again".into(), ..pair };
        assert_eq!(part.job(), serde_json::json!({"songs": ["A"], "redo": "part", "part": [70.0, 80.5], "settings": settings}));
        assert_eq!(part.words(), "1:10.0 to 1:20.5 again");
    }

    #[test]
    fn a_song_that_is_stopped_goes_on_beside_the_new_name() {
        let mut run = Run {
            id: 1,
            quality: String::new(),
            output_dir: r"C:\videos".into(),
            current: None,
            finished: vec![],
            rendered: 0,
            failed: 0,
            ended: false,
            waits: false,
            refused: None,
            job_done: false,
            stopped: false,
            error: None,
            lengths: Default::default(),
            video_fps: 60.0,
        };
        run.apply(serde_json::from_str(r#"{"event":"song","index":1,"of":1,"title":"A"}"#).unwrap());
        let left = |run: &Run| run.current.as_ref().unwrap().left();
        assert_eq!(left(&run), None, "before the engine has said");
        // A.mp4 is there already: the engine makes this one beside it, its look in its name.
        run.apply(serde_json::from_str(r#"{"event":"look","index":1,"title":"A","out":"C:\\videos\\A (Opal).mp4","text":"opal","seconds":100}"#).unwrap());
        let folder = std::path::PathBuf::from(r"C:\videos\A (Opal).part");
        assert_eq!(left(&run), Some(Left { folder: folder.clone(), percent: 0 }));
        run.apply(serde_json::from_str(r#"{"event":"progress","index":1,"frame":2599,"frames":6000}"#).unwrap());
        assert_eq!(left(&run), Some(Left { folder: folder.clone(), percent: 43 }));
        let part = Queued { part: Some([10.0, 16.0]), ..queued() };
        assert_eq!(part.left_by(run.current.as_ref().unwrap()), Some(Left { folder, percent: 0 }));

        // It waits in the queue, across a restart too. Taken out of it, what was made goes.
        let dir = std::env::temp_dir().join(format!("waveform-left-{}", std::process::id()));
        let folder = dir.join("A.part");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("0.mp4"), "x").unwrap();
        let item = Queued { left: Some(Left { folder: folder.clone(), percent: 43 }), ..queued() };
        let back: Queued = serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
        assert_eq!((back.words().as_str(), back.job()), ("Ocean · draft · 43 % made", queued().job()));
        back.forget();
        assert!(!folder.exists());
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn words_for_times_and_sizes() {
        assert_eq!(clock(112.0), "1:52");
        assert_eq!(clock(3850.0), "1:04:10");
        assert_eq!(duration_words(14.0 * 60.0), "14 min");
        assert_eq!(duration_words(130.0 * 60.0), "2 h 10 min");
        assert_eq!(size_words(1640.0), "1.6 GB");
        assert_eq!(size_words(540.0), "540 MB");
    }
}
