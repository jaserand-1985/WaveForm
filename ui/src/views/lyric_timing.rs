//! Timing lyrics by hand: the art director's design, docs/LYRIC_TIMING_PLAN.md. The lyrics are the interface: the
//! song's lines in a list that plays like a lyrics screen, the sung line lit word by word. A line is set by ear (Enter
//! the moment it is sung), trimmed with Earlier and Later, and WaveForm points at the lines it doubts. Tap through
//! times a whole song with the same gesture. Every change is saved a moment later as the song's timing by hand, which
//! WaveForm never times again. The owner: "a nice intuitive interface so that users can time the lyrics themselves".

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, FontId, Key, Layout, Modifiers, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use serde_json::{Value, json};

use crate::App;
use crate::model::Lyrics;
use crate::player::{Player, Sound};
use crate::theme::{self, CAUTION, CYAN, ERROR, HAIRLINE, HAIRLINE_HOVER, HOVER, PRESSED, QUIET, R_CONTROL, R_PANEL, RAISED, TEXT, VIOLET};

/// Heard before a line.
const PRE_ROLL_S: f64 = 2.0;
/// Heard before the line above, in tap through.
const TAP_PRE_ROLL_S: f64 = 3.0;
/// Taken off every Enter: the key, the frame and the sound card are that late together (late is worse than early).
const TAP_LEAD_S: f64 = 0.06;
const NUDGE_S: f64 = 0.1;
const NUDGE_BIG_S: f64 = 0.5;
const SAVE_AFTER_S: f64 = 1.0;
/// A line starts at least this long after the line above.
const AFTER_S: f64 = 0.05;
/// A line's end (Ends now) is at least this long after its start.
const MIN_SUNG_S: f64 = 0.3;
/// Earlier and Later play the line again this long after the last press.
const REPLAY_AFTER_S: f64 = 0.35;
/// A stretch with no singing this long gets its own row in the list.
const MUSIC_S: f64 = 6.0;
const UNDO_STEPS: usize = 100;
const ROW_H: f32 = 34.0;
/// In the name of the file a whole song is cut to.
const WHOLE: &str = "-whole-";
const MUSIC_ROW_H: f32 = 22.0;
/// The width of They're right, at the right end of the row over the lines; and of It's right, left of the marks' count.
const KEEP_W: f32 = 104.0;
const RIGHT_W: f32 = 100.0;

/// Why a line's time is doubted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Unheard,
    Odd,
    Moved,
}

impl Check {
    fn from_name(name: &str) -> Option<Check> {
        match name {
            "unheard" => Some(Check::Unheard),
            "odd" => Some(Check::Odd),
            "moved" => Some(Check::Moved),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Check::Unheard => "unheard",
            Check::Odd => "odd",
            Check::Moved => "moved",
        }
    }

    fn words(self) -> &'static str {
        match self {
            Check::Unheard => "not heard clearly",
            Check::Odd => "timing looks odd",
            Check::Moved => "moved: check it",
        }
    }

    fn why(self) -> &'static str {
        match self {
            Check::Unheard => "WaveForm did not hear this line clearly: its time may be off",
            Check::Odd => "Sung too fast or too slow to be right, or on top of the line above",
            Check::Moved => "A line set above it pushed it later",
        }
    }
}

/// One line: its start (none: not timed yet), its words' starts (when known), when it has been sung, a doubt, and
/// whether it is left out of the video (it keeps its time, and comes back with Put back).
#[derive(Clone, PartialEq, Debug)]
struct Line {
    t0: Option<f64>,
    text: String,
    words: Vec<f64>,
    end: Option<f64>,
    check: Option<Check>,
    out: bool,
}

impl Line {
    /// Moves the line and everything timed in it.
    fn shift(&mut self, dt: f64) {
        if let Some(t) = self.t0.as_mut() {
            *t += dt;
        }
        for w in &mut self.words {
            *w += dt;
        }
        if let Some(e) = self.end.as_mut() {
            *e += dt;
        }
    }

    /// When it has been sung: its end, else about 0.42 s a word and 0.6 s more.
    fn sung_end(&self) -> Option<f64> {
        let t = self.t0?;
        Some(self.end.filter(|e| *e > t).unwrap_or(t + 0.42 * self.text.split_whitespace().count() as f64 + 0.6))
    }

    fn json(&self) -> Value {
        json!({"t0": self.t0, "text": self.text, "words": self.words, "end": self.end, "check": self.check.map(Check::name), "out": self.out})
    }

    /// A line as `json` wrote it (a timing kept on disk because it could not be saved).
    fn from_json(v: &Value) -> Option<Line> {
        Some(Line {
            t0: v.get("t0").and_then(Value::as_f64),
            text: v.get("text")?.as_str()?.to_string(),
            words: v.get("words").and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().filter_map(Value::as_f64).collect()),
            end: v.get("end").and_then(Value::as_f64),
            check: v.get("check").and_then(Value::as_str).and_then(Check::from_name),
            out: v.get("out").and_then(Value::as_bool).unwrap_or(false),
        })
    }
}

/// What kept a start from going where it was asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop {
    /// The line above (a line starts at least 0.05 s after it).
    Above,
    /// The song's end (with Alt: the last line after it would pass the end).
    End,
}

/// What `set_start` did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Set {
    /// The lines changed. Not when the line could not move at all: it then keeps its doubt and its word times.
    changed: bool,
    stop: Option<Stop>,
}

/// Sets line `i` to start at `t` (the plan's section 6). It cannot go before the line above (+0.05 s) nor past the
/// song's end; its words and end move with it, or go when they were guesses; its doubt goes. Lines after it that it
/// would now start on top of move to where the line before them has been sung, and are marked "moved". With
/// `all_after`, every line after it moves as far as it did instead (as far as the song's end lets the last of them).
fn set_start(lines: &mut [Line], i: usize, t: f64, all_after: bool, song_end: f64) -> Set {
    let above = lines[..i].iter().rev().find_map(|l| l.t0);
    let lo = above.map_or(0.0, |p| p + AFTER_S);
    let mut hi = (song_end - 0.1).max(lo);
    let old = lines[i].t0;
    if all_after
        && let Some(o) = old
        && let Some(last) = lines[i + 1..].iter().filter_map(|l| l.t0).reduce(f64::max)
    {
        hi = hi.min(o + (song_end - 0.1 - last).max(0.0)).max(lo);
    }
    let stop = if above.is_some() && t < lo - 1e-9 {
        Some(Stop::Above)
    } else if t > hi + 1e-9 {
        Some(Stop::End)
    } else {
        None
    };
    // A line that starts with the one above (a timing by listening can place two so) is not moved later when it is
    // asked to go earlier: it stays.
    let t = match old {
        Some(o) if o < lo && t < o => o,
        _ => t.clamp(lo, hi),
    };
    if old.is_some_and(|o| (o - t).abs() < 1e-9) {
        return Set { changed: false, stop };
    }
    let line = &mut lines[i];
    match old {
        Some(o) if !matches!(line.check, Some(Check::Unheard | Check::Odd)) => line.shift(t - o),
        _ => {
            line.t0 = Some(t);
            line.words.clear();
            line.end = None;
        }
    }
    line.check = None;
    if all_after {
        if let Some(o) = old {
            for l in &mut lines[i + 1..] {
                l.shift(t - o);
            }
        }
        return Set { changed: true, stop };
    }
    let mut prev = i;
    for j in i + 1..lines.len() {
        let Some(tj) = lines[j].t0 else { continue };
        let p = lines[prev].t0.unwrap_or(t);
        if tj >= p + AFTER_S - 1e-9 {
            break;
        }
        let to = lines[prev].sung_end().unwrap_or(p).max(p + AFTER_S);
        lines[j].shift(to - tj);
        lines[j].check = Some(Check::Moved);
        prev = j;
    }
    Set { changed: true, stop }
}

/// Word starts spread over `t0..t1` by length, as the video spreads a line's words when they have no times of their
/// own (lyrics._estimate): a long word takes longer to sing.
fn spread_words(text: &str, t0: f64, t1: f64) -> Vec<f64> {
    let weights: Vec<f64> = text.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '_').count() as f64 + 1.5).collect();
    let total = weights.iter().sum::<f64>().max(1e-9);
    let mut t = t0;
    weights
        .iter()
        .map(|w| {
            let start = t;
            t += (t1 - t0) * w / total;
            start
        })
        .collect()
}

/// Ends now: line `i` has been sung at `t`, so the video keeps it on screen until then (and 1.5 s more when the next
/// line is more than 4 s away). Kept at least MIN_SUNG_S after its start and not past the next line the video shows.
/// The end is only kept with a time for every word (timing.hand_lrc, lyrics.parse_lrc): a line without them, or with
/// words that would start after the end, gets them spread over it. Its mark goes, as when its start is set by hand.
/// Returns whether it changed.
fn set_end(lines: &mut [Line], i: usize, t: f64) -> bool {
    let Some(t0) = lines.get(i).and_then(|l| l.t0) else { return false };
    let next = lines[i + 1..].iter().filter(|l| !l.out).find_map(|l| l.t0);
    let lo = t0 + MIN_SUNG_S;
    let t = next.map_or(t, |n| t.min(n)).max(lo);
    if next.is_some_and(|n| n < lo) {
        return false; // the next line starts on top of it: no room for an end
    }
    let line = &mut lines[i];
    let n = line.text.split_whitespace().count();
    if line.words.len() != n || line.words.last().is_some_and(|w| *w >= t) {
        line.words = spread_words(&line.text, t0, t);
    }
    let changed = line.end.is_none_or(|e| (e - t).abs() > 1e-9) || line.check.is_some();
    line.end = Some(t);
    line.check = None;
    changed
}

/// The line being sung at `now`: the last one started, until the next starts, or until 1.5 s after it has been sung
/// when the next is more than 4 s after that (as the video clears the screen). Lines left out are not in the video.
fn lit(lines: &[Line], now: f64) -> Option<usize> {
    let i = lines.iter().rposition(|l| !l.out && l.t0.is_some_and(|t| t <= now))?;
    let sung = lines[i].sung_end()?;
    let next = lines[i + 1..].iter().filter(|l| !l.out).find_map(|l| l.t0);
    if next.is_none_or(|n| n - sung > 4.0) && now > sung + 1.5 {
        return None;
    }
    Some(i)
}

/// Where a line's small bar on the song bar ends: when it has been sung, and 0.4 s before the next line the video
/// shows. A line left out does not stop it: the line before runs on over it, as in the video.
fn bar_end(lines: &[Line], i: usize) -> Option<f64> {
    let t0 = lines[i].t0?;
    let next = lines[i + 1..].iter().filter(|m| !m.out).find_map(|m| m.t0);
    Some(lines[i].sung_end().unwrap_or(t0).min(next.map_or(f64::INFINITY, |n| n - 0.4)).max(t0))
}

/// Where a line is played from: 2 s before it. A doubted line may be far off: from the line above (2 to 10 s before
/// it). A line without a time: 2 s before the timed line above it.
fn play_point(lines: &[Line], i: usize) -> f64 {
    let above = lines[..i].iter().rev().find_map(|l| l.t0);
    let p = match lines[i].t0 {
        Some(t) if lines[i].check.is_some() => above.unwrap_or(t - PRE_ROLL_S).clamp(t - 10.0, t - PRE_ROLL_S),
        Some(t) => t - PRE_ROLL_S,
        None => above.map_or(0.0, |a| a - PRE_ROLL_S),
    };
    p.max(0.0)
}

/// Tap through plays from 3 s before the timed line above the one to tap (from the start when there is none).
fn tap_point(lines: &[Line], i: usize) -> f64 {
    lines[..i].iter().rev().find_map(|l| l.t0).map_or(0.0, |t| (t - TAP_PRE_ROLL_S).max(0.0))
}

/// The next doubted line after `from`, round to the top (not one left out: its time does not show).
fn next_check(lines: &[Line], from: usize) -> Option<usize> {
    let n = lines.len();
    (1..=n).map(|k| (from + k) % n).find(|&j| lines[j].check.is_some() && !lines[j].out)
}

/// The first line from `i` on that is in the video: Tap through skips the lines left out.
fn next_shown(lines: &[Line], i: usize) -> Option<usize> {
    (i..lines.len()).find(|&j| !lines[j].out)
}

/// The singing-free stretch between line `i` and the next, when both have a time and it is long enough for a row.
fn music_after(lines: &[Line], i: usize) -> Option<f64> {
    let (a, b) = (lines.get(i)?, lines.get(i + 1)?);
    let gap = b.t0? - a.sung_end()?;
    (gap >= MUSIC_S).then_some(gap)
}

/// 1:04.52: hundredths, cut, not rounded.
fn clock(t: f64) -> String {
    let cs = (t.max(0.0) * 100.0 + 1e-6).floor() as u64;
    format!("{}:{:02}.{:02}", cs / 6000, (cs / 100) % 60, cs % 100)
}

/// At most `n` characters of `s`.
fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn length(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Tap through, under way: the lines before each tap, for Back a line.
struct Tap {
    taps: Vec<(usize, Vec<Line>)>,
}

#[derive(Default)]
enum Audio {
    #[default]
    None,
    /// The whole song asked of the engine, as a WAV file, and when.
    Asked(PathBuf, Instant),
    /// Read into memory off the window's thread, with its loudness.
    Reading(Receiver<Result<(Sound, Vec<f32>), String>>),
    Ready(Player),
    Failed(String),
}

#[derive(Default)]
pub struct Editor {
    /// The editor shows (in the Lyrics sheet's place).
    pub open: bool,
    /// The song whose lines it holds: they are the truth while it shows them.
    song: Option<String>,
    lines: Vec<Line>,
    /// Each line's start when the editor took the song: a time that differs is shown cyan.
    opened: Vec<Option<f64>>,
    selected: usize,
    history: Vec<Vec<Line>>,
    /// What Undo took back, for Redo (Ctrl+Y, Ctrl+Shift+Z); a new change empties it.
    future: Vec<Vec<Line>>,
    tap: Option<Tap>,
    audio: Audio,
    /// The song the sound is of.
    audio_song: Option<String>,
    level: Vec<f32>,
    /// A drag on the song bar: the time under the pointer.
    scrub: Option<f64>,
    /// Earlier or Later pressed: when last, and whether the song was paused before.
    replay: Option<(Instant, bool)>,
    pause_at: Option<f64>,
    /// The list was scrolled by hand: it stops following for 3 s.
    hand_scrolled: Option<Instant>,
    /// Scroll the selected line to the middle (a key, a button); the line being sung (it changed while playing).
    reveal: bool,
    follow_lit: bool,
    last_lit: Option<usize>,
    /// A start was kept from where it was asked (line, why), since when: "It cannot start before the line above."
    stopped_note: Option<(Instant, usize, Stop)>,
    dirty: Option<Instant>,
    in_flight: usize,
    save_error: Option<String>,
    saved_any: bool,
    /// The lines as the editor took them, and as last sent to be saved: a change that comes back to them (Earlier then
    /// Later, Undo) is no timing by hand.
    taken: Vec<Line>,
    sent: Vec<Line>,
    /// The timing the editor took was already one by hand. When it was not (by listening, an LRC given, none), lines
    /// that come back to it after a save bring it back (`forget_timing`) instead of freezing it as a timing by hand.
    taken_hand: bool,
    /// Timings by hand of other songs, not saved yet when the editor took another song (a save failed, or was still on
    /// its way): kept until one is saved, and taken again with their song.
    unsaved: Vec<Unsaved>,
    /// Where a timing that could not be saved is kept on disk until it is (the app's data folder; none in tests unless
    /// set): a crash or a shutdown then costs nothing, and WaveForm sends it again when it starts.
    pub unsaved_dir: Option<PathBuf>,
    /// A development aid for screenshots: the song shown as playing at this second, without sound.
    fake_at: Option<f64>,
}

/// What a save sends.
enum Save {
    /// The lines, as the song's timing by hand.
    Lines(Value),
    /// The lines came back to the timing the editor took, which was not one by hand: that one comes back.
    Forget,
}

/// A timing by hand put aside unsaved (`Editor::unsaved`).
struct Unsaved {
    song: String,
    lines: Vec<Line>,
    taken: Vec<Line>,
    taken_hand: bool,
    /// Saves of it still on their way, and the last one's error.
    in_flight: usize,
    error: Option<String>,
}

impl Editor {
    /// Another song comes: lines that are not saved yet (a save failed, or is on its way) are put aside under their
    /// song, then the editor lets go of them. A timing set by hand is the one thing WaveForm cannot make again.
    pub fn put_aside(&mut self) {
        if let Some(song) = self.song.clone()
            && self.edited()
            && (self.save_error.is_some() || self.in_flight > 0 || self.dirty.is_some())
        {
            if let Some(error) = &self.save_error {
                self.keep_on_disk(&song, &self.lines, &self.taken, self.taken_hand, error); // as it is now
            }
            self.unsaved.retain(|u| u.song != song);
            self.unsaved.push(Unsaved {
                song,
                lines: self.lines.clone(),
                taken: self.taken.clone(),
                taken_hand: self.taken_hand,
                in_flight: self.in_flight,
                error: self.save_error.clone(),
            });
        }
        self.clear();
    }

    /// The file a timing not saved is kept in, under its song.
    fn unsaved_file(dir: &std::path::Path, song: &str) -> PathBuf {
        dir.join(format!("{:016x}.json", crate::cache::fnv(song)))
    }

    /// A timing that could not be saved, kept on disk under its song until a save gets through. Only that song's file
    /// is touched: another WaveForm (a second window, a screenshot run) keeps its own.
    fn keep_on_disk(&self, song: &str, lines: &[Line], taken: &[Line], taken_hand: bool, error: &str) {
        let Some(dir) = &self.unsaved_dir else { return };
        let _ = std::fs::create_dir_all(dir);
        let body = json!({
            "song": song,
            "lines": lines.iter().map(Line::json).collect::<Vec<_>>(),
            "taken": taken.iter().map(Line::json).collect::<Vec<_>>(),
            "taken_hand": taken_hand,
            "error": error,
        });
        let path = Self::unsaved_file(dir, song);
        let part = path.with_extension("json.part");
        if std::fs::write(&part, body.to_string()).is_ok() {
            let _ = std::fs::rename(&part, &path);
        }
    }

    /// The song's timing got through, or was given up: its copy on disk goes.
    fn drop_from_disk(&self, song: &str) {
        if let Some(dir) = &self.unsaved_dir {
            let _ = std::fs::remove_file(Self::unsaved_file(dir, song));
        }
    }

    /// At start: the timings a crash, a shutdown or a close left unsaved come back, put aside under their songs.
    pub fn load_unsaved(&mut self) {
        let Some(dir) = &self.unsaved_dir else { return };
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let lines_of = |v: &Value, k: &str| -> Vec<Line> { v.get(k).and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().filter_map(Line::from_json).collect()) };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let (Some(song), lines) = (v.get("song").and_then(Value::as_str).map(str::to_string), lines_of(&v, "lines")) else { continue };
            if lines.is_empty() || self.unsaved.iter().any(|u| u.song == song) {
                continue;
            }
            let error = v.get("error").and_then(Value::as_str).unwrap_or("it was not saved before WaveForm closed").to_string();
            self.unsaved.push(Unsaved {
                song,
                lines,
                taken: lines_of(&v, "taken"),
                taken_hand: v.get("taken_hand").and_then(Value::as_bool).unwrap_or(false),
                in_flight: 0,
                error: Some(error),
            });
        }
    }

    /// The timings by hand that could not be saved (song, why), this one's first.
    pub fn not_saved(&self) -> Vec<(String, String)> {
        let own = self.song.clone().zip(self.save_error.clone());
        own.into_iter().chain(self.unsaved.iter().filter_map(|u| Some((u.song.clone(), u.error.clone()?)))).collect()
    }

    /// The song list is in: timings kept for songs that are not in it (renamed, removed) are not shown nor sent. Their
    /// files stay, and come back with their song.
    pub fn only_listed(&mut self, titles: &[&str]) {
        self.unsaved.retain(|u| titles.contains(&u.song.as_str()));
    }

    /// The song's timing by hand is given up (Forget my timing): nothing of it is kept aside.
    pub fn forget(&mut self, song: &str) {
        self.unsaved.retain(|u| u.song != song);
        self.clear();
        self.drop_from_disk(song);
    }

    /// Lets go of the song's lines (another song comes, or they changed from the sheet). Answers to saves still on
    /// their way are then the sheet's.
    pub fn clear(&mut self) {
        self.song = None;
        self.lines.clear();
        self.opened.clear();
        self.taken.clear();
        self.sent.clear();
        self.history.clear();
        self.future.clear();
        self.tap = None;
        (self.dirty, self.in_flight, self.save_error) = (None, 0, None);
    }

    fn take(&mut self, song: &str, state: &Lyrics) {
        let lines: Vec<Line> = if !state.timed_lines.is_empty() {
            state
                .timed_lines
                .iter()
                .map(|l| Line {
                    t0: l.t0,
                    text: l.text.clone(),
                    words: l.words.clone(),
                    end: l.end,
                    check: l.check.as_deref().and_then(Check::from_name),
                    out: l.out,
                })
                .collect()
        } else {
            state.written_lines.iter().map(|t| Line { t0: None, text: t.clone(), words: Vec::new(), end: None, check: None, out: false }).collect()
        };
        self.song = Some(song.to_string());
        self.opened = lines.iter().map(|l| l.t0).collect();
        (self.taken, self.sent) = (lines.clone(), lines.clone());
        self.taken_hand = state.timed.as_deref() == Some("hand");
        self.lines = lines;
        self.selected = 0;
        self.history.clear();
        self.future.clear();
        self.tap = None;
        (self.dirty, self.save_error, self.saved_any, self.stopped_note) = (None, None, false, None);
        self.reveal = true;
        // Its timing by hand put aside unsaved comes back, and is saved again a moment later.
        if let Some(k) = self.unsaved.iter().position(|u| u.song == song) {
            let u = self.unsaved.remove(k);
            (self.lines, self.taken, self.sent, self.taken_hand) = (u.lines, u.taken.clone(), u.taken, u.taken_hand);
            (self.in_flight, self.save_error, self.dirty) = (u.in_flight, u.error, Some(Instant::now()));
        }
    }

    fn player(&mut self) -> Option<&mut Player> {
        match &mut self.audio {
            Audio::Ready(p) => Some(p),
            _ => None,
        }
    }

    fn playing(&self) -> bool {
        self.fake_at.is_some() || matches!(&self.audio, Audio::Ready(p) if p.playing())
    }

    /// The playhead: where the sound is, or where it stopped.
    fn now(&self) -> Option<f64> {
        if let Some(t) = self.fake_at.or(self.scrub) {
            return Some(t);
        }
        match &self.audio {
            Audio::Ready(p) => Some(p.position()),
            _ => None,
        }
    }

    fn seconds(&self, fallback: f64) -> f64 {
        match &self.audio {
            Audio::Ready(p) => p.seconds(),
            _ => fallback,
        }
    }

    fn play(&mut self, t: f64) {
        self.pause_at = None;
        self.fake_at = None;
        if let Audio::Ready(p) = &mut self.audio
            && let Err(e) = p.play_from(t)
        {
            self.audio = Audio::Failed(e);
        }
    }

    fn pause(&mut self) {
        self.pause_at = None;
        self.replay = None;
        self.fake_at = None;
        if let Some(p) = self.player() {
            p.pause();
        }
    }

    fn remember(&mut self) {
        self.future.clear(); // a new change: what Undo took back is gone for good
        self.history.push(self.lines.clone());
        if self.history.len() > UNDO_STEPS {
            self.history.remove(0);
        }
    }

    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
    }

    /// After Undo or Redo: the first line that changed is selected and scrolled to, and the lines are saved.
    fn show_change(&mut self, first: Option<usize>) {
        self.selected = first.unwrap_or(self.selected).min(self.lines.len().saturating_sub(1));
        self.reveal = first.is_some();
        self.hand_scrolled = None;
        self.changed();
    }

    /// The lines differ from how the editor took them.
    fn edited(&self) -> bool {
        self.lines != self.taken
    }

    /// What to save now, if the lines differ from those last sent (a save that failed is sent again). Lines that came
    /// back to a timing the editor took that was not by hand (Undo, Earlier then Later) bring that timing back rather
    /// than freeze it as a timing by hand: WaveForm then times the song again when its listening improves.
    fn take_save(&mut self) -> Option<Save> {
        let retry = self.save_error.is_some() && self.in_flight == 0;
        if self.dirty.take().is_none() && !retry {
            return None;
        }
        if self.lines.is_empty() || (self.lines == self.sent && !retry) {
            return None;
        }
        self.sent = self.lines.clone();
        if !self.taken_hand && self.lines == self.taken {
            return Some(Save::Forget);
        }
        Some(Save::Lines(Value::Array(self.lines.iter().map(Line::json).collect())))
    }

    /// They're right: the lines as they are become the song's timing by hand, sent though nothing changed. A timing by
    /// listening from before doubtful lines were marked has none to set right, so checking it by ear saved nothing: the
    /// Look column kept its mark, and a render timed the song again.
    fn keep_as_checked(&mut self) {
        self.taken_hand = true;
        self.sent.clear();
        self.changed();
    }

    fn to_check(&self) -> usize {
        self.lines.iter().filter(|l| l.check.is_some() && !l.out).count()
    }

    fn timed(&self) -> usize {
        self.lines.iter().filter(|l| l.t0.is_some()).count()
    }

    fn sound_ready(&self) -> bool {
        matches!(self.audio, Audio::Ready(_)) || self.fake_at.is_some()
    }

    /// Sets the selected line's start, with a note when it could not go where it was asked. Returns whether the lines
    /// changed.
    fn set_selected(&mut self, t: f64, all_after: bool, song_end: f64) -> bool {
        let i = self.selected;
        let set = set_start(&mut self.lines, i, t, all_after, song_end);
        if let Some(stop) = set.stop {
            self.stopped_note = Some((Instant::now(), i, stop));
        }
        if set.changed {
            self.changed();
        }
        set.changed
    }

    /// The note for a start kept from where it was asked, for its 3 s.
    fn stop_words(&self) -> Option<String> {
        let (_, i, stop) = self.stopped_note?;
        Some(match (self.tap.is_some(), stop) {
            (false, Stop::Above) => "It cannot start before the line above.".to_string(),
            (false, Stop::End) => "It cannot start after the song's end.".to_string(),
            (true, Stop::Above) => format!("Line {} cannot start before the line above: it starts just after it.", i + 1),
            (true, Stop::End) => format!("Line {} cannot start after the song's end.", i + 1),
        })
    }
}

impl App {
    fn song_seconds(&self, song: &str) -> f64 {
        self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == song)).map_or(180.0, |s| s.seconds)
    }

    /// Opens the editor on the song in the sheet, with line `at` selected (else the first to check, else the first).
    pub fn open_lyric_editor(&mut self, at: Option<usize>) {
        let (Some(song), Some(state)) = (self.lyrics.song.clone(), self.lyrics.state.clone()) else { return };
        let e = &mut self.lyrics.editor;
        if e.song.as_deref() != Some(song.as_str()) || e.lines.is_empty() {
            e.take(&song, &state);
        }
        e.open = true;
        // A visit: the times it changes show cyan, and "Saved" once it has saved.
        e.opened = e.lines.iter().map(|l| l.t0).collect();
        e.saved_any = false;
        e.selected = at.or_else(|| next_check(&e.lines, e.lines.len().saturating_sub(1))).unwrap_or(0).min(e.lines.len().saturating_sub(1));
        e.reveal = true;
        e.hand_scrolled = None;
        let point = if e.lines.is_empty() { 0.0 } else { play_point(&e.lines, e.selected) };
        if let Some(p) = e.player() {
            p.set_position(point);
        }
        self.fetch_lyric_sound(&song);
    }

    /// The whole song, once, from the engine (a WAV file it cuts), read into memory.
    fn fetch_lyric_sound(&mut self, song: &str) {
        let e = &mut self.lyrics.editor;
        if e.audio_song.as_deref() == Some(song) && !matches!(e.audio, Audio::None | Audio::Failed(_)) {
            return;
        }
        e.audio = Audio::None;
        e.level.clear();
        e.audio_song = Some(song.to_string());
        let Some(engine) = &self.engine else {
            e.audio = Audio::Failed("the engine is not running".into());
            return;
        };
        let key: String = song.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        // Each ask its own file: a song chosen again while its first cut is still coming is not written over meanwhile.
        static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let out = crate::cache::data_dir().join("audio").join(format!("{key}{WHOLE}{}-{n}.wav", std::process::id()));
        e.audio = Audio::Asked(out.clone(), Instant::now());
        engine.audio(song, 0.0, 1800.0, &out); // the engine cuts what there is, up to 30 minutes
    }

    /// Returns true when the clip was the editor's.
    pub fn lyric_audio_arrived(&mut self, asked: &PathBuf, result: &Result<(PathBuf, f64), String>, ctx: &egui::Context) -> bool {
        let e = &mut self.lyrics.editor;
        if !matches!(&e.audio, Audio::Asked(out, _) if out == asked) {
            // A whole song cut for a song no longer shown (another was chosen, the sheet closed): tens of MB, gone.
            if asked.file_name().is_some_and(|n| n.to_string_lossy().contains(WHOLE)) {
                if let Ok((path, _)) = result {
                    let _ = std::fs::remove_file(path);
                }
                return true;
            }
            return false;
        }
        match result {
            Ok((path, _)) => {
                let (tx, rx) = channel();
                let (path, ctx) = (path.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let read = Sound::read_wav(&path).map(|s| {
                        let level = s.level(2400);
                        (s, level)
                    });
                    let _ = std::fs::remove_file(&path);
                    let _ = tx.send(read);
                    ctx.request_repaint();
                });
                e.audio = Audio::Reading(rx);
            }
            Err(message) => e.audio = Audio::Failed(message.clone()),
        }
        true
    }

    /// The engine has answered with the song's lyrics (the sheet's own requests): a song chosen in the editor's song
    /// picker comes in; for the song the editor holds, its own lines stay the truth while it shows.
    pub fn lyric_lines_arrived(&mut self, song: &str) {
        let Some(state) = self.lyrics.state.clone() else { return };
        let e = &mut self.lyrics.editor;
        if e.song.as_deref() != Some(song) {
            if e.open {
                e.take(song, &state);
                let point = if e.lines.is_empty() { 0.0 } else { play_point(&e.lines, 0) };
                self.fetch_lyric_sound(song);
                if let Some(p) = self.lyrics.editor.player() {
                    p.set_position(point);
                }
            }
        } else if e.dirty.is_none() && e.in_flight == 0 && e.save_error.is_none() {
            if !e.open {
                // Changed from the sheet (timed again, read again): taken afresh next time. A timing that could not be
                // saved stays; new words given forget it first (`forget`).
                e.song = None;
            } else if !e.edited() {
                // Open, nothing changed in it yet, and the song's lines changed meanwhile (read again after a render
                // timed it): the new ones are the truth.
                let selected = e.selected;
                let mut fresh = Editor::default();
                fresh.take(song, &state);
                if fresh.lines != e.taken {
                    e.take(song, &state);
                    e.selected = selected.min(e.lines.len().saturating_sub(1));
                }
            }
        }
    }

    /// The answer to one of the editor's saves.
    pub fn lyric_timing_saved(&mut self, song: String, result: Result<Box<Lyrics>, String>) {
        let e = &mut self.lyrics.editor;
        let held = e.song.as_deref() == Some(song.as_str());
        if held {
            e.in_flight = e.in_flight.saturating_sub(1);
            match &result {
                Ok(_) => {
                    (e.save_error, e.saved_any) = (None, true);
                    e.drop_from_disk(&song);
                }
                Err(message) => {
                    e.save_error = Some(message.clone());
                    e.keep_on_disk(&song, &e.lines, &e.taken, e.taken_hand, message); // a crash then costs nothing
                }
            }
        } else if let Some(k) = e.unsaved.iter().position(|u| u.song == song) {
            let u = &mut e.unsaved[k];
            u.in_flight = u.in_flight.saturating_sub(1);
            u.error = result.as_ref().err().cloned();
            if u.in_flight == 0 && u.error.is_none() {
                e.unsaved.remove(k); // saved after all
                e.drop_from_disk(&song);
            } else if let Some(error) = e.unsaved[k].error.clone() {
                let u = &e.unsaved[k];
                e.keep_on_disk(&song, &u.lines, &u.taken, u.taken_hand, &error);
            }
        } else if let Err(message) = &result {
            self.lyrics.error = Some(format!("{song}: the timing was not saved. {message}"));
        }
        if let Ok(state) = result {
            if self.lyrics.song.as_deref() == Some(song.as_str()) {
                self.lyrics.state = Some(*state);
            }
            // The song list and the stills follow; the editor still open on the song does this when it is left.
            if !(held && self.lyrics.editor.open) {
                self.refresh();
            }
        }
    }

    /// The engine was replaced (Try again on the problems screen): a sound it was cutting never comes. Asked again.
    pub(crate) fn lyric_engine_restarted(&mut self) {
        let e = &mut self.lyrics.editor;
        if !matches!(e.audio, Audio::Asked(..)) {
            return;
        }
        e.audio = Audio::None;
        let song = e.audio_song.clone().filter(|_| e.open);
        if let Some(song) = song {
            self.fetch_lyric_sound(&song);
        }
    }

    /// Before the app closes: the timings put aside unsaved are sent once more.
    pub fn save_lyric_timings_aside(&mut self) {
        let Some(engine) = &self.engine else { return };
        for u in self.lyrics.editor.unsaved.iter_mut().filter(|u| u.in_flight == 0) {
            u.in_flight += 1;
            engine.save_lyric_timing(&u.song, Value::Array(u.lines.iter().map(Line::json).collect()));
        }
    }

    pub fn stop_lyric_playing(&mut self) {
        let e = &mut self.lyrics.editor;
        e.pause();
        e.scrub = None;
        if let Some(tap) = e.tap.take()
            && tap.taps.is_empty()
            && e.history.last() == Some(&e.lines)
        {
            e.history.pop(); // a tap through that tapped nothing leaves nothing to undo
        }
    }

    /// The sound goes with the sheet (a whole song in memory).
    pub fn drop_lyric_sound(&mut self) {
        let e = &mut self.lyrics.editor;
        e.audio = Audio::None;
        e.audio_song = None;
        e.level.clear();
        e.open = false;
    }

    /// Done, or Esc: saved, the sound stopped, back to the Lyrics sheet.
    pub fn leave_lyric_editor(&mut self) {
        self.save_lyric_timing_now();
        self.stop_lyric_playing();
        let e = &mut self.lyrics.editor;
        e.open = false;
        if e.saved_any && e.in_flight == 0 {
            self.refresh(); // the song list and the stills follow the timing (a save on its way does it when it is in)
        }
    }

    /// Esc in the editor: tapping ends first (the song pauses), then the editor closes.
    pub fn lyric_escape(&mut self) {
        if self.lyrics.editor.tap.is_some() {
            self.stop_lyric_playing();
        } else {
            self.leave_lyric_editor();
        }
    }

    /// Saves SAVE_AFTER_S after the last change, once nothing is held.
    pub fn save_lyric_timing_when_settled(&mut self, ctx: &egui::Context) {
        let Some(since) = self.lyrics.editor.dirty else { return };
        if self.lyrics.editor.scrub.is_some() || since.elapsed() < Duration::from_secs_f64(SAVE_AFTER_S) {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        self.save_lyric_timing_now();
    }

    pub fn save_lyric_timing_now(&mut self) {
        let e = &mut self.lyrics.editor;
        let Some(song) = e.song.clone() else {
            e.dirty = None;
            return;
        };
        // No engine: nothing is marked sent, so the change waits (and is put aside with its song) instead of being lost.
        let Some(engine) = &self.engine else { return };
        let Some(save) = e.take_save() else { return };
        e.in_flight += 1;
        match save {
            Save::Lines(lines) => engine.save_lyric_timing(&song, lines),
            Save::Forget => engine.forget_lyric_timing(&song),
        }
    }

    // ------------------------------------------------------------------------------------------------ actions

    fn lyric_select(&mut self, i: usize, play: bool) {
        let e = &mut self.lyrics.editor;
        if e.lines.is_empty() {
            return;
        }
        e.selected = i.min(e.lines.len() - 1);
        e.reveal = true;
        e.hand_scrolled = None;
        if play {
            let t = play_point(&e.lines, e.selected);
            e.play(t);
        }
    }

    fn lyric_play_pause(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.lines.is_empty() || !e.sound_ready() {
            return;
        }
        if e.playing() {
            e.pause();
        } else {
            let t = play_point(&e.lines, e.selected);
            e.play(t);
        }
    }

    fn lyric_starts_now(&mut self, seconds: f64) {
        let e = &mut self.lyrics.editor;
        let Some(now) = e.now().filter(|_| e.playing()) else { return };
        if e.lines.is_empty() {
            return;
        }
        e.remember();
        if !e.set_selected(now - TAP_LEAD_S, false, seconds) {
            e.history.pop(); // nothing changed: nothing to undo
        }
    }

    /// E, or Ends now: the selected line has been sung at this moment (only while the song plays). The owner: lines
    /// "still disappear too fast", and the editor could only set where a line starts.
    fn lyric_ends_now(&mut self) {
        let e = &mut self.lyrics.editor;
        let Some(now) = e.now().filter(|_| e.playing()) else { return };
        if e.selected >= e.lines.len() {
            return;
        }
        e.remember();
        if set_end(&mut e.lines, e.selected, now - TAP_LEAD_S) {
            e.changed();
        } else {
            e.history.pop(); // nothing changed: nothing to undo
        }
    }

    /// Earlier or Later. `held`: the key's repeat while it is held, one undo step with its first press.
    fn lyric_nudge(&mut self, dt: f64, all_after: bool, seconds: f64, held: bool) {
        let e = &mut self.lyrics.editor;
        let Some(t) = e.lines.get(e.selected).and_then(|l| l.t0) else { return };
        if !held {
            e.remember();
        }
        if !e.set_selected(t + dt, all_after, seconds) && !held {
            e.history.pop();
        }
        let was_paused = e.replay.map_or(!e.playing(), |(_, p)| p);
        e.replay = Some((Instant::now(), was_paused));
    }

    fn lyric_its_right(&mut self) {
        let e = &mut self.lyrics.editor;
        let i = e.selected;
        if e.lines.get(i).is_none_or(|l| l.check.is_none()) {
            return;
        }
        e.remember();
        e.lines[i].check = None;
        e.changed();
        if let Some(j) = next_check(&e.lines, i) {
            self.lyric_select(j, true);
        }
    }

    /// Delete: the selected line is left out of the video (too short to read, or sung over another line), or put back.
    /// It keeps its time either way.
    fn lyric_leave_out(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.tap.is_some() || e.selected >= e.lines.len() {
            return;
        }
        e.remember();
        let line = &mut e.lines[e.selected];
        line.out = !line.out;
        e.changed();
    }

    fn lyric_next_check(&mut self) {
        let e = &self.lyrics.editor;
        if let Some(j) = next_check(&e.lines, e.selected) {
            self.lyric_select(j, true);
        }
    }

    fn lyric_undo(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.tap.is_some() {
            return;
        }
        if let Some(lines) = e.history.pop() {
            let now = std::mem::replace(&mut e.lines, lines);
            let first = now.iter().zip(&e.lines).position(|(a, b)| a != b);
            e.future.push(now);
            e.show_change(first);
        }
    }

    /// Ctrl+Y or Ctrl+Shift+Z: what Undo took back comes again.
    fn lyric_redo(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.tap.is_some() {
            return;
        }
        if let Some(lines) = e.future.pop() {
            let now = std::mem::replace(&mut e.lines, lines);
            let first = now.iter().zip(&e.lines).position(|(a, b)| a != b);
            e.history.push(now);
            e.show_change(first);
        }
    }

    fn lyric_tap_through(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.lines.is_empty() || !e.sound_ready() {
            return;
        }
        e.remember();
        e.tap = Some(Tap { taps: Vec::new() });
        if let Some(i) = next_shown(&e.lines, e.selected) {
            e.selected = i; // a line left out is not tapped
        }
        e.reveal = true;
        e.hand_scrolled = None;
        let t = tap_point(&e.lines, e.selected);
        e.play(t);
    }

    fn lyric_tap(&mut self, seconds: f64) {
        let e = &mut self.lyrics.editor;
        let Some(now) = e.now().filter(|_| e.playing()) else { return };
        let i = e.selected;
        let before = e.lines.clone();
        let Some(tap) = e.tap.as_mut() else { return };
        tap.taps.push((i, before));
        e.set_selected(now - TAP_LEAD_S, false, seconds);
        if let Some(next) = next_shown(&e.lines, i + 1) {
            e.selected = next;
            e.reveal = true;
        } else {
            e.tap = None; // the last line: the song plays on
        }
    }

    fn lyric_back_a_line(&mut self) {
        let e = &mut self.lyrics.editor;
        let Some((i, lines)) = e.tap.as_mut().and_then(|t| t.taps.pop()) else { return };
        e.lines = lines;
        e.selected = i;
        e.reveal = true;
        e.changed();
        let t = tap_point(&e.lines, i);
        e.play(t);
    }

    fn lyric_tap_pause(&mut self) {
        let e = &mut self.lyrics.editor;
        if e.playing() {
            e.pause();
        } else {
            let t = tap_point(&e.lines, e.selected);
            e.play(t);
        }
    }

    /// The keys, while the editor shows and nothing is typed in or open. Read before the widgets, so that Space and
    /// Enter never press a focused button.
    fn lyric_keys(&mut self, ctx: &egui::Context, seconds: f64) {
        if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) || self.lyrics.editor.lines.is_empty() {
            return;
        }
        let k = ctx.input_mut(|i| {
            let m = i.modifiers;
            // Ctrl+Z undoes once a press (held, it does not run back through the history); Ctrl+Shift+Z and Ctrl+Y redo.
            let (z, y) = (command_once(i, Key::Z), command_once(i, Key::Y).is_some());
            Keys {
                space: pressed_once(i, Key::Space),
                enter: pressed_once(i, Key::Enter),
                left: presses(i, Key::ArrowLeft),
                right: presses(i, Key::ArrowRight),
                up: presses(i, Key::ArrowUp).0,
                down: presses(i, Key::ArrowDown).0,
                right_key: pressed_once(i, Key::R),
                next: pressed_once(i, Key::N),
                ends: pressed_once(i, Key::E),
                undo: z == Some(false),
                redo: z == Some(true) || y,
                back: pressed_once(i, Key::Backspace),
                leave_out: pressed_once(i, Key::Delete),
                shift: m.shift,
                alt: m.alt,
            }
        });
        if self.lyrics.editor.tap.is_some() {
            if k.enter {
                self.lyric_tap(seconds);
            }
            if k.back {
                self.lyric_back_a_line();
            }
            if k.space {
                self.lyric_tap_pause();
            }
            return;
        }
        if k.space {
            self.lyric_play_pause();
        }
        if k.enter {
            self.lyric_starts_now(seconds);
        }
        if k.ends {
            self.lyric_ends_now();
        }
        let step = if k.shift { NUDGE_BIG_S } else { NUDGE_S };
        // Held, an arrow goes on moving the line (Windows repeats it); taking that back is one Ctrl+Z.
        if let (true, fresh) = k.left {
            self.lyric_nudge(-step, k.alt, seconds, !fresh);
        }
        if let (true, fresh) = k.right {
            self.lyric_nudge(step, k.alt, seconds, !fresh);
        }
        let playing = self.lyrics.editor.playing();
        let (sel, n) = (self.lyrics.editor.selected, self.lyrics.editor.lines.len());
        if k.up && sel > 0 {
            self.lyric_select(sel - 1, playing);
        }
        if k.down && sel + 1 < n {
            self.lyric_select(sel + 1, playing);
        }
        if k.right_key {
            self.lyric_its_right();
        }
        if k.next {
            self.lyric_next_check();
        }
        if k.leave_out {
            self.lyric_leave_out();
        }
        if k.undo {
            self.lyric_undo();
        }
        if k.redo {
            self.lyric_redo();
        }
    }

    /// What happens with time: the sound read, a replay after Earlier or Later, a pause point, the list following.
    /// Called from `logic` too, so it goes on while the window is minimized.
    pub(crate) fn lyric_tick(&mut self, ctx: &egui::Context) {
        let e = &mut self.lyrics.editor;
        if let Audio::Asked(_, since) = &e.audio {
            // The engine cuts a song in seconds. Stuck (a drive gone, a broken file): said, with Try again.
            if since.elapsed() > Duration::from_secs(150) {
                e.audio = Audio::Failed("the song took too long to cut".into());
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
        if let Audio::Reading(rx) = &e.audio {
            match rx.try_recv() {
                Ok(Ok((sound, level))) => {
                    let mut player = Player::new(sound);
                    if !e.lines.is_empty() {
                        player.set_position(play_point(&e.lines, e.selected));
                    }
                    e.level = level;
                    e.audio = Audio::Ready(player);
                }
                Ok(Err(message)) => e.audio = Audio::Failed(message),
                Err(TryRecvError::Disconnected) => e.audio = Audio::Failed("the song could not be read".into()),
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(50)),
            }
        }
        if let Some((at, was_paused)) = e.replay
            && at.elapsed().as_secs_f64() >= REPLAY_AFTER_S
        {
            e.replay = None;
            if let Some(t) = e.lines.get(e.selected).and_then(|l| l.t0) {
                e.play((t - PRE_ROLL_S).max(0.0));
                if was_paused {
                    e.pause_at = Some(t + PRE_ROLL_S);
                }
            }
        }
        if let (Some(at), Some(now)) = (e.pause_at, e.now())
            && now >= at
        {
            e.pause();
        }
        if e.replay.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        // The list follows the line being sung, unless it was scrolled by hand in the last 3 s.
        let playing = e.playing();
        let lit_now = if playing { e.now().and_then(|t| lit(&e.lines, t)) } else { None };
        if lit_now != e.last_lit {
            e.last_lit = lit_now;
            if lit_now.is_some() && e.tap.is_none() {
                e.follow_lit = true;
            }
        }
        if playing || e.scrub.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if e.stopped_note.is_some_and(|(t, ..)| t.elapsed() > Duration::from_secs(3)) {
            e.stopped_note = None;
        }
        if e.stopped_note.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    // ------------------------------------------------------------------------------------------------ the view

    /// The editor, in the Lyrics sheet's whole inside (the plan's section 4).
    pub fn lyric_editor(&mut self, ui: &mut Ui) {
        let full = ui.available_rect_before_wrap();
        ui.advance_cursor_after_rect(full);
        let song = self.lyrics.song.clone().unwrap_or_default();
        let seconds = self.lyrics.editor.seconds(self.song_seconds(&song)).max(1.0);
        // How late a line may start: the sound's length once it is here (until then a length from the song list could
        // pull a late line back).
        let limit = if matches!(self.lyrics.editor.audio, Audio::Ready(_)) && self.lyric_sound_cut().is_none() { seconds } else { f64::INFINITY };
        self.lyric_tick(ui.ctx());
        self.lyric_keys(ui.ctx(), limit);
        let (w, h) = (full.width(), full.height());
        let at = |x: f32, y: f32, width: f32, height: f32| Rect::from_min_size(full.min + vec2(x, y), vec2(width, height));

        // The header: Timing, the song, and Done with the save note.
        let mut head = ui.new_child(UiBuilder::new().max_rect(at(0.0, 0.0, w, 30.0)).layout(Layout::left_to_right(Align::Center)));
        head.label(RichText::new("Timing").font(theme::semibold(theme::HEADING)).color(TEXT));
        head.add_space(12.0);
        if let Some(pick) = self.lyrics_song_picker(&mut head) {
            // A song being timed by listening is not timed by hand meanwhile: the sheet shows it, and how far it is.
            if self.lyrics.timing.as_ref().is_some_and(|(s, _)| *s == pick) {
                self.leave_lyric_editor();
            }
            self.load_lyrics(&pick);
        }
        head.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let done = ui.add(egui::Button::new(RichText::new("Done").font(theme::small())).min_size(vec2(0.0, 30.0))).on_hover_text("Esc");
            if done.clicked() {
                done.surrender_focus();
                self.leave_lyric_editor();
            }
            ui.add_space(4.0);
            let e = &self.lyrics.editor;
            let not_saved = e.not_saved();
            if let Some(err) = &e.save_error {
                ui.add(egui::Label::new(RichText::new(format!("Not saved: {err}")).font(theme::small()).color(ERROR)).truncate()).on_hover_text(err.as_str());
            } else if let Some((other, err)) = not_saved.first() {
                // Another song's timing, put aside unsaved: it is kept, and comes back with its song.
                let words = format!("{other}: not saved");
                let why = format!("Your timing of {other} could not be saved: {err}\nIt is kept: choose the song again to try once more.");
                ui.add(egui::Label::new(RichText::new(words).font(theme::small()).color(ERROR)).truncate()).on_hover_text(why);
            } else if e.dirty.is_some() || e.in_flight > 0 {
                ui.label(RichText::new("Saving…").font(theme::small()).color(QUIET));
            } else if e.saved_any {
                ui.label(RichText::new("Saved").font(theme::small()).color(QUIET));
            }
        });

        let state = self.lyrics.state.clone();
        let list_rect = at(0.0, 74.0, w, (h - 98.0 - 74.0).max(40.0));
        if state.is_none() || self.lyrics.editor.lines.is_empty() {
            let (words, color) = match (&state, &self.lyrics.error) {
                (None, Some(error)) => (format!("The song's lyrics could not be read: {error}"), ERROR),
                (None, None) => ("Reading the song's lyrics…".to_string(), QUIET),
                _ => ("No lyrics for this song. Done takes you back to give them.".to_string(), QUIET),
            };
            let galley = ui.painter().layout(words, theme::small(), color, (list_rect.width() - 40.0).max(100.0));
            ui.painter().galley(list_rect.center() - galley.size() / 2.0, galley, color);
            self.lyric_song_row(ui, at(0.0, h - 88.0, w, 44.0), seconds);
            ui.painter().hline(full.left()..=full.right(), full.top() + h - 94.0, Stroke::new(1.0, HAIRLINE));
            self.lyric_buttons(ui, at(0.0, h - 36.0, w, 36.0), limit, false);
            return;
        }
        let state = state.unwrap_or_default();
        self.lyric_over_row(ui, at(0.0, 38.0, w, 26.0), &state);
        self.lyric_list(ui, list_rect);
        ui.painter().hline(full.left()..=full.right(), full.top() + h - 94.0, Stroke::new(1.0, HAIRLINE));
        self.lyric_song_row(ui, at(0.0, h - 88.0, w, 44.0), seconds);
        self.lyric_buttons(ui, at(0.0, h - 36.0, w, 36.0), limit, true);
    }

    /// The row over the lines: how the song was timed and what is left to check; in tap through, the banner.
    /// The sound stops before the song does (the engine cuts 30 minutes at most): its end, then. Lines after it keep
    /// their times (Earlier, Later and a tap are not held to the sound's end), and the row over the lines says so.
    fn lyric_sound_cut(&self) -> Option<f64> {
        let e = &self.lyrics.editor;
        let Audio::Ready(p) = &e.audio else { return None };
        let end = p.seconds();
        let song = self.lyrics.song.as_deref().unwrap_or_default();
        let longer = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == song)).is_some_and(|s| s.seconds > end + 5.0);
        (longer || e.lines.iter().any(|l| l.t0.is_some_and(|t| t > end + 0.5))).then_some(end)
    }

    fn lyric_over_row(&mut self, ui: &mut Ui, rect: Rect, state: &Lyrics) {
        let cut = self.lyric_sound_cut();
        let painter = ui.painter().clone();
        let e = &self.lyrics.editor;
        if e.tap.is_some() {
            painter.rect(rect, R_CONTROL, VIOLET.gamma_multiply(0.14), Stroke::new(1.0, VIOLET.gamma_multiply(0.75)), StrokeKind::Inside);
            let y = rect.center().y;
            painter.circle_filled(pos2(rect.left() + 14.0, y), 4.0, VIOLET);
            let mut x = rect.left() + 26.0;
            x = painter.text(pos2(x, y), Align2::LEFT_CENTER, "Tap through", theme::semibold(12.0), TEXT).right() + 12.0;
            if let Some(note) = e.stop_words() {
                // A tap that could not go where it was made: said here, where the eyes are, for 3 s.
                painter.text(pos2(x, y), Align2::LEFT_CENTER, note, theme::small(), CAUTION);
            } else {
                x = painter.text(pos2(x, y), Align2::LEFT_CENTER, "Press", theme::small(), TEXT.gamma_multiply(0.85)).right() + 6.0;
                x = key_box(&painter, pos2(x, y), "Enter", false, true).right() + 6.0;
                painter.text(pos2(x, y), Align2::LEFT_CENTER, "the moment each line starts.", theme::small(), TEXT.gamma_multiply(0.85));
            }
            let next = format!("Next: line {} of {}", e.selected + 1, e.lines.len());
            painter.text(pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, next, theme::small(), QUIET);
            return;
        }
        let y = rect.center().y;
        let n = e.lines.len();
        let timed = e.timed();
        let failed = match &e.audio {
            Audio::Failed(why) => Some(why.clone()),
            _ => None,
        };
        if let Some(why) = failed {
            let room = rect.width() - if e.to_check() > 0 { 220.0 } else { 0.0 };
            let galley = painter.layout(format!("The song cannot be played: {why}"), theme::small(), CAUTION, room.max(100.0));
            let galley = if galley.rows.len() > 1 { painter.layout_no_wrap(format!("The song cannot be played: {}…", short(&why, 60)), theme::small(), CAUTION) } else { galley };
            painter.galley(pos2(rect.left(), y - galley.size().y / 2.0), galley, CAUTION);
        } else if let Some(note) = e.stop_words() {
            painter.text(pos2(rect.left(), y), Align2::LEFT_CENTER, note, theme::small(), CAUTION);
        } else {
            let edited = e.edited() || e.taken_hand; // They're right makes it yours before the answer says so
            let kind = if edited || state.timed.as_deref() == Some("hand") {
                "Your timing"
            } else if timed == 0 {
                "Not timed yet"
            } else {
                match state.timed.as_deref() {
                    Some("auto") => "Timed by listening",
                    _ => "From an LRC",
                }
            };
            let mut text = format!("{kind}  ·  {n} lines");
            if timed == 0 {
                let x = painter.text(pos2(rect.left(), y), Align2::LEFT_CENTER, text, theme::small(), QUIET).right();
                painter.text(pos2(x + 14.0, y), Align2::LEFT_CENTER, "Press Tap through, then Enter the moment each line starts.", theme::small(), QUIET);
            } else {
                if timed < n {
                    text += &format!("  ·  {timed} of {n} lines have a time");
                } else if e.to_check() == 0 && (state.marked || edited) {
                    text += "  ·  nothing to check";
                }
                if state.timed.as_deref() == Some("auto") && !state.marked && !edited {
                    text += "  ·  time them again to mark the doubtful lines";
                }
                if let Some(end) = cut {
                    text += &format!("  ·  the sound stops at {}: later lines cannot be played here", length(end));
                }
                painter.text(pos2(rect.left(), y), Align2::LEFT_CENTER, text, theme::small(), QUIET);
            }
        }
        let count = e.to_check();
        let unmarked = state.timed.as_deref() == Some("auto") && !state.marked && !e.edited() && !e.taken_hand;
        let doubted = e.lines.get(e.selected).is_some_and(|l| l.check.is_some());
        let mut right = rect.right();
        if count > 0 {
            let next = Rect::from_min_size(pos2(rect.right() - 74.0, rect.top()), vec2(74.0, 26.0));
            let response = key_button(ui, next, "Next", Some(("N", false)), Icon::None, Style::Plain, true, "timing-next").on_hover_text("The next line to check");
            if response.clicked() {
                response.surrender_focus();
                self.lyric_next_check();
            }
            let words = painter.text(pos2(next.left() - 12.0, y), Align2::RIGHT_CENTER, format!("{count} to check"), theme::semibold(12.0), CAUTION);
            painter.circle_filled(pos2(words.left() - 10.0, y), 4.0, CAUTION);
            right = words.left() - 22.0;
        }
        if doubted {
            let at = Rect::from_min_size(pos2(right - RIGHT_W, rect.top()), vec2(RIGHT_W, 26.0));
            if key_button(ui, at, "It's right", Some(("R", false)), Icon::None, Style::Plain, true, "timing-right").on_hover_text("Its time is right: the mark goes").clicked() {
                self.lyric_its_right();
            }
        } else if count == 0 && unmarked {
            let keep = Rect::from_min_size(pos2(rect.right() - KEEP_W, rect.top()), vec2(KEEP_W, 26.0));
            let response = key_button(ui, keep, "They're right", None, Icon::None, Style::Plain, true, "timing-keep")
                .on_hover_text("Keep this timing as it is, as checked by ear: it becomes your timing, and making the video does not time them again");
            if response.clicked() {
                self.lyrics.editor.keep_as_checked();
                self.save_lyric_timing_now();
            }
        }
    }

    /// The lines, as a lyrics screen.
    fn lyric_list(&mut self, ui: &mut Ui, rect: Rect) {
        let now = self.lyrics.editor.now();
        let playing = self.lyrics.editor.playing();
        let lit_line = if playing || self.lyrics.editor.scrub.is_some() { now.and_then(|t| lit(&self.lyrics.editor.lines, t)) } else { None };
        let follow = self.lyrics.editor.hand_scrolled.is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        let (to_selected, to_lit) = (std::mem::take(&mut self.lyrics.editor.reveal), std::mem::take(&mut self.lyrics.editor.follow_lit));
        let target = if !follow {
            None
        } else if to_selected {
            Some(self.lyrics.editor.selected)
        } else if to_lit {
            lit_line
        } else {
            None
        };
        // A wheel or the scroll bar moves the list by hand.
        let (wheel, pointer, down) = ui.input(|i| (i.smooth_scroll_delta.y != 0.0, i.pointer.hover_pos(), i.pointer.primary_down()));
        if pointer.is_some_and(|p| rect.contains(p)) && (wheel || down && pointer.is_some_and(|p| p.x > rect.right() - 14.0)) {
            self.lyrics.editor.hand_scrolled = Some(Instant::now());
        }
        let mut list = ui.new_child(UiBuilder::new().max_rect(rect));
        let mut clicked = None;
        let mut leave_out = false;
        let e = &self.lyrics.editor;
        let tapping = e.tap.is_some();
        let (sel, lines, opened) = (e.selected, &e.lines, &e.opened);
        egui::ScrollArea::vertical().id_salt("lyric-timing-lines").auto_shrink([false, false]).max_height(rect.height()).show(&mut list, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let row_w = (rect.width() - 12.0).max(100.0);
            for (i, line) in lines.iter().enumerate() {
                let (row, response) = ui.allocate_exact_size(vec2(row_w, ROW_H), Sense::click());
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                let p = ui.painter();
                let chosen = sel == i;
                let sung = lit_line == Some(i);
                let bg = row.shrink2(vec2(0.0, 1.0));
                if response.is_pointer_button_down_on() {
                    p.rect_filled(bg, R_CONTROL, PRESSED);
                } else if response.hovered() {
                    p.rect_filled(bg, R_CONTROL, HOVER);
                } else if chosen {
                    p.rect_filled(bg, R_CONTROL, RAISED);
                }
                if chosen {
                    p.rect_stroke(bg, R_CONTROL, Stroke::new(1.0, VIOLET), StrokeKind::Inside);
                }
                let y = row.center().y;
                if sung {
                    p.rect_filled(Rect::from_min_max(pos2(row.left() + 4.0, row.top() + 7.0), pos2(row.left() + 7.0, row.top() + 27.0)), 1.5, CYAN);
                }
                // At the right: a doubt, or in tap through what Enter does.
                let mut right_edge = row.right() - 14.0;
                if tapping && chosen {
                    let kb = key_box(p, pos2(right_edge - key_box_width(p, "Enter"), y), "Enter", false, true);
                    right_edge = p.text(pos2(kb.left() - 8.0, y), Align2::RIGHT_CENTER, "when it starts", theme::small(), QUIET).left() - 12.0;
                } else if line.out {
                    right_edge = p.text(pos2(right_edge, y), Align2::RIGHT_CENTER, "left out", theme::small(), QUIET).left() - 12.0;
                } else if let Some(check) = line.check {
                    let words = p.text(pos2(right_edge, y), Align2::RIGHT_CENTER, check.words(), theme::small(), CAUTION);
                    p.circle_filled(pos2(row.left() + 18.0, y), 4.0, CAUTION);
                    let dot = Rect::from_center_size(pos2(row.left() + 18.0, y), vec2(14.0, 14.0));
                    if response.hover_pos().is_some_and(|h| words.expand(3.0).contains(h) || dot.contains(h)) {
                        response.clone().on_hover_text_at_pointer(check.why());
                    }
                    right_edge = words.left() - 12.0;
                }
                // On the selected line: leave it out of the video, or put it back.
                if chosen && !tapping {
                    let (label, w) = if line.out { ("Put back", 104.0) } else { ("Leave out", 112.0) };
                    let pill = Rect::from_min_size(pos2(right_edge - w, y - 12.0), vec2(w, 24.0));
                    let tip = if line.out {
                        "It shows in the video again, at its time (Delete)"
                    } else {
                        "Not shown in the video: too short to read, or sung over another line. It keeps its time; Put back brings it back (Delete)"
                    };
                    if key_button(ui, pill, label, Some(("Del", false)), Icon::None, Style::Plain, true, "timing-leave-out").on_hover_text(tip).clicked() {
                        leave_out = true;
                    }
                    right_edge = pill.left() - 10.0;
                }
                let p = ui.painter();
                // The time.
                let changed = line.t0.is_some() && opened.get(i).copied().flatten().is_none_or(|o| (o - line.t0.unwrap_or(o)).abs() > 0.004);
                let time = line.t0.map_or("–".to_string(), clock);
                let time_color = if line.out { QUIET.gamma_multiply(0.6) } else if changed { CYAN } else { QUIET };
                p.text(pos2(row.left() + 84.0, y), Align2::RIGHT_CENTER, time, theme::small(), time_color);
                // The words, lit as they are sung.
                let base = if line.out {
                    QUIET.gamma_multiply(0.8)
                } else if tapping && i > sel {
                    QUIET.gamma_multiply(0.75)
                } else if response.hovered() || chosen {
                    TEXT
                } else {
                    TEXT.gamma_multiply(0.80)
                };
                let font = FontId::proportional(theme::LYRIC);
                let mut job = egui::text::LayoutJob::default();
                let words: Vec<&str> = line.text.split_whitespace().collect();
                let timed_words = sung && words.len() == line.words.len();
                for (k, word) in words.iter().enumerate() {
                    let color = if sung {
                        if !timed_words || now.is_some_and(|t| line.words[k] <= t) { TEXT } else { QUIET }
                    } else {
                        base
                    };
                    let sep = if k + 1 < words.len() { " " } else { "" };
                    let strikethrough = if line.out { Stroke::new(1.0, QUIET.gamma_multiply(0.8)) } else { Stroke::NONE };
                    job.append(&format!("{word}{sep}"), 0.0, egui::TextFormat { font_id: font.clone(), color, strikethrough, ..Default::default() });
                }
                job.wrap = egui::text::TextWrapping { max_width: (right_edge - (row.left() + 100.0)).max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                let cut = galley.elided;
                ui.painter().galley(pos2(row.left() + 100.0, y - galley.size().y / 2.0), galley, TEXT);
                let response = if cut && !tapping { response.on_hover_text(line.text.as_str()) } else { response };
                if response.clicked() {
                    clicked = Some(i);
                }
                if target == Some(i) {
                    response.scroll_to_me(Some(Align::Center));
                }
                // A long stretch of music after it.
                if let Some(gap) = music_after(lines, i) {
                    let (r, _) = ui.allocate_exact_size(vec2(row_w, MUSIC_ROW_H), Sense::hover());
                    let words = if gap >= 60.0 { format!("{} of music", length(gap)) } else { format!("{:.0} s of music", gap) };
                    let p = ui.painter();
                    let t = p.text(pos2(r.left() + 100.0, r.center().y), Align2::LEFT_CENTER, words, theme::small(), QUIET.gamma_multiply(0.7));
                    p.hline(t.right() + 10.0..=t.right() + 70.0, r.center().y, Stroke::new(1.0, HAIRLINE));
                }
            }
        });
        if leave_out {
            self.lyric_leave_out();
        }
        // A clicked line is where the pointer is: it is not scrolled to the middle (it moved away under the pointer).
        if let Some(i) = clicked {
            let e = &mut self.lyrics.editor;
            e.selected = i;
            if e.tap.is_some() {
                let t = tap_point(&e.lines, i);
                e.play(t);
            } else if e.sound_ready() {
                let t = play_point(&e.lines, i);
                e.play(t);
            }
        }
    }

    /// The clock and the song bar: the whole song, its lines, the playhead; click or drag to move in it.
    fn lyric_song_row(&mut self, ui: &mut Ui, rect: Rect, seconds: f64) {
        let painter = ui.painter().clone();
        let e = &self.lyrics.editor;
        let failed = matches!(e.audio, Audio::Failed(_));
        let ready = e.sound_ready();
        let now = e.now();
        let time = match now {
            Some(t) if ready => super::drops::player_clock(t),
            _ => "–".to_string(),
        };
        painter.text(pos2(rect.left(), rect.top() + 13.0), Align2::LEFT_CENTER, time, theme::semibold(14.0), TEXT);
        painter.text(pos2(rect.left(), rect.top() + 32.0), Align2::LEFT_CENTER, length(seconds), theme::small(), QUIET);
        let bar = Rect::from_min_max(pos2(rect.left() + 72.0, rect.top()), rect.max);
        painter.rect(bar, R_CONTROL, theme::BG, Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
        if failed {
            painter.text(bar.center(), Align2::CENTER_CENTER, "The song cannot be played here", theme::small(), QUIET);
            return;
        }
        if !ready {
            return;
        }
        let x_of = |t: f64| bar.left() + 2.0 + ((t / seconds).clamp(0.0, 1.0) as f32) * (bar.width() - 4.0);
        let t_of = |x: f32| (((x - bar.left() - 2.0) / (bar.width() - 4.0)).clamp(0.0, 1.0) as f64) * seconds;
        // The loudness, one column a point.
        if !e.level.is_empty() {
            let n = e.level.len();
            let (mid, half) = (bar.top() + 17.5, 13.5);
            let cols = (bar.width() - 4.0).max(1.0) as usize;
            for c in 0..cols {
                let k = (c * n / cols).min(n - 1);
                let v = e.level[k];
                let x = bar.left() + 2.0 + c as f32 + 0.5;
                let color = theme::accent_at(v * v).gamma_multiply(0.55);
                painter.vline(x, (mid - half * v)..=(mid + half * v).max(mid - half * v + 1.0), Stroke::new(1.0, color));
            }
        }
        // The lines, as small bars. A line runs on over one left out, as in the video (the owner: a held main vocal
        // "over a background singer vocal" looked cut off where the line left out starts), so those go underneath.
        let lit_line = now.and_then(|t| lit(&e.lines, t)).filter(|_| e.playing() || e.scrub.is_some());
        let under_first = e.lines.iter().enumerate().filter(|(_, l)| l.out).chain(e.lines.iter().enumerate().filter(|(_, l)| !l.out));
        for (i, l) in under_first {
            let (Some(t0), Some(end)) = (l.t0, bar_end(&e.lines, i)) else { continue };
            let (a, b) = (x_of(t0), x_of(end).max(x_of(t0) + 3.0));
            let chosen = i == e.selected;
            let color = if chosen {
                VIOLET
            } else if l.out {
                QUIET.gamma_multiply(0.22)
            } else if lit_line == Some(i) {
                CYAN
            } else if l.check.is_some() {
                CAUTION
            } else {
                TEXT.gamma_multiply(0.38)
            };
            let (y0, y1) = if chosen { (32.0, 41.0) } else { (34.0, 40.0) };
            painter.rect_filled(Rect::from_min_max(pos2(a, bar.top() + y0), pos2(b, bar.top() + y1)), 2.0, color);
        }
        // Hover, click and drag.
        let response = ui.interact(bar, egui::Id::unique("timing-song-bar"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        if let Some(t) = now {
            let x = x_of(t);
            painter.vline(x, bar.top()..=bar.bottom(), Stroke::new(1.5, Color32::WHITE));
            painter.circle_filled(pos2(x, bar.top()), 3.5, Color32::WHITE);
        }
        let hover = response.hover_pos().or(if response.dragged() { response.interact_pointer_pos() } else { None });
        if let Some(p) = hover {
            let x = p.x.clamp(bar.left() + 2.0, bar.right() - 2.0);
            if !response.dragged() {
                painter.vline(x, bar.top()..=bar.bottom(), Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.30)));
            }
            let words = super::drops::player_clock(t_of(x));
            let galley = painter.layout_no_wrap(words, theme::small(), TEXT);
            let tip = Rect::from_center_size(pos2(x, bar.top() - 14.0), vec2(galley.size().x + 14.0, 21.0));
            let tip = tip.translate(vec2((bar.left() - tip.left()).max(0.0) + (bar.right() - tip.right()).min(0.0), 0.0));
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("timing-bar-tip"));
            let top = ui.ctx().layer_painter(layer);
            top.rect(tip, 5, RAISED, Stroke::new(1.0, HAIRLINE_HOVER), StrokeKind::Inside);
            top.galley(tip.center() - galley.size() / 2.0, galley, TEXT);
        }
        let e = &mut self.lyrics.editor;
        if response.drag_started() {
            e.pause();
        }
        if response.dragged()
            && let Some(p) = response.interact_pointer_pos()
        {
            let t = t_of(p.x);
            e.scrub = Some(t);
            if let Some(pl) = e.player() {
                pl.set_position(t);
            }
        }
        if response.drag_stopped() {
            if let Some(t) = e.scrub.take() {
                e.play(t);
            }
        } else if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            e.play(t_of(p.x));
        }
    }

    /// The buttons under the song.
    fn lyric_buttons(&mut self, ui: &mut Ui, rect: Rect, seconds: f64, any: bool) {
        let e = &self.lyrics.editor;
        let ready = e.sound_ready() && any;
        let getting = matches!(e.audio, Audio::Asked(..) | Audio::Reading(_) | Audio::None) && e.fake_at.is_none();
        let playing = e.playing();
        let slot = |x: f32, width: f32| Rect::from_min_size(pos2(rect.left() + x, rect.top()), vec2(width, rect.height()));
        let from_right = |x: f32, width: f32| Rect::from_min_size(pos2(rect.right() - x - width, rect.top()), vec2(width, rect.height()));
        if e.tap.is_some() {
            let can_back = e.tap.as_ref().is_some_and(|t| !t.taps.is_empty());
            let (label, icon) = if playing { ("Pause", Icon::Pause) } else { ("Go on", Icon::Play) };
            if key_button(ui, slot(0.0, 136.0), label, Some(("Space", false)), icon, Style::Plain, true, "tap-pause").clicked() {
                self.lyric_tap_pause();
            }
            if key_button(ui, slot(148.0, 220.0), "Line starts now", Some(("Enter", false)), Icon::None, Style::Accent, playing, "tap-now").clicked() {
                self.lyric_tap(seconds);
            }
            if key_button(ui, slot(380.0, 170.0), "Back a line", Some(("Backspace", false)), Icon::None, Style::Plain, can_back, "tap-back")
                .on_hover_text("Takes the last line back and plays from before it")
                .clicked()
            {
                self.lyric_back_a_line();
            }
            if key_button(ui, from_right(0.0, 100.0), "Finish", Some(("Esc", false)), Icon::None, Style::Plain, true, "tap-finish")
                .on_hover_text("Stops tapping. What you tapped is kept")
                .clicked()
            {
                self.stop_lyric_playing();
            }
            return;
        }
        let none_timed = e.timed() == 0;
        let has_time = e.lines.get(e.selected).is_some_and(|l| l.t0.is_some());
        let can_undo = !e.history.is_empty();
        let play_style = if none_timed { Style::Plain } else { Style::Accent };
        let failed = matches!(e.audio, Audio::Failed(_));
        if getting && any {
            key_button(ui, slot(0.0, 136.0), "Getting the song…", None, Icon::None, Style::Plain, false, "timing-play");
        } else if failed {
            // The song could not be cut, read or played (a headset unplugged, the device busy): ask for it again.
            if key_button(ui, slot(0.0, 136.0), "Try again", None, Icon::None, Style::Plain, true, "timing-play").on_hover_text("Gets the song again").clicked() {
                let song = self.lyrics.editor.song.clone().or_else(|| self.lyrics.song.clone());
                if let Some(song) = song {
                    self.fetch_lyric_sound(&song);
                }
            }
        } else {
            let (label, icon) = if playing { ("Pause", Icon::Pause) } else { ("Play line", Icon::Play) };
            let r = key_button(ui, slot(0.0, 136.0), label, Some(("Space", false)), icon, play_style, ready, "timing-play")
                .on_hover_text("Plays from just before the selected line");
            if r.clicked() {
                self.lyric_play_pause();
            }
        }
        let shift = ui.input(|i| i.modifiers.shift);
        let alt = ui.input(|i| i.modifiers.alt);
        let step = if shift { NUDGE_BIG_S } else { NUDGE_S };
        if key_button(ui, slot(148.0, 90.0), "Earlier", Some(("←", true)), Icon::None, Style::Plain, has_time && any, "timing-earlier")
            .on_hover_text("0.1 s earlier. Shift: 0.5 s. Alt: this line and every line after it")
            .clicked()
        {
            self.lyric_nudge(-step, alt, seconds, false);
        }
        if key_button(ui, slot(244.0, 90.0), "Later", Some(("→", false)), Icon::None, Style::Plain, has_time && any, "timing-later")
            .on_hover_text("0.1 s later. Shift: 0.5 s. Alt: this line and every line after it")
            .clicked()
        {
            self.lyric_nudge(step, alt, seconds, false);
        }
        let r = key_button(ui, slot(346.0, 140.0), "Starts now", Some(("Enter", false)), Icon::None, Style::Plain, playing && any, "timing-now")
            .on_hover_text("The selected line starts at this moment of the song")
            .on_disabled_hover_text("While the song plays");
        if r.clicked() {
            self.lyric_starts_now(seconds);
        }
        // Beside Starts now, its other end (It's right went up beside Next, with the marks it answers).
        let r = key_button(ui, slot(498.0, 104.0), "Ends now", Some(("E", false)), Icon::None, Style::Plain, playing && has_time && any, "timing-ends")
            .on_hover_text("The selected line has been sung by this moment: it stays on screen until then")
            .on_disabled_hover_text("While the song plays");
        if r.clicked() {
            self.lyric_ends_now();
        }
        let (tap_w, tap_gap, tap_style) = if none_timed { (116.0, 10.0, Style::Accent) } else { (100.0, 6.0, Style::Plain) };
        if key_button(ui, from_right(0.0, tap_w), "Tap through", None, Icon::None, tap_style, ready, "timing-tap")
            .on_hover_text("The song plays from the line above. Press Enter the moment each line starts, one after another")
            .clicked()
        {
            self.lyric_tap_through();
        }
        if key_button(ui, from_right(tap_w + tap_gap, 64.0), "Undo", None, Icon::None, Style::Plain, can_undo && any, "timing-undo").on_hover_text("Ctrl+Z. Redo: Ctrl+Y").clicked() {
            self.lyric_undo();
        }
    }

    /// A development aid for screenshots (WAVEFORM_SHEET=timing): the editor open with a line selected
    /// (WAVEFORM_TIMING_LINE, from 1), shown as playing at a second (WAVEFORM_TIMING_AT, no sound), or in tap through
    /// with that many lines tapped (WAVEFORM_TIMING_TAP: the lines after them shown untimed).
    pub fn lyric_editor_for_screenshot(&mut self) {
        let var = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
        let line = var("WAVEFORM_TIMING_LINE").map(|n| (n as usize).saturating_sub(1));
        self.open_lyric_editor(line);
        let e = &mut self.lyrics.editor;
        if let Some(n) = var("WAVEFORM_TIMING_TAP").map(|n| n as usize) {
            let n = n.min(e.lines.len().saturating_sub(1));
            for (i, l) in e.lines.iter_mut().enumerate() {
                if i >= n {
                    (l.t0, l.words, l.end, l.check) = (None, Vec::new(), None, None);
                } else {
                    l.check = None;
                }
            }
            e.opened = vec![None; e.lines.len()];
            e.tap = Some(Tap { taps: vec![(n.saturating_sub(1), e.lines.clone())] });
            e.selected = n;
            e.reveal = true;
        }
        if let Some(t) = var("WAVEFORM_TIMING_AT") {
            e.fake_at = Some(t);
        }
    }
}

/// A key pressed this frame (no Ctrl), its repeats taken with it: held down, it acts once. Space held must not play
/// and pause over and over, nor Enter held tap line after line.
/// Ctrl and `key` pressed afresh this frame, its repeats taken with it: Some(with Shift). Held, it acts once.
fn command_once(i: &mut egui::InputState, key: Key) -> Option<bool> {
    let mut out = None;
    i.events.retain(|ev| match ev {
        egui::Event::Key { key: k, pressed: true, repeat, modifiers, .. } if *k == key && modifiers.command && !modifiers.alt => {
            if !*repeat {
                out = Some(modifiers.shift);
            }
            false
        }
        _ => true,
    });
    out
}

fn pressed_once(i: &mut egui::InputState, key: Key) -> bool {
    presses(i, key).1
}

/// A key's presses this frame (no Ctrl; Shift and Alt allowed), taken: (pressed at all, pressed afresh: not only the
/// repeats of a key held).
fn presses(i: &mut egui::InputState, key: Key) -> (bool, bool) {
    let (mut any, mut first) = (false, false);
    i.events.retain(|ev| match ev {
        egui::Event::Key { key: k, pressed: true, repeat, modifiers, .. } if *k == key && modifiers.matches_logically(Modifiers::NONE) => {
            any = true;
            first |= !*repeat;
            false
        }
        _ => true,
    });
    (any, first)
}

struct Keys {
    space: bool,
    enter: bool,
    left: (bool, bool),
    right: (bool, bool),
    up: bool,
    down: bool,
    right_key: bool,
    next: bool,
    ends: bool,
    undo: bool,
    redo: bool,
    back: bool,
    leave_out: bool,
    shift: bool,
    alt: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    Accent,
}

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    None,
    Play,
    Pause,
}

fn key_box_width(painter: &egui::Painter, key: &str) -> f32 {
    (painter.layout_no_wrap(key.to_string(), FontId::proportional(11.0), Color32::WHITE).size().x + 10.0).max(18.0)
}

/// The small box with a key's name, its left edge at `at.x`, centred on `at.y`. Returns its rectangle.
fn key_box(painter: &egui::Painter, at: Pos2, key: &str, on_accent: bool, enabled: bool) -> Rect {
    let font = FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(key.to_string(), font, Color32::WHITE);
    let rect = Rect::from_min_size(pos2(at.x, at.y - 9.0), vec2((galley.size().x + 10.0).max(18.0), 18.0));
    let fade = if enabled { 1.0 } else { 0.45 };
    let (fill, stroke, color) = if on_accent {
        (Color32::WHITE.gamma_multiply(0.22 * fade), Stroke::NONE, Color32::WHITE.gamma_multiply(fade))
    } else {
        (theme::BG, Stroke::new(1.0, HAIRLINE.gamma_multiply(fade.max(0.6))), QUIET.gamma_multiply(fade))
    };
    painter.rect(rect, 4, fill, stroke, StrokeKind::Inside);
    painter.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
    rect
}

/// A button of the editor: its words, the key that does the same in a small box (before or after them), an icon.
#[allow(clippy::too_many_arguments)]
fn key_button(ui: &mut Ui, rect: Rect, label: &str, key: Option<(&str, bool)>, icon: Icon, style: Style, enabled: bool, id: &str) -> Response {
    let response = ui.interact(rect, egui::Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let painter = ui.painter();
    let hover = ui.ctx().animate_bool_with_time(response.id, enabled && response.hovered(), theme::EASE);
    let pressed = enabled && response.is_pointer_button_down_on();
    let accent = style == Style::Accent && enabled;
    let (font, color) = if accent {
        (theme::semibold(14.0), Color32::WHITE)
    } else if enabled {
        (theme::small(), TEXT)
    } else {
        (theme::small(), QUIET.gamma_multiply(0.6))
    };
    if accent {
        let glow = VIOLET.gamma_multiply(0.10 + 0.08 * hover);
        for k in 1..=4u8 {
            painter.rect_filled(rect.expand(k as f32 * 2.0).translate(vec2(0.0, 3.0)), R_PANEL + k * 2, glow.gamma_multiply(1.0 / k as f32));
        }
        let fill = if pressed { VIOLET.gamma_multiply(0.78) } else { VIOLET.lerp_to_gamma(Color32::WHITE, 0.12 * hover) };
        painter.rect(rect, R_PANEL, fill, Stroke::new(1.0, VIOLET), StrokeKind::Inside);
    } else if !enabled {
        painter.rect(rect, R_CONTROL, RAISED.gamma_multiply(0.55), Stroke::new(1.0, HAIRLINE.gamma_multiply(0.7)), StrokeKind::Inside);
    } else if pressed {
        painter.rect(rect, R_CONTROL, PRESSED, Stroke::new(1.0, VIOLET), StrokeKind::Inside);
    } else {
        let fill = RAISED.lerp_to_gamma(HOVER, hover);
        let stroke = HAIRLINE.lerp_to_gamma(HAIRLINE_HOVER, hover);
        painter.rect(rect, R_CONTROL, fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
    }
    // The pieces, centred together: [key] icon words [key].
    let galley = painter.layout_no_wrap(label.to_string(), font, color);
    let key_w = key.map_or(0.0, |(k, _)| {
        let g = painter.layout_no_wrap(k.to_string(), FontId::proportional(11.0), color);
        (g.size().x + 10.0).max(18.0) + 8.0
    });
    let icon_w = if icon == Icon::None { 0.0 } else { 16.0 };
    let total = galley.size().x + key_w + icon_w;
    let mut x = rect.center().x - total / 2.0;
    let y = rect.center().y;
    if let Some((k, true)) = key {
        x = key_box(painter, pos2(x, y), k, accent, enabled).right() + 8.0;
    }
    match icon {
        Icon::Play => {
            let pts = vec![pos2(x, y - 5.5), pos2(x + 9.5, y), pos2(x, y + 5.5)];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            x += icon_w;
        }
        Icon::Pause => {
            for dx in [0.0, 6.0] {
                painter.rect_filled(Rect::from_min_size(pos2(x + dx, y - 5.5), vec2(3.0, 11.0)), 0.5, color);
            }
            x += icon_w;
        }
        Icon::None => {}
    }
    painter.galley(pos2(x, y - galley.size().y / 2.0), galley.clone(), color);
    x += galley.size().x;
    if let Some((k, false)) = key {
        key_box(painter, pos2(x + 8.0, y), k, accent, enabled);
    }
    if response.clicked() {
        response.surrender_focus();
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: Option<f64>, text: &str) -> Line {
        Line { t0: t, text: text.into(), words: Vec::new(), end: None, check: None, out: false }
    }

    fn starts(lines: &[Line]) -> Vec<Option<f64>> {
        lines.iter().map(|l| l.t0.map(|t| (t * 1000.0).round() / 1000.0)).collect()
    }

    #[test]
    fn a_line_set_takes_its_words_and_is_stopped_by_the_line_above() {
        let mut lines = vec![
            line(Some(10.0), "first line"),
            Line { t0: Some(14.0), text: "second one here".into(), words: vec![14.0, 14.4, 14.9], end: Some(15.5), check: None, out: false },
            line(Some(20.0), "third"),
        ];
        assert_eq!(set_start(&mut lines, 1, 14.5, false, 200.0), Set { changed: true, stop: None });
        assert_eq!(lines[1].words, vec![14.5, 14.9, 15.4]);
        assert_eq!(lines[1].end, Some(16.0));
        assert_eq!(set_start(&mut lines, 1, 5.0, false, 200.0).stop, Some(Stop::Above), "the line above stops it");
        assert_eq!(starts(&lines)[1], Some(10.05));
    }

    #[test]
    fn earlier_never_moves_a_line_later() {
        // Two lines timed together by listening: Earlier on the second keeps it where it is.
        let mut lines = vec![line(Some(12.72), "warm wind"), line(Some(12.72), "rising off the road"), line(Some(20.0), "next")];
        assert_eq!(set_start(&mut lines, 1, 12.62, false, 200.0), Set { changed: false, stop: Some(Stop::Above) }, "the line above stops it");
        assert_eq!(starts(&lines), vec![Some(12.72), Some(12.72), Some(20.0)]);
        // Later moves it, to just after the line above.
        set_start(&mut lines, 1, 12.82, false, 200.0);
        assert_eq!(starts(&lines)[1], Some(12.82));
        // The first line at the song's start: no line above to blame.
        let mut first = vec![line(Some(0.0), "months went by"), line(Some(9.0), "dead calm")];
        assert_eq!(set_start(&mut first, 0, -0.1, false, 200.0), Set { changed: false, stop: None });
        assert_eq!(starts(&first)[0], Some(0.0));
    }

    #[test]
    fn a_start_past_later_lines_moves_and_marks_them() {
        let mut lines = vec![line(Some(10.0), "a b"), line(Some(12.0), "c d e"), line(Some(14.0), "f"), line(Some(30.0), "g")];
        set_start(&mut lines, 0, 13.0, false, 200.0);
        // line 2 goes to where line 1 has been sung (13 + 0.42 x 2 + 0.6), line 3 to where line 2 has; line 4 is clear
        assert_eq!(starts(&lines), vec![Some(13.0), Some(14.44), Some(16.30), Some(30.0)]);
        assert_eq!(lines.iter().map(|l| l.check).collect::<Vec<_>>(), vec![None, Some(Check::Moved), Some(Check::Moved), None]);
    }

    #[test]
    fn a_doubted_line_set_by_hand_loses_its_guessed_words() {
        let mut lines = vec![Line { t0: Some(10.0), text: "a b".into(), words: vec![10.0, 10.5], end: Some(11.0), check: Some(Check::Unheard), out: false }];
        set_start(&mut lines, 0, 12.0, false, 200.0);
        assert_eq!((lines[0].t0, lines[0].words.len(), lines[0].end, lines[0].check), (Some(12.0), 0, None, None));
    }

    #[test]
    fn alt_moves_the_line_and_every_line_after_it() {
        let mut lines = vec![line(Some(10.0), "a"), line(Some(12.0), "b"), line(None, "c"), line(Some(14.0), "d")];
        lines[3].check = Some(Check::Odd);
        set_start(&mut lines, 1, 12.5, true, 200.0);
        assert_eq!(starts(&lines), vec![Some(10.0), Some(12.5), None, Some(14.5)]);
        assert_eq!(lines[3].check, Some(Check::Odd), "the lines after keep their marks");
    }

    #[test]
    fn play_points_and_the_line_being_sung() {
        let mut lines = vec![line(Some(10.0), "a b c"), line(Some(30.0), "d"), line(None, "e")];
        assert_eq!(play_point(&lines, 0), 8.0);
        lines[1].check = Some(Check::Unheard);
        assert_eq!(play_point(&lines, 1), 20.0, "a doubted line plays from the line above, at most 10 s before");
        assert_eq!(play_point(&lines, 2), 28.0);
        assert_eq!(tap_point(&lines, 0), 0.0);
        assert_eq!(tap_point(&lines, 2), 27.0);
        assert_eq!(lit(&lines, 11.0), Some(0));
        assert_eq!(lit(&lines, 20.0), None, "cleared 1.5 s after it has been sung, before a long gap");
        assert_eq!(lit(&lines, 30.5), Some(1));
        assert_eq!(music_after(&lines, 0).map(|g| (g * 100.0).round() / 100.0), Some(18.14));
        assert_eq!(next_check(&lines, 1), Some(1));
        assert_eq!(clock(64.529), "1:04.52");
    }

    #[test]
    fn a_tap_through_pass_and_back_a_line() {
        let mut e = Editor { lines: vec![line(None, "a"), line(None, "b"), line(None, "c")], ..Editor::default() };
        e.remember();
        e.tap = Some(Tap { taps: Vec::new() });
        for (i, t) in [(0, 5.0), (1, 8.0)] {
            let before = e.lines.clone();
            e.tap.as_mut().unwrap().taps.push((i, before));
            e.selected = i;
            e.set_selected(t, false, 200.0);
        }
        assert_eq!(starts(&e.lines), vec![Some(5.0), Some(8.0), None]);
        let (i, lines) = e.tap.as_mut().unwrap().taps.pop().unwrap();
        e.lines = lines;
        assert_eq!((i, starts(&e.lines)), (1, vec![Some(5.0), None, None]), "Back a line");
        e.tap = None;
        let undone = e.history.pop().unwrap();
        assert_eq!(starts(&undone), vec![None, None, None], "the pass is one undo step");
    }

    /// The editor driven as a person would: frames of the real view with keys and clicks, no window and no engine.
    /// The playhead is `fake_at` (no sound), or a real player of silence (`silent`).
    mod drive {
        use super::*;
        use crate::model::TimedLine;
        use egui::{Event, PointerButton, RawInput};

        pub const W: f32 = 900.0;
        pub const H: f32 = 640.0;

        pub struct Drive {
            pub app: App,
            ctx: egui::Context,
            mods: Modifiers,
        }

        impl Drive {
            /// A song of `lines` (start, text, check), timed `timed` ("auto", "hand" or none).
            pub fn new(lines: &[(Option<f64>, &str, Option<&str>)], timed: Option<&str>) -> Drive {
                let mut app = App::for_test();
                app.lyrics.open = true;
                app.lyrics.song = Some("Song".into());
                app.lyrics.state = Some(Lyrics {
                    timed: timed.map(str::to_string),
                    marked: true,
                    timed_lines: lines.iter().map(|(t, text, check)| TimedLine { t0: *t, text: text.to_string(), check: check.map(str::to_string), ..Default::default() }).collect(),
                    ..Default::default()
                });
                let ctx = egui::Context::default();
                theme::install(&ctx);
                let mut d = Drive { app, ctx, mods: Modifiers::NONE };
                d.app.open_lyric_editor(None);
                d.frame(vec![]);
                d
            }

            /// The song as silence of `seconds`, played through the sound device.
            pub fn silent(&mut self, seconds: f64) {
                let e = &mut self.app.lyrics.editor;
                e.audio = Audio::Ready(Player::new(Sound { samples: vec![0; (48000.0 * seconds) as usize * 2], rate: 48000, channels: 2 }));
            }

            pub fn e(&mut self) -> &mut Editor {
                &mut self.app.lyrics.editor
            }

            pub fn frame(&mut self, events: Vec<Event>) {
                let mut all = vec![Event::ModifiersChanged(self.mods)];
                all.extend(events);
                let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))), events: all, ..Default::default() };
                let app = &mut self.app;
                let mut out = self.ctx.run_ui(raw, |ui| app.lyric_editor(ui));
                out.textures_delta.clear();
            }

            pub fn key_with(&mut self, key: Key, mods: Modifiers) {
                self.mods = mods;
                self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }]);
                self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }]);
                self.mods = Modifiers::NONE;
            }

            pub fn key(&mut self, key: Key) {
                self.key_with(key, Modifiers::NONE);
            }

            /// The modifiers held for the frames that follow.
            pub fn mods_for_test(&mut self, mods: Modifiers) {
                self.mods = mods;
            }

            pub fn click(&mut self, at: Pos2) {
                self.frame(vec![Event::PointerMoved(at)]);
                self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: self.mods }]);
                self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: self.mods }]);
            }

            /// The middle of line `i`'s row (no music rows above it, the list not scrolled).
            pub fn row(i: usize) -> Pos2 {
                pos2(300.0, 74.0 + 34.0 * i as f32 + 17.0)
            }

            pub fn starts(&mut self) -> Vec<Option<f64>> {
                starts(&self.app.lyrics.editor.lines)
            }
        }
    }

    use drive::Drive;

    fn six() -> Vec<(Option<f64>, &'static str, Option<&'static str>)> {
        vec![
            (Some(10.0), "one two three", None),
            (Some(14.0), "four five six", None),
            (Some(18.0), "seven eight nine", None),
            (Some(22.0), "ten eleven twelve", None),
            (Some(26.0), "thirteen fourteen", None),
            (Some(30.0), "fifteen sixteen", None),
        ]
    }

    fn press(key: Key, repeat: bool) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE }
    }

    /// The owner: a way to "delete" a lyric line "if its way to short or has overlapping vocals".
    #[test]
    fn delete_leaves_a_line_out_of_the_video_and_puts_it_back() {
        let mut d = Drive::new(&six(), Some("hand"));
        d.e().selected = 2;
        d.frame(vec![]);
        d.key(Key::Delete);
        let e = d.e();
        assert!(e.lines[2].out && e.lines[2].t0 == Some(18.0), "out, its time kept");
        assert_eq!(lit(&e.lines, 18.5), None, "not sung in the editor either, as the video does not show it");
        let Some(Save::Lines(v)) = e.take_save() else { panic!("saved as a timing by hand") };
        assert_eq!((v[2]["out"].clone(), v[1]["out"].clone()), (json!(true), json!(false)));
        d.key(Key::Delete);
        assert!(!d.e().lines[2].out, "Delete again puts it back");
        d.key_with(Key::Z, Modifiers::COMMAND);
        assert!(d.e().lines[2].out, "Undo takes that back");
        assert_eq!(Line::from_json(&d.e().lines[2].json()), Some(d.e().lines[2].clone()), "kept on disk as it is");
    }

    /// The owner: "if a lyric is left out, i cannot make a previous line go over it (like a held main vocal over a
    /// background singer vocal)". Ends now set it, but the song bar drew the line cut off where the one left out starts.
    #[test]
    fn a_line_runs_on_over_a_line_left_out() {
        let mut lines = vec![line(Some(10.0), "let it pour"), line(Some(12.0), "(oh oh oh)"), line(Some(20.0), "hit my chest")];
        assert!(set_end(&mut lines, 0, 15.0) && lines[0].end == Some(12.0), "not past a line still shown");
        lines[1].out = true;
        assert!(set_end(&mut lines, 0, 15.0) && lines[0].end == Some(15.0), "past the one left out");
        assert_eq!(bar_end(&lines, 0), Some(15.0), "and drawn so");
        assert_eq!(lit(&lines, 14.0), Some(0), "sung on over it");
    }

    #[test]
    fn tap_through_skips_a_line_left_out() {
        let mut d = Drive::new(&six(), Some("hand"));
        d.e().lines[1].out = true;
        d.e().tap = Some(Tap { taps: Vec::new() });
        d.e().selected = 0;
        d.e().fake_at = Some(9.0);
        d.key(Key::Enter);
        assert_eq!(d.e().selected, 2, "the next line the video shows");
        assert_eq!(d.starts()[1], Some(14.0), "the one left out keeps its time");
        assert_eq!(next_check(&[line(Some(1.0), "a"), Line { check: Some(Check::Unheard), out: true, ..line(Some(2.0), "b") }], 0), None);
    }

    #[test]
    fn alt_stops_where_the_last_line_would_pass_the_end() {
        let mut lines = vec![line(Some(10.0), "a"), line(Some(100.0), "b"), line(Some(195.0), "c")];
        let set = set_start(&mut lines, 0, 20.0, true, 200.0);
        assert_eq!(set.stop, Some(Stop::End));
        assert_eq!(starts(&lines), vec![Some(14.9), Some(104.9), Some(199.9)], "the last line ends at the song's end, not past it");
    }

    #[test]
    fn earlier_on_a_line_that_cannot_move_changes_nothing() {
        let mut d = Drive::new(&[(Some(12.72), "warm wind", None), (Some(12.72), "rising off the road", Some("unheard")), (Some(20.0), "next", None)], Some("auto"));
        let e = d.e();
        (e.lines[1].words, e.lines[1].end) = (vec![12.72, 13.1, 13.4, 13.6], Some(14.2));
        (e.taken, e.sent, e.selected) = (e.lines.clone(), e.lines.clone(), 1);
        d.key(Key::ArrowLeft);
        let e = d.e();
        assert_eq!(e.lines, e.taken, "its doubt and its word times stay");
        assert!(e.history.is_empty(), "nothing to undo");
        assert!(e.stopped_note.is_some(), "and it says why");
        assert!(e.take_save().is_none(), "nothing is saved as a timing by hand");
    }

    #[test]
    fn a_tap_stopped_by_the_line_above_is_said_in_the_banner() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.e().tap = Some(Tap { taps: Vec::new() });
        d.e().fake_at = Some(9.0);
        d.key(Key::Enter);
        d.e().fake_at = Some(8.5); // the next tap before the line above: too early
        d.key(Key::Enter);
        assert_eq!(d.starts()[1], Some(8.99));
        let words = d.e().stop_words().unwrap_or_default();
        assert!(words.starts_with("Line 2 cannot start before the line above"), "{words}");
    }

    #[test]
    fn a_held_arrow_is_one_undo_step() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.e().selected = 0;
        d.frame(vec![press(Key::ArrowRight, false)]);
        for _ in 0..3 {
            d.frame(vec![press(Key::ArrowRight, true)]);
        }
        assert_eq!(d.starts()[0], Some(10.4), "held, it goes on moving the line");
        assert_eq!(d.e().history.len(), 1);
        d.frame(vec![egui::Event::Key { key: Key::ArrowRight, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
        d.key_with(Key::Z, Modifiers::COMMAND);
        assert_eq!(d.starts()[0], Some(10.0), "one Ctrl+Z takes it all back");
    }

    #[test]
    fn undo_shows_the_line_it_took_back() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.e().selected = 4;
        d.key(Key::ArrowRight);
        d.e().selected = 0;
        d.key_with(Key::Z, Modifiers::COMMAND);
        assert_eq!((d.e().selected, d.starts()[4]), (4, Some(26.0)));
    }

    #[test]
    fn a_timing_that_could_not_be_saved_is_kept_and_said() {
        let mut d = Drive::new(&six(), Some("auto"));
        let state = d.app.lyrics.state.clone();
        d.e().selected = 0;
        d.key(Key::ArrowRight);
        // Sent, and refused (the LRC open in another program).
        (d.e().dirty, d.e().in_flight) = (None, 1);
        d.app.lyric_timing_saved("Song".into(), Err("the file is in use".into()));
        d.app.leave_lyric_editor();
        assert_eq!(d.app.lyrics.editor.not_saved(), vec![("Song".to_string(), "the file is in use".to_string())]);
        // Another song: the timing is put aside, still said.
        d.app.load_lyrics("Other");
        assert_eq!(d.app.lyrics.editor.not_saved().len(), 1);
        // Back to the song: its timing by hand comes back, and is saved again.
        d.app.load_lyrics("Song");
        d.app.lyrics.state = state;
        d.app.open_lyric_editor(None);
        assert_eq!(d.starts()[0], Some(10.1));
        assert!(d.e().dirty.is_some(), "saved again a moment later");
        d.e().in_flight = 1;
        d.app.lyric_timing_saved("Song".into(), Ok(Box::default()));
        assert!(d.app.lyrics.editor.not_saved().is_empty());
    }

    #[test]
    fn the_open_editor_takes_lines_read_again_until_it_changes_them() {
        let mut d = Drive::new(&six(), Some("auto"));
        let mut state = d.app.lyrics.state.clone().unwrap_or_default();
        state.timed_lines[2].t0 = Some(18.5); // a render timed the song again meanwhile
        d.app.lyrics.state = Some(state.clone());
        d.app.lyric_lines_arrived("Song");
        assert_eq!(d.starts()[2], Some(18.5));
        d.key(Key::ArrowRight);
        state.timed_lines[3].t0 = Some(22.5);
        d.app.lyrics.state = Some(state);
        d.app.lyric_lines_arrived("Song");
        assert_eq!(d.starts()[3], Some(22.0), "once changed here, the editor's lines are the truth");
    }

    #[test]
    fn a_timing_of_old_words_is_not_kept_for_new_ones() {
        let mut d = Drive::new(&six(), Some("hand"));
        d.key(Key::ArrowRight);
        d.app.leave_lyric_editor();
        // New words are given (pasted, or an LRC): the sheet forgets the timing of the old ones, and reads the new.
        d.app.lyrics.editor.forget("Song");
        let state = Lyrics { written_lines: vec!["new words".into()], ..Default::default() };
        d.app.lyrics.state = Some(state);
        d.app.lyric_lines_arrived("Song");
        d.app.open_lyric_editor(None);
        assert_eq!(d.e().lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["new words"]);
    }

    /// The app's own keys (`App::keys`) around a text box, as `ui` runs them: keys first, the widgets, then whether a
    /// text box has the keyboard.
    fn app_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>, focus: bool) {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 640.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            app.keys(ui.ctx());
            if let Some(text) = app.lyrics.editing.as_mut() {
                let r = ui.add(egui::TextEdit::multiline(text).id(egui::Id::unique("paste")));
                if focus {
                    r.request_focus();
                }
            }
            app.was_typing = ui.ctx().text_edit_focused();
        });
        out.textures_delta.clear();
    }

    fn key_event(key: Key, pressed: bool, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
    }

    #[test]
    fn esc_in_the_paste_box_leaves_the_box_not_the_sheet() {
        let mut app = App::for_test();
        let ctx = egui::Context::default();
        (app.lyrics.open, app.lyrics.editing) = (true, Some("Above the clouds".into()));
        app_frame(&mut app, &ctx, vec![], true);
        app_frame(&mut app, &ctx, vec![], false);
        assert!(app.was_typing);
        app_frame(&mut app, &ctx, vec![key_event(Key::Escape, true, Modifiers::NONE)], false);
        app_frame(&mut app, &ctx, vec![key_event(Key::Escape, false, Modifiers::NONE)], false);
        assert!(app.lyrics.open, "the sheet stays");
        assert_eq!(app.lyrics.editing.as_deref(), Some("Above the clouds"), "and what was typed");
        app_frame(&mut app, &ctx, vec![key_event(Key::Escape, true, Modifiers::NONE)], false);
        assert!(!app.lyrics.open, "out of the box, Esc closes the sheet");
    }

    #[test]
    fn esc_held_in_the_paste_box_does_not_go_on_to_close_the_sheet() {
        let mut app = App::for_test();
        let ctx = egui::Context::default();
        (app.lyrics.open, app.lyrics.editing) = (true, Some("Above the clouds".into()));
        app_frame(&mut app, &ctx, vec![], true);
        app_frame(&mut app, &ctx, vec![], false);
        app_frame(&mut app, &ctx, vec![key_event(Key::Escape, true, Modifiers::NONE)], false);
        // Held: half a second later Windows repeats it, frame after frame.
        for _ in 0..3 {
            app_frame(&mut app, &ctx, vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE }], false);
        }
        assert!(app.lyrics.open, "the sheet stays");
        assert_eq!(app.lyrics.editing.as_deref(), Some("Above the clouds"), "and what was typed");
    }

    #[test]
    fn ctrl_f_under_a_sheet_leaves_the_keyboard_where_it_is() {
        let mut app = App::for_test();
        let ctx = egui::Context::default();
        app.lyrics.open = true;
        app_frame(&mut app, &ctx, vec![key_event(Key::F, true, Modifiers::COMMAND)], false);
        assert_eq!(ctx.memory(|m| m.focused()), None, "the song search is under the sheet");
    }

    #[test]
    fn a_held_key_acts_once() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.e().tap = Some(Tap { taps: Vec::new() });
        d.e().fake_at = Some(9.0);
        d.frame(vec![press(Key::Enter, false)]);
        for _ in 0..4 {
            d.frame(vec![press(Key::Enter, true)]); // the key held: Windows repeats it
        }
        assert_eq!(d.e().selected, 1, "one line tapped, not five");
        assert_eq!(d.starts()[0], Some(8.94));
        assert_eq!(d.starts()[1], Some(14.0));
        d.frame(vec![egui::Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
        d.frame(vec![press(Key::Enter, false)]);
        assert_eq!(d.e().selected, 2, "let go and pressed again, it taps the next");
    }

    #[test]
    fn a_change_that_comes_back_is_not_saved() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.key(Key::ArrowLeft);
        d.key(Key::ArrowRight);
        assert_eq!(d.starts(), starts(&d.e().taken.clone()));
        assert!(d.e().take_save().is_none(), "Earlier then Later is no timing by hand");
        assert!(!d.e().edited());
        d.key(Key::ArrowLeft);
        assert!(d.e().edited());
        assert!(d.e().take_save().is_some());
        assert!(d.e().take_save().is_none(), "sent once");
        d.key_with(Key::Z, Modifiers::COMMAND);
        // Undone back to the timing by listening it took, after it was saved: that timing comes back. Saved again as
        // lines it would be frozen as a timing by hand, never timed again when the listening improves.
        assert!(matches!(d.e().take_save(), Some(Save::Forget)), "undone after it was saved: the timing it took comes back");
    }

    #[test]
    fn undo_back_to_a_timing_by_hand_saves_it_as_one() {
        let mut d = Drive::new(&six(), Some("hand"));
        d.key(Key::ArrowLeft);
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))));
        d.key_with(Key::Z, Modifiers::COMMAND);
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))), "it was by hand: it stays by hand, as it was");
    }

    /// The owner, on Unseen: "i have no option to make some lyric sections longer, so they still disappear too fast".
    /// Ends now (E) sets when the selected line has been sung; the video keeps it until then, and 1.5 s more before a
    /// long gap, as `lit` does here.
    #[test]
    fn ends_now_keeps_a_line_until_it_has_been_sung() {
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
        let mut d = Drive::new(&[(Some(10.0), "not while I'm breathing", Some("odd")), (Some(20.0), "you say", None)], Some("auto"));
        d.e().selected = 0;
        d.key(Key::E);
        assert_eq!(d.e().lines[0].end, None, "only while the song plays");
        d.e().fake_at = Some(14.06);
        d.key(Key::E);
        let l = d.e().lines[0].clone();
        assert!(near(l.end, 14.0), "the playhead, less the key's lateness: {:?}", l.end);
        assert_eq!(l.words.len(), 4, "a time for every word, or the end is not kept (timing.hand_lrc)");
        assert!(l.words[0] == 10.0 && l.words.windows(2).all(|w| w[0] < w[1]) && l.words[3] < 14.0, "{:?}", l.words);
        assert_eq!(l.check, None, "set by hand: its mark goes");
        let lines = d.e().lines.clone();
        assert_eq!((lit(&lines, 15.4), lit(&lines, 15.6)), (Some(0), None), "on screen until 1.5 s after it has been sung");
        d.e().fake_at = Some(25.0);
        d.click(pos2(498.0 + 52.0, drive::H - 18.0)); // the button does what E does
        assert_eq!(d.e().lines[0].end, Some(20.0), "not past the next line's start");
        d.key_with(Key::Z, Modifiers::COMMAND);
        assert!(near(d.e().lines[0].end, 14.0), "one undo step each");
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))));
        let mut tight = vec![line(Some(1.0), "a b"), line(Some(1.2), "c")];
        assert!(!set_end(&mut tight, 0, 5.0) && tight[0].end.is_none(), "the next line starts on top of it: no room for an end");
    }

    /// The owner: the Look column kept marking a song whose timing they had checked, the editor showed nothing to check,
    /// and closing it saved nothing. A timing by listening from before doubtful lines were marked has no line to set
    /// right: They're right keeps it, as the song's timing by hand.
    #[test]
    fn theyre_right_keeps_a_timing_by_listening_that_marks_no_doubts() {
        let keep = pos2(drive::W - KEEP_W / 2.0, 38.0 + 13.0);
        let mut marked = Drive::new(&six(), Some("auto"));
        marked.click(keep);
        assert!(!marked.e().taken_hand, "its doubts are marked: they are set right line by line, no They're right");

        let mut d = Drive::new(&six(), Some("auto"));
        if let Some(state) = d.app.lyrics.state.as_mut() {
            state.marked = false;
        }
        d.frame(vec![]);
        assert!(d.e().take_save().is_none(), "listened through, nothing changed: nothing to save");
        d.click(keep);
        assert!(d.e().taken_hand, "They're right was pressed");
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))), "saved as the song's timing by hand, though nothing changed");
        assert!(d.e().take_save().is_none(), "sent once");
        d.key(Key::ArrowLeft);
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))));
        d.key(Key::ArrowRight);
        assert!(matches!(d.e().take_save(), Some(Save::Lines(_))), "back to the lines it took: still yours, not the listening's");
    }

    fn with(key: Key, pressed: bool, repeat: bool, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed, repeat, modifiers }
    }

    #[test]
    fn undo_acts_once_a_press_and_redo_brings_it_back() {
        let mut d = Drive::new(&six(), Some("auto"));
        let ctrl = Modifiers::COMMAND;
        d.e().selected = 0;
        d.key(Key::ArrowRight);
        d.e().selected = 1;
        d.key(Key::ArrowRight);
        assert_eq!((d.starts()[0], d.starts()[1]), (Some(10.1), Some(14.1)));
        // Ctrl+Z held: Windows repeats it, and it takes back one step, not the whole history.
        d.mods_for_test(ctrl);
        d.frame(vec![with(Key::Z, true, false, ctrl)]);
        d.frame(vec![with(Key::Z, true, true, ctrl)]);
        d.frame(vec![with(Key::Z, true, true, ctrl)]);
        d.frame(vec![with(Key::Z, false, false, ctrl)]);
        d.mods_for_test(Modifiers::NONE);
        assert_eq!((d.starts()[0], d.starts()[1]), (Some(10.1), Some(14.0)), "one step back");
        assert_eq!(d.e().selected, 1, "the line it took back is selected");
        d.key_with(Key::Y, ctrl);
        assert_eq!(d.starts()[1], Some(14.1), "Ctrl+Y brings it back");
        d.key_with(Key::Z, ctrl);
        d.key_with(Key::Z, Modifiers { shift: true, ..ctrl });
        assert_eq!(d.starts()[1], Some(14.1), "Ctrl+Shift+Z is Redo, not Undo");
        d.key(Key::ArrowRight);
        d.key_with(Key::Y, ctrl);
        assert_eq!(d.starts()[1], Some(14.2), "a new change: nothing left to redo");
    }

    #[test]
    fn a_line_past_the_sounds_end_keeps_its_time() {
        // The sound stops before the song does (the engine cuts 30 minutes at most): a line after its end is not pulled
        // back to it by Earlier.
        let mut d = Drive::new(&[(Some(5.0), "a b", None), (Some(40.0), "c d", None)], Some("auto"));
        d.silent(20.0);
        d.e().selected = 1;
        d.key(Key::ArrowLeft);
        assert_eq!(d.starts()[1], Some(39.9));
    }

    #[test]
    fn with_no_engine_a_change_waits_and_is_put_aside() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.e().selected = 0;
        d.key(Key::ArrowRight);
        d.app.save_lyric_timing_now();
        assert!(d.e().dirty.is_some(), "not marked sent: there was no engine to send it to");
        d.app.load_lyrics("Other");
        assert_eq!(d.app.lyrics.editor.unsaved.len(), 1, "put aside with its song, not lost");
    }

    #[test]
    fn a_timing_not_saved_is_kept_on_disk_until_it_is() {
        let dir = std::env::temp_dir().join(format!("waveform-unsaved-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut d = Drive::new(&six(), Some("auto"));
        d.app.lyrics.editor.unsaved_dir = Some(dir.clone());
        d.e().selected = 0;
        d.key(Key::ArrowRight);
        (d.e().dirty, d.e().in_flight) = (None, 1);
        d.app.lyric_timing_saved("Song".into(), Err("the disk is full".into()));
        // WaveForm ends here, however it ends (a crash, a shutdown): the next one finds the timing.
        let mut again = Editor { unsaved_dir: Some(dir.clone()), ..Editor::default() };
        again.load_unsaved();
        assert_eq!(again.not_saved(), vec![("Song".to_string(), "the disk is full".to_string())]);
        assert_eq!(starts(&again.unsaved[0].lines)[0], Some(10.1));
        // Saved after all: the copy on disk goes.
        d.e().in_flight = 1;
        d.app.lyric_timing_saved("Song".into(), Ok(Box::default()));
        let mut third = Editor { unsaved_dir: Some(dir.clone()), ..Editor::default() };
        third.load_unsaved();
        assert!(third.not_saved().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_engine_lets_go_of_a_listening_that_never_answers() {
        let mut app = App::for_test();
        (app.lyrics.open, app.lyrics.song) = (true, Some("Song".into()));
        (app.lyrics.timing, app.lyrics.loading) = (Some(("Song".into(), 0.4)), true);
        app.lyrics_engine_restarted();
        assert!(app.lyrics.timing.is_none() && !app.lyrics.loading, "no more 'Listening…' or 'Reading…' for good");
    }

    #[test]
    fn up_and_down_stop_at_the_ends() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.key(Key::ArrowUp);
        assert_eq!(d.e().selected, 0);
        for _ in 0..8 {
            d.key(Key::ArrowDown);
        }
        assert_eq!(d.e().selected, 5);
    }

    #[test]
    fn a_line_far_in_the_song_keeps_its_time_before_the_sound_is_here() {
        // No sound yet (no engine here): the song list's length must not pull a late line back.
        let mut lines = six();
        lines.push((Some(400.0), "a long song", None));
        let mut d = Drive::new(&lines, Some("auto"));
        d.click(Drive::row(6));
        d.key(Key::ArrowRight);
        assert_eq!(d.starts()[6], Some(400.1));
    }

    #[test]
    fn a_whole_song_cut_for_a_song_gone_is_deleted() {
        let mut d = Drive::new(&six(), Some("auto"));
        let dir = std::env::temp_dir().join(format!("waveform-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("Other{WHOLE}1.wav"));
        std::fs::write(&file, b"RIFF").unwrap();
        let ctx = egui::Context::default();
        assert!(d.app.lyric_audio_arrived(&file, &Ok((file.clone(), 0.0)), &ctx));
        assert!(!file.exists());
        let clip = dir.join("drop-clip.wav");
        assert!(!d.app.lyric_audio_arrived(&clip, &Ok((clip.clone(), 0.0)), &ctx), "the Drops sheet's clips are not the editor's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn show(d: &mut Drive, what: &str) {
        let e = d.e();
        let now = e.now();
        let playing = e.playing();
        let sel = e.selected;
        let lit_now = now.and_then(|t| lit(&e.lines, t));
        let tap = e.tap.is_some();
        let starts = d.starts();
        println!("{what:<26} playing {playing:<5} now {:>6} sel {sel} lit {lit_now:?} tap {tap} {starts:?}", now.map_or("-".into(), |t| format!("{t:.2}")));
    }

    fn wait(d: &mut Drive, ms: u64) {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            d.frame(vec![]);
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    /// Through the sound device (silence, a 5-minute song): what a person meets, step by step (--nocapture shows it).
    #[test]
    #[ignore]
    fn a_session_with_the_sound_device() {
        let mut d = Drive::new(&six(), Some("auto"));
        d.silent(300.0);
        d.frame(vec![]);
        d.key(Key::Space);
        show(&mut d, "Space");
        assert!(d.e().playing());
        wait(&mut d, 400);
        let t = d.e().now().unwrap();
        assert!((8.3..8.6).contains(&t), "the clock runs with the sound: {t}");
        d.frame(vec![press(Key::Space, false)]);
        for _ in 0..3 {
            d.frame(vec![press(Key::Space, true)]);
        }
        show(&mut d, "Space held");
        assert!(!d.e().playing(), "held, it paused once");
        d.click(Drive::row(3));
        show(&mut d, "click line 4");
        assert!(d.e().playing() && d.e().selected == 3);
        wait(&mut d, 300);
        d.key(Key::Enter);
        show(&mut d, "Enter");
        let s = d.starts()[3].unwrap();
        assert!((20.2..20.4).contains(&s), "line 4 starts where Enter was pressed: {s}");
        d.key(Key::ArrowLeft);
        wait(&mut d, 500);
        show(&mut d, "Left, 0.5 s later");
        let t = d.e().now().unwrap();
        assert!((18.0..18.4).contains(&t), "played again from 2 s before it: {t}");
        d.click(pos2(drive::W - 50.0, drive::H - 18.0));
        show(&mut d, "Tap through");
        assert!(d.e().tap.is_some());
        wait(&mut d, 300);
        d.key(Key::Enter);
        show(&mut d, "tap");
        d.key(Key::Backspace);
        show(&mut d, "Backspace");
        assert_eq!(d.e().selected, 3);
        d.app.lyric_escape();
        show(&mut d, "Esc");
        assert!(d.e().tap.is_none() && !d.e().playing());
        let t = d.e().now().unwrap();
        d.click(pos2(72.0 + (drive::W - 72.0) * 0.9, drive::H - 66.0));
        show(&mut d, "click the song bar at 90 %");
        let t2 = d.e().now().unwrap();
        assert!(t2 > 260.0 && t2 != t, "the bar moves in a 5-minute song: {t2}");
    }
}
