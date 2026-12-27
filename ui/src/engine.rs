//! The engine as a child process: WaveForm itself, started again as `WaveForm.exe --engine <command>`
//! (`engine/src/cli.rs`), a JSON request on stdin, one JSON object per line on stdout (docs/UI_PLAN.md
//! section 3). Every call runs on its own thread and comes back as a `Msg` over a channel, with a
//! repaint request, so the window never waits. A process of its own costs a command a few hundredths of a
//! second; Stop can end it, and a crash in it (a graphics driver's) leaves the window alone.
//!
//! One render at a time, in its own Job Object so Stop also ends ffmpeg. Stills run in a second,
//! low-priority lane: a `stills` process kept from batch to batch and song to song, and a spare one
//! ready beside it; asking for another song drops what is queued and ends the batch in progress
//! (with its process, if it was busy: the spare takes over).

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use eframe::egui;
use serde_json::{Value, json};

use crate::live::Show;
use crate::model::{Event, Info};
use crate::sets::Set;
use crate::win::Job;
use waveform_engine::footage::Piece;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The engine works below normal priority, and ffmpeg, which it starts, inherits it: a render keeps the processor and
/// the graphics card busy for hours, and the programs in use come first (the owner, 2026-12-20: the desktop grew less
/// responsive while WaveForm worked). The window stays at normal priority.
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

/// The answer of a timing by listening that was stopped (`stop_listening`): no error to show.
pub const STOPPED: &str = "Stopped.";

pub enum Msg {
    /// `saves`: how many settings saves the app had sent when it asked (see App::saves_sent).
    Info {
        saves: u64,
        result: Result<Box<Info>, String>,
    },
    Settings(Result<Value, String>),
    Cover {
        title: String,
        path: Option<PathBuf>,
    },
    Still {
        out: PathBuf,
        ok: bool,
    },
    /// `run` names the render the line belongs to, so a late line of an old one changes nothing.
    Render {
        run: u64,
        event: Event,
    },
    RenderExited {
        run: u64,
        code: Option<i32>,
        log: String,
    },
    Timeline {
        song: String,
        result: Result<Box<crate::model::Timeline>, String>,
    },
    Drops {
        song: String,
        result: Result<Value, String>,
    },
    /// What a song's colours start from, and its own (`colors`).
    Colors {
        song: String,
        result: Result<Box<crate::model::Palettes>, String>,
    },
    /// A song's own colours saved.
    ColorsSaved {
        song: String,
        result: Result<Value, String>,
    },
    /// What a song's footage is, asked for or just set (`footage`).
    Footage {
        song: String,
        /// Which of the questions this answers (`FootageRow::turn`).
        turn: u64,
        /// It was told what the footage shall be, and so knows best.
        saved: bool,
        result: Result<Box<crate::model::Footage>, String>,
    },
    /// The graphics card encoder a render here would use (`encoders`): its maker, or None when no card's works.
    Encoders(Result<Option<String>, String>),
    /// The covers command has ended (every song answered, or it stopped part way).
    CoversDone,
    /// `out` is the clip that was asked for, so a late answer for another one is told apart.
    Audio {
        out: PathBuf,
        result: Result<(PathBuf, f64), String>,
    },
    /// A song's lyrics as they stand after a change (`lyrics`).
    Lyrics {
        song: String,
        result: Result<Box<crate::model::Lyrics>, String>,
    },
    /// A timing by hand saved (the timing editor's own saves, told apart from the sheet's answers).
    LyricTiming {
        song: String,
        result: Result<Box<crate::model::Lyrics>, String>,
    },
    /// How far the timing of a song's lyrics is (0..1).
    LyricsProgress {
        song: String,
        frac: f64,
    },
    /// The speech model: here or not, and what is left to download (`speech`).
    Speech(Result<Value, String>),
    SpeechProgress {
        done: f64,
        total: f64,
    },
    /// How much the speech files an older WaveForm left take, in bytes.
    OldSpeech(u64),
    /// The model that tells drums from other sounds: here or not, and what is left to download (`drums`).
    Drums(Result<Value, String>),
    DrumsProgress {
        done: f64,
        total: f64,
    },
}

/// The program that is the engine, and the folder it works in: `config.toml`, `shaders\` and `assets\`, and what it
/// keeps beside them (`user.json`, `looks.json`).
#[derive(Clone)]
pub struct Location {
    pub root: PathBuf,
    program: PathBuf,
    /// The bundled ffmpeg of an installed copy; a development folder uses the one on PATH.
    pub ffmpeg_dir: Option<PathBuf>,
}

impl Location {
    pub fn at(root: &Path) -> Option<Location> {
        if !root.join("config.toml").is_file() || !root.join("shaders").join("scenes").is_dir() {
            return None;
        }
        let ffmpeg = root.join("runtime").join("ffmpeg");
        Some(Location { root: root.to_path_buf(), program: program()?, ffmpeg_dir: ffmpeg.join("ffmpeg.exe").is_file().then_some(ffmpeg) })
    }

    /// The exe's own folder first, then its parents (a `cargo run` from ui\target\debug), then the
    /// folder picked by hand.
    pub fn find(picked: Option<&Path>) -> Option<Location> {
        let exe = std::env::current_exe().ok()?;
        exe.ancestors().skip(1).take(5).find_map(Location::at).or_else(|| picked.and_then(Location::at))
    }

    /// True for an installed copy (it carries its own ffmpeg), which updates itself.
    pub fn is_bundled(&self) -> bool {
        self.ffmpeg_dir.is_some()
    }

    fn command(&self, api_command: &str) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args([waveform_engine::cli::FLAG, api_command])
            .current_dir(&self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        if let Some(ffmpeg) = &self.ffmpeg_dir {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let mut joined = ffmpeg.as_os_str().to_owned();
            joined.push(";");
            joined.push(path);
            command.env("PATH", joined);
        }
        command
    }

    /// Runs one engine command to the end. Each JSON line goes to `on_line`; a line that is not
    /// JSON is logged and skipped. Returns the exit code and the end of stderr.
    fn run(&self, api_command: &str, request: Option<&Value>, job: &Job, on_line: &mut dyn FnMut(Value)) -> Result<(Option<i32>, String), String> {
        if job.killed() {
            return Ok((None, "Stopped.".into()));
        }
        let mut child = self.command(api_command).spawn().map_err(|e| format!("The engine could not start: {e}"))?;
        job.assign(&child);
        if job.killed() {
            let _ = child.kill(); // stopped while it was starting
        }
        if let Some(mut stdin) = child.stdin.take() {
            let body = request.map(Value::to_string).unwrap_or_default();
            let _ = stdin.write_all(body.as_bytes());
        }
        let stderr = child.stderr.take().map(|mut pipe| std::thread::spawn(move || read_tail(&mut pipe, STDERR_KEPT)));
        if let Some(stdout) = child.stdout.take() {
            // By bytes: a driver or ffmpeg writing a non-UTF-8 line must not end the reading (and the render with it).
            for line in BufReader::new(stdout).split(b'\n') {
                let Ok(line) = line else { break };
                let line = String::from_utf8_lossy(&line);
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(&line) {
                    Ok(value) => on_line(value),
                    Err(_) => log(&format!("engine {api_command}: not JSON: {line}")),
                }
            }
        }
        let code = child.wait().ok().and_then(|status| status.code());
        let err = stderr.and_then(|t| t.join().ok()).unwrap_or_default();
        if !err.trim().is_empty() {
            log(&format!("engine {api_command} stderr:\n{err}"));
        }
        let tail: String = err.chars().rev().take(1500).collect::<Vec<_>>().into_iter().rev().collect();
        Ok((code, tail))
    }
}

/// This program. A test is not WaveForm.exe: it uses the one Cargo builds beside it (`tests/engine_process.rs` has it
/// built), or that of the installed copy WAVEFORM_TEST_ROOT names.
fn program() -> Option<PathBuf> {
    let this = std::env::current_exe().ok()?;
    if !cfg!(test) {
        return Some(this);
    }
    let built = this.parent()?.parent()?.join("WaveForm.exe");
    Some(std::env::var_os("WAVEFORM_TEST_ROOT").map(|root| PathBuf::from(root).join("WaveForm.exe")).filter(|p| p.is_file()).unwrap_or(built))
}

/// How much of an engine command's stderr is kept: its end, where the reason of a crash is.
pub const STDERR_KEPT: usize = 64 * 1024;

/// What a child wrote to `pipe` until it closed: its last `keep` bytes.
///
/// Read with `read`, never `read_to_end`. On Windows std reads a child pipe's `read_to_end` synchronously
/// (`Handle::read_to_end`) from a handle std opened for asynchronous I/O, and when that read is still pending after its
/// wait it ends the whole process: "fatal runtime error: I/O error: operation failed to complete synchronously", the
/// 0xC0000409 crash of WaveForm 0.1.0.11 and 0.1.0.12 on a user's PC a minute or so into every render (found from the
/// crash offset in their report). `read` takes std's asynchronous path for these pipes (ReadFileEx), which is safe.
pub fn read_tail(pipe: &mut impl Read, keep: usize) -> String {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > 2 * keep {
                    bytes.drain(..bytes.len() - keep);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    if bytes.len() > keep {
        bytes.drain(..bytes.len() - keep);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Appends to %LOCALAPPDATA%\WaveForm\engine.log. Past 1 MB its oldest half goes: what led up to a crash stays.
pub fn log(text: &str) {
    let path = crate::cache::data_dir().join("engine.log");
    let _ = std::fs::create_dir_all(crate::cache::data_dir());
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20)
        && let Ok(bytes) = std::fs::read(&path)
    {
        let half = bytes.len() / 2;
        let from = bytes[half..].iter().position(|&b| b == b'\n').map_or(half, |i| half + i + 1);
        let _ = std::fs::write(&path, &bytes[from..]);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{text}");
    }
}

/// Waits (at most `limit`) until the writer has done every task sent before this call.
fn wait_for(writer: &Sender<Task>, limit: Duration) -> bool {
    let (done, wait) = std::sync::mpsc::channel::<()>();
    let marker: Task = Box::new(move || {
        let _ = done.send(());
    });
    writer.send(marker).is_ok() && wait.recv_timeout(limit).is_ok()
}

/// Why what depends on the saves asked for before it was not begun.
const STILL_SAVING: &str = "What you changed last is still being saved. Try again in a moment.";

/// What a command said: its last line, or why there is none.
fn said(outcome: Result<(Option<i32>, String), String>, line: Option<Value>) -> Result<Value, String> {
    match (outcome, line) {
        (Ok(_), Some(line)) => match error_message(&line) {
            Some(message) => Err(message),
            None => Ok(line),
        },
        (Ok((_, tail)), None) => Err(format!("The engine stopped without an answer.\n{}", tail.trim())),
        (Err(message), _) => Err(message),
    }
}

/// One command from its start to its answer.
fn answer(location: &Location, api_command: &str, request: &Value) -> Result<Value, String> {
    let job = Job::new().ok_or("Windows refused to make a job object for the engine.")?;
    let mut last = None;
    let outcome = location.run(api_command, Some(request), &job, &mut |line| last = Some(line));
    said(outcome, last)
}

/// The message the engine gives for a refused request (`{"event":"error","message":...}`).
fn error_message(value: &Value) -> Option<String> {
    (value.get("event").and_then(Value::as_str) == Some("error"))
        .then(|| value.get("message").and_then(Value::as_str).unwrap_or("The engine refused the request.").to_string())
}

#[derive(Clone)]
pub struct StillItem {
    pub set: Set,
    pub at: String,
    pub out: PathBuf,
    /// The song's own colours to draw it with (null: none), whether saved yet or not.
    pub colors: Option<Value>,
}

impl StillItem {
    /// As the engine is asked for it, also for the live preview.
    pub fn asked(&self) -> Value {
        let mut item = json!({"look": self.set.look, "at": self.at, "out": self.out, "colors": self.colors});
        for (key, value) in [("drop_look", &self.set.drop), ("ring", &self.set.ring), ("drop_ring", &self.set.drop_ring)] {
            if let Some(value) = value {
                item[key] = json!(value);
            }
        }
        if self.set.is_story() {
            item["parts"] = json!(self.set.parts);
        }
        item
    }
}

#[derive(Default)]
struct LaneState {
    /// The engine is being dropped: the lane's thread ends.
    stopped: bool,
    generation: u64,
    song: String,
    queue: Vec<StillItem>,
}

struct Lane {
    state: Mutex<LaneState>,
    wake: Condvar,
    /// The job of the batch in flight, while it is: another song asked for meanwhile ends it (and its process).
    running: Mutex<Option<Arc<Job>>>,
    /// The jobs of the lane's processes (the one at work and the spare), busy or not: Stop ends them all.
    processes: Mutex<Vec<Arc<Job>>>,
}

type Task = Box<dyn FnOnce() + Send>;

pub struct Engine {
    pub location: Location,
    tx: Sender<Msg>,
    ctx: egui::Context,
    render_job: Arc<Mutex<Option<Arc<Job>>>>,
    /// The timing by listening under way (`time_lyrics`), for its Stop.
    listen_job: Arc<Mutex<Option<Arc<Job>>>>,
    lane: Arc<Lane>,
    /// Everything that writes user.json, and the timeline that reads it, runs here one at a time in
    /// the order it was asked for: two saves never race, and a read sees every save before it.
    writer: Sender<Task>,
    /// How long what reads user.json waits for the saves asked for before it. Each takes a moment.
    patience: Duration,
}

impl Engine {
    pub fn new(location: Location, tx: Sender<Msg>, ctx: egui::Context) -> Engine {
        let lane = Arc::new(Lane { state: Mutex::new(LaneState::default()), wake: Condvar::new(), running: Mutex::new(None), processes: Mutex::default() });
        let (writer, tasks) = std::sync::mpsc::channel::<Task>();
        std::thread::spawn(move || {
            for task in tasks {
                task();
            }
        });
        let engine = Engine { location, tx, ctx, render_job: Arc::default(), listen_job: Arc::default(), lane, writer, patience: Duration::from_secs(30) };
        engine.start_lane();
        engine
    }

    /// Waits (at most `limit`) until every save asked for so far has been written.
    pub fn wait_for_writes(&self, limit: Duration) -> bool {
        wait_for(&self.writer, limit)
    }

    /// An engine of its own for the live preview: it draws a look while its song plays (live.rs).
    pub fn live(&self) -> Result<Show, String> {
        let (writer, patience) = (self.writer.clone(), self.patience);
        Show::start(self.location.command("play"), self.ctx.clone(), move || {
            wait_for(&writer, patience);
        })
    }

    fn sender(&self) -> impl Fn(Msg) + Send + 'static {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        move |msg| {
            let _ = tx.send(msg);
            ctx.request_repaint();
        }
    }

    /// A one-shot command on its own thread, or in the writer's line for the commands that touch user.json.
    fn call(
        &self,
        api_command: &'static str,
        request: Option<Value>,
        mut on_line: impl FnMut(Value) + Send + 'static,
        done: impl FnOnce(Result<(Option<i32>, String), String>) + Send + 'static,
    ) {
        let location = self.location.clone();
        // A song's lyrics switched on or off is a write to user.json: in turn with the settings. A timing by hand goes
        // in turn too, so that the saves arrive in order and flush_saves waits for them. Timing by listening takes
        // minutes, so that runs on its own.
        let writes_user = matches!(api_command, "settings" | "drops")
            || (api_command == "colors" && request.as_ref().is_some_and(|r| r.get("set").is_some()))
            || (api_command == "lyrics"
                && request.as_ref().is_some_and(|r| ["on", "style", "skip_parens", "timing", "forget_timing"].iter().any(|k| r.get(*k).is_some())));
        let task = move |saved: bool| {
            // Where footage is missing depends on what is being saved: an answer from before that would be taken for one after it.
            if !saved && api_command == "footage" {
                done(Err(STILL_SAVING.into()));
                return;
            }
            let Some(job) = Job::new() else {
                done(Err("Windows refused to make a job object for the engine.".into()));
                return;
            };
            done(location.run(api_command, request.as_ref(), &job, &mut on_line));
        };
        if writes_user {
            let _ = self.writer.send(Box::new(move || task(true)));
        } else if matches!(api_command, "timeline" | "lyrics" | "colors" | "footage") {
            // It reads user.json, so it waits for the saves asked for before it; but a first analysis takes 10 to
            // 20 s, so it runs beside the writer, not in it, and never holds up a save. So do the lyrics asked for
            // (a read right after a timing was saved by hand must see it) and given or timed by listening (minutes),
            // which must not run while a timing by hand is being written.
            let (writer, patience) = (self.writer.clone(), self.patience);
            std::thread::spawn(move || task(wait_for(&writer, patience)));
        } else {
            std::thread::spawn(move || task(true));
        }
    }

    pub fn info(&self, saves: u64) {
        let send = self.sender();
        let first: Arc<Mutex<Option<Value>>> = Arc::default();
        let keep = first.clone();
        self.call(
            "info",
            None,
            move |line| {
                if let Ok(mut slot) = keep.lock() {
                    slot.get_or_insert(line);
                }
            },
            move |outcome| {
                let line = first.lock().ok().and_then(|mut slot| slot.take());
                let result = match (outcome, line) {
                    (Ok(_), Some(line)) if error_message(&line).is_some() => Err(error_message(&line).unwrap_or_default()),
                    (Ok(_), Some(line)) => {
                        serde_json::from_value::<Info>(line).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))
                    }
                    (Ok((_, tail)), None) => Err(format!("The engine stopped without an answer.\n{}", tail.trim())),
                    (Err(message), _) => Err(message),
                };
                send(Msg::Info { saves, result });
            },
        );
    }

    /// Saves the whole settings object (user.json); the answer is what is now in force.
    pub fn save_settings(&self, settings: Value) {
        let send = self.sender();
        let answer: Arc<Mutex<Option<Value>>> = Arc::default();
        let keep = answer.clone();
        self.call(
            "settings",
            Some(settings),
            move |line| {
                if let Ok(mut slot) = keep.lock() {
                    *slot = Some(line);
                }
            },
            move |outcome| {
                let line = answer.lock().ok().and_then(|mut slot| slot.take());
                let result = match (outcome, line) {
                    (Ok(_), Some(line)) => match error_message(&line) {
                        Some(message) => Err(message),
                        None => Ok(line.get("settings").cloned().unwrap_or(Value::Null)),
                    },
                    (Ok((_, tail)), None) => Err(format!("The settings were not saved.\n{}", tail.trim())),
                    (Err(message), _) => Err(message),
                };
                send(Msg::Settings(result));
            },
        );
    }

    /// One command whose answer is its last line; an engine refusal comes back as Err.
    fn ask(&self, api_command: &'static str, request: Value, reply: impl FnOnce(Result<Value, String>) -> Msg + Send + 'static) {
        self.ask_with_progress(api_command, request, |_| {}, reply);
    }

    /// `ask`, for a command that says how far it is first (`{"event": "progress", ...}` lines go to `progress`).
    fn ask_with_progress(
        &self,
        api_command: &'static str,
        request: Value,
        mut progress: impl FnMut(&Value) + Send + 'static,
        reply: impl FnOnce(Result<Value, String>) -> Msg + Send + 'static,
    ) {
        let send = self.sender();
        let last: Arc<Mutex<Option<Value>>> = Arc::default();
        let keep = last.clone();
        self.call(
            api_command,
            Some(request),
            move |line| {
                if line.get("event").and_then(Value::as_str) == Some("progress") {
                    progress(&line);
                } else if let Ok(mut slot) = keep.lock() {
                    *slot = Some(line);
                }
            },
            move |outcome| {
                let line = last.lock().ok().and_then(|mut slot| slot.take());
                send(reply(said(outcome, line)));
            },
        );
    }

    /// What the drop timeline shows for one song.
    pub fn timeline(&self, song: &str) {
        let title = song.to_string();
        self.ask("timeline", json!({"song": song, "points": 2400}), move |result| Msg::Timeline {
            song: title,
            result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
        });
    }

    /// Saves one song's drops by ear (None: back to config.toml's list or the finder), with the snapshot of the drops in
    /// it that are still the finder's own (`model::Kept` as JSON; the engine keeps it for `file`, the song file the
    /// timeline was read from, or the song file now when none is given).
    pub fn save_drops(&self, song: &str, drops: Option<Vec<Value>>, kept: Vec<Value>, file: Option<String>) {
        let title = song.to_string();
        self.ask("drops", json!({"song": song, "drops": drops, "kept": kept, "file": file}), move |result| Msg::Drops { song: title, result });
    }

    /// What a song's colours start from (its cover's, the channel's, the palettes) and its own as saved.
    pub fn colors(&self, song: &str) {
        let title = song.to_string();
        self.ask("colors", json!({"song": song}), move |result| Msg::Colors {
            song: title,
            result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
        });
    }

    /// Saves a song's own colours (None: none, each look's own again).
    pub fn save_colors(&self, song: &str, own: Option<Value>) {
        let title = song.to_string();
        self.ask("colors", json!({"song": song, "set": own}), move |result| Msg::ColorsSaved { song: title, result });
    }

    /// What the videos are that a song has for its picture in the look "Footage" (`footage`), and where a video of `quality`
    /// with `look`, which shows them, would have none; with `set` the song gets these. To read them takes seconds, minutes for a
    /// long one on a slow drive, and other saves do not wait for that: only what is written down goes in turn with them.
    pub fn footage(&self, song: &str, look: &Set, quality: &str, set: Option<&[Piece]>, turn: u64) {
        let mut request = json!({"song": song, "look": look.look, "drop_look": look.drop, "parts": look.parts, "quality": quality});
        let title = song.to_string();
        let msg = move |saved: bool, result: Result<Value, String>| Msg::Footage {
            song: title,
            turn,
            saved,
            result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
        };
        let Some(pieces) = set else {
            self.ask("footage", request, move |result| msg(false, result));
            return;
        };
        let write = json!({"song": song, "set": waveform_engine::footage::kept(pieces), "checked": true});
        (request["set"], request["check"]) = (write["set"].clone(), json!(true));
        let (send, location, writer, patience) = (self.sender(), self.location.clone(), self.writer.clone(), self.patience);
        std::thread::spawn(move || {
            if !wait_for(&writer, patience) {
                send(msg(true, Err(STILL_SAVING.into())));
                return;
            }
            let written = |location: Location| {
                let (done, wait) = std::sync::mpsc::channel();
                let task: Task = Box::new(move || {
                    let _ = done.send(answer(&location, "footage", &write));
                });
                let _ = writer.send(task);
                wait.recv().unwrap_or_else(|_| Err("WaveForm was closing.".into()))
            };
            let result = answer(&location, "footage", &request).and_then(|told| written(location).map(|_| told));
            send(msg(true, result));
        });
    }

    /// Which graphics card encoder works on this PC, for Settings' Encoding choice (`encoders`: a test encode each).
    pub fn encoders(&self) {
        self.ask("encoders", json!({}), |result| {
            Msg::Encoders(result.map(|v| v.get("gpu").and_then(|g| g.get("maker")).and_then(Value::as_str).map(str::to_string)))
        });
    }

    /// A song's lyrics as they stand, after `change` (`{"text"}`, `{"on"}`, `{"time": true}` or nothing: see
    /// `engine/src/lyric_sheet.rs`). A timing says how far it is as `Msg::LyricsProgress`.
    pub fn lyrics(&self, song: &str, change: Value) {
        let mut request = json!({"song": song});
        if let (Some(r), Value::Object(c)) = (request.as_object_mut(), change) {
            r.extend(c);
        }
        let (title, for_progress) = (song.to_string(), song.to_string());
        let send = self.sender();
        self.ask_with_progress(
            "lyrics",
            request,
            move |line| send(Msg::LyricsProgress { song: for_progress.clone(), frac: line.get("frac").and_then(Value::as_f64).unwrap_or(0.0) }),
            move |result| Msg::Lyrics {
                song: title,
                result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
            },
        );
    }

    /// Saves a timing set by hand (`{"timing": {"lines": [...]}}`); the answer comes as `Msg::LyricTiming`.
    pub fn save_lyric_timing(&self, song: &str, lines: Value) {
        let title = song.to_string();
        self.ask("lyrics", json!({"song": song, "timing": {"lines": lines}}), move |result| Msg::LyricTiming {
            song: title,
            result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
        });
    }

    /// The timing by hand goes and the one before it comes back (`{"forget_timing": true}`): what the editor sends when
    /// its lines came back to a timing that was not by hand. In turn with the saves; the answer is `Msg::LyricTiming`.
    pub fn forget_lyric_timing(&self, song: &str) {
        let title = song.to_string();
        self.ask("lyrics", json!({"song": song, "forget_timing": true}), move |result| Msg::LyricTiming {
            song: title,
            result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
        });
    }

    /// Times a song's lyrics by listening (`{"time": true}`): a minute or two, `Msg::LyricsProgress` on the way, the
    /// answer as `Msg::Lyrics`. `stop_listening` ends it; its answer is then `Err(STOPPED)`. Like the other lyrics
    /// requests it waits for the saves asked for before it, and runs beside them.
    pub fn time_lyrics(&self, song: &str) {
        let send = self.sender();
        let Some(job) = Job::new().map(Arc::new) else {
            send(Msg::Lyrics { song: song.to_string(), result: Err("Windows refused to make a job object for the engine.".into()) });
            return;
        };
        if let Ok(mut slot) = self.listen_job.lock() {
            *slot = Some(job.clone());
        }
        let (location, slot, writer) = (self.location.clone(), self.listen_job.clone(), self.writer.clone());
        let (title, request) = (song.to_string(), json!({"song": song, "time": true}));
        std::thread::spawn(move || {
            wait_for(&writer, Duration::from_secs(30));
            let mut last: Option<Value> = None;
            let outcome = {
                let mut on_line = |line: Value| {
                    if line.get("event").and_then(Value::as_str) == Some("progress") {
                        send(Msg::LyricsProgress { song: title.clone(), frac: line.get("frac").and_then(Value::as_f64).unwrap_or(0.0) });
                    } else {
                        last = Some(line);
                    }
                };
                location.run("lyrics", Some(&request), &job, &mut on_line)
            };
            if let Ok(mut held) = slot.lock()
                && held.as_ref().is_some_and(|h| Arc::ptr_eq(h, &job))
            {
                *held = None;
            }
            let result = if job.killed() {
                Err(STOPPED.to_string())
            } else {
                match (outcome, last) {
                    (Ok(_), Some(line)) => match error_message(&line) {
                        Some(message) => Err(message),
                        None => Ok(line),
                    },
                    (Ok((_, tail)), None) => Err(format!("The engine stopped without an answer.\n{}", tail.trim())),
                    (Err(message), _) => Err(message),
                }
            };
            send(Msg::Lyrics {
                song: title,
                result: result.and_then(|v| serde_json::from_value(v).map(Box::new).map_err(|e| format!("The engine's answer was not understood: {e}"))),
            });
        });
    }

    /// Ends the timing by listening under way: the engine, ffmpeg and the model's work with them. Nothing was written: the
    /// LRC is written at the end only.
    pub fn stop_listening(&self) {
        if let Some(job) = self.listen_job.lock().ok().and_then(|slot| slot.clone()) {
            job.kill();
        }
    }

    /// Whether the speech model (that times lyrics) is here; with `fetch`, downloads it first.
    pub fn speech(&self, fetch: bool) {
        let send = self.sender();
        self.ask_with_progress(
            "speech",
            json!({"fetch": fetch}),
            move |line| {
                let n = |k: &str| line.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                send(Msg::SpeechProgress { done: n("done"), total: n("total") });
            },
            Msg::Speech,
        );
    }

    /// Whether the model that tells drums from other sounds is here; with `fetch`, downloads it first.
    pub fn drums(&self, fetch: bool) {
        let send = self.sender();
        self.ask_with_progress(
            "drums",
            json!({"fetch": fetch}),
            move |line| {
                let n = |k: &str| line.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                send(Msg::DrumsProgress { done: n("done"), total: n("total") });
            },
            Msg::Drums,
        );
    }

    /// How much an older WaveForm's speech files take; with `delete`, once they are gone.
    pub fn old_speech(&self, delete: bool) {
        let send = self.sender();
        std::thread::spawn(move || {
            let speech = crate::cache::data_dir().join("speech");
            if delete {
                crate::cache::delete_old_speech(&speech);
            }
            send(Msg::OldSpeech(crate::cache::old_speech_bytes(&speech)));
        });
    }

    /// A stretch of the song as a WAV file, to listen to.
    pub fn audio(&self, song: &str, start: f64, seconds: f64, out: &Path) {
        let asked = out.to_path_buf();
        self.ask("audio", json!({"song": song, "start": start, "seconds": seconds, "out": out}), move |result| Msg::Audio {
            out: asked,
            result: result
                .map(|v| (PathBuf::from(v.get("path").and_then(Value::as_str).unwrap_or_default()), v.get("start").and_then(Value::as_f64).unwrap_or(start))),
        });
    }

    /// Every song's cover as a small JPEG in `dir` (the engine skips the ones already there).
    pub fn covers(&self, dir: &Path) {
        let (send, done) = (self.sender(), self.sender());
        let _ = std::fs::create_dir_all(dir);
        self.call(
            "covers",
            Some(json!({"out_dir": dir, "size": 96})),
            move |line| {
                if let Some(title) = line.get("title").and_then(Value::as_str) {
                    let path = line.get("path").and_then(Value::as_str).map(PathBuf::from);
                    send(Msg::Cover { title: title.to_string(), path });
                }
            },
            move |_| done(Msg::CoversDone),
        );
    }

    /// Forgets queued pictures that are no longer wanted (their key changed: a setting or the song's drops).
    pub fn keep_stills(&self, wanted: &HashSet<PathBuf>) {
        if let Ok(mut state) = self.lane.state.lock() {
            state.queue.retain(|item| wanted.contains(&item.out));
        }
    }

    pub fn rendering(&self) -> bool {
        self.render_job.lock().is_ok_and(|job| job.is_some())
    }

    /// Starts render number `run`. It begins once every save asked for before it is written, so the
    /// engine reads the settings and drops the window shows, and it does not begin when they are not.
    pub fn render(&self, run: u64, job_request: Value) {
        let Some(job) = Job::new().map(Arc::new) else {
            (self.sender())(Msg::RenderExited { run, code: None, log: "Windows refused to make a job object for the engine.".into() });
            return;
        };
        if let Ok(mut slot) = self.render_job.lock() {
            *slot = Some(job.clone());
        }
        let (send, location, slot, writer, patience) = (self.sender(), self.location.clone(), self.render_job.clone(), self.writer.clone(), self.patience);
        std::thread::spawn(move || {
            let finished = || {
                if let Ok(mut slot) = slot.lock()
                    && slot.as_ref().is_some_and(|held| Arc::ptr_eq(held, &job))
                {
                    *slot = None;
                }
            };
            if !wait_for(&writer, patience) {
                finished();
                let message = "What you changed last is still being saved, so the render was not started. Press Render again in a moment.".into();
                send(Msg::Render { run, event: Event::Error { message } });
                send(Msg::RenderExited { run, code: None, log: String::new() });
                return;
            }
            let mut on_line = |line: Value| match serde_json::from_value::<Event>(line.clone()) {
                Ok(event) => {
                    // Every event but progress goes to engine.log: what ran, with which look and drops.
                    if !matches!(event, Event::Progress { .. }) {
                        log(&format!("render: {line}"));
                    }
                    send(Msg::Render { run, event })
                }
                Err(_) => log(&format!("render: unknown line {line}")),
            };
            let outcome = location.run("render", Some(&job_request), &job, &mut on_line);
            finished();
            let (code, log) = outcome.unwrap_or_else(|message| (None, message));
            send(Msg::RenderExited { run, code, log });
        });
    }

    /// Ends the render: the engine, ffmpeg and anything else in its job. What was made stays in a folder beside
    /// the videos (`waveform_engine::pieces`), and the next render of that song goes on from there.
    pub fn stop(&self) {
        if let Some(job) = self.render_job.lock().ok().and_then(|slot| slot.clone()) {
            job.kill();
        }
    }

    /// Ends everything the app started (before an update installs over the engine).
    pub fn stop_all(&self) {
        self.stop();
        self.stop_stills();
        self.stop_listening();
    }

    /// Drops the pictures queued and the batch in progress, and ends the lane's processes, busy or not (an update is
    /// about to replace the engine; the app closes).
    pub fn stop_stills(&self) {
        if let Ok(mut state) = self.lane.state.lock() {
            state.queue.clear();
            state.generation += 1;
        }
        if let Some(job) = self.lane.running.lock().ok().and_then(|slot| slot.clone()) {
            job.kill();
        }
        if let Ok(jobs) = self.lane.processes.lock() {
            for job in jobs.iter() {
                job.kill();
            }
        }
    }

    /// stop_all, and the picture lane's thread ends: for an engine that is replaced or closed.
    pub fn shut_down(&self) {
        self.stop_all();
        if let Ok(mut state) = self.lane.state.lock() {
            state.stopped = true;
        }
        self.lane.wake.notify_all();
    }

    /// Asks for pictures of one song. Another song than last time drops the queue and the batch
    /// in progress (with its process; an idle one stays and takes the new song). Each picture comes back as `Msg::Still`.
    pub fn stills(&self, song: &str, items: Vec<StillItem>) {
        let Ok(mut state) = self.lane.state.lock() else { return };
        if state.song != song {
            state.song = song.to_string();
            state.queue.clear();
            state.generation += 1;
            if let Some(job) = self.lane.running.lock().ok().and_then(|slot| slot.clone()) {
                job.kill();
            }
        }
        for item in items {
            if !state.queue.iter().any(|queued| queued.out == item.out) {
                state.queue.push(item);
            }
        }
        self.lane.wake.notify_one();
    }

    fn start_lane(&self) {
        let (lane, location, send) = (self.lane.clone(), self.location.clone(), self.sender());
        std::thread::spawn(move || {
            // The engine process at work, kept from one batch to the next and from one song to the next while it is not
            // busy (StillServer), and a spare, ready (warmed) for when the one at work must go: another song asked for
            // while it was busy with the last one.
            let mut server: Option<StillServer> = None;
            // Started with the engine, so it gets ready (the graphics, the scenes compiled) while the window
            // reads the song list: the first pictures asked for do not wait for all that.
            let mut spare: Option<StillServer> = StillServer::start_in(&lane, &location);
            loop {
                let next = {
                    let Ok(mut state) = lane.state.lock() else { return };
                    loop {
                        if state.stopped {
                            break Next::Stop;
                        }
                        if !state.queue.is_empty() {
                            break Next::Batch(state.generation, state.song.clone(), std::mem::take(&mut state.queue));
                        }
                        if server.is_none() && spare.is_none() {
                            let Ok(woken) = lane.wake.wait(state) else { return };
                            state = woken;
                        } else {
                            let Ok((woken, timeout)) = lane.wake.wait_timeout(state, LANE_IDLE) else { return };
                            state = woken;
                            if timeout.timed_out() && state.queue.is_empty() && !state.stopped {
                                break Next::Idle;
                            }
                        }
                    }
                };
                let (generation, song, items) = match next {
                    Next::Stop => return, // the processes go with `server` and `spare`
                    Next::Idle => {
                        end_server(&lane, &mut server);
                        end_server(&lane, &mut spare);
                        continue;
                    }
                    Next::Batch(generation, song, items) => (generation, song, items),
                };
                // One that has ended (killed for a newer song while busy, by stop_stills, or failed) goes; the spare
                // takes the work, else a new one starts.
                if server.as_mut().is_some_and(|s| !s.alive()) {
                    end_server(&lane, &mut server);
                }
                if spare.as_mut().is_some_and(|s| !s.alive()) {
                    end_server(&lane, &mut spare);
                }
                let wanted = || lane.state.lock().is_ok_and(|s| s.generation == generation);
                if server.is_none() && wanted() {
                    server = spare.take().or_else(|| StillServer::start_in(&lane, &location));
                }
                let request = json!({
                    "song": song, "width": 640, "height": 360,
                    "items": items.iter().map(StillItem::asked).collect::<Vec<_>>(),
                });
                let mut answered = Vec::new();
                let mut whole = false;
                if let Some(s) = server.as_mut().filter(|_| wanted()) {
                    let job = s.job.clone();
                    if let Ok(mut slot) = lane.running.lock() {
                        *slot = Some(job.clone());
                    }
                    let mut on_line = |line: Value| {
                        let out = line.get("out").or_else(|| line.get("path")).and_then(Value::as_str).map(PathBuf::from);
                        let ok = line.get("path").is_some_and(|p| !p.is_null());
                        // A failed picture names no path: it is the first item not answered yet. A failed request (the song
                        // cannot be read) answers none.
                        let item = match out {
                            Some(out) => items.iter().find(|i| i.out == out),
                            None if line.get("event").is_some() => None,
                            None => items.iter().find(|i| !answered.contains(&i.out)),
                        };
                        if let Some(item) = item {
                            answered.push(item.out.clone());
                            send(Msg::Still { out: item.out.clone(), ok });
                        }
                        if lane.state.lock().is_ok_and(|s| s.generation != generation) {
                            job.kill();
                        }
                    };
                    whole = s.batch(&request, &mut on_line);
                    if let Ok(mut slot) = lane.running.lock() {
                        *slot = None;
                    }
                }
                if !whole {
                    end_server(&lane, &mut server); // it ended part way: the spare, or another, takes the next batch
                }
                // Whatever the batch did not answer (a stopped batch, a song that could not be read).
                for item in items.iter().filter(|i| !answered.contains(&i.out)) {
                    send(Msg::Still { out: item.out.clone(), ok: false });
                }
                // A spare made ready meanwhile, once the batch the window waited for is done (not beside it). Not after a
                // stop, which may come as the batch ends, and has killed what there was by then.
                if whole && spare.is_none() && wanted() {
                    spare = StillServer::start_in(&lane, &location);
                    if !wanted() {
                        end_server(&lane, &mut spare);
                    }
                }
            }
        });
    }
}

/// How long the picture lane keeps its engine processes after its last picture: each holds a song (a few hundred MB)
/// and a graphics context.
const LANE_IDLE: Duration = Duration::from_secs(90);

/// What the picture lane does next.
enum Next {
    Batch(u64, String, Vec<StillItem>),
    /// Nothing asked for in LANE_IDLE: the processes go.
    Idle,
    /// The engine is being dropped.
    Stop,
}

/// One of the picture lane's engine processes (`stills`), kept from one batch to the next and from song to song: a
/// batch then costs what its pictures cost (tens of ms each), not the engine's start, the scenes' compiling
/// (a tenth of a second to more than half a second each) and the pictures of the cover (a second or two, once a song).
/// It gets itself ready meanwhile (`engine/src/still.rs`). In its own Job Object: another song asked for while it is busy,
/// Stop and the app's end kill it there.
struct StillServer {
    job: Arc<Job>,
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    lines: std::io::Split<BufReader<std::process::ChildStdout>>,
    stderr: Option<std::thread::JoinHandle<String>>,
}

impl StillServer {
    fn start(location: &Location) -> Result<StillServer, String> {
        let job = Job::new().map(Arc::new).ok_or("Windows refused to make a job object for the engine.")?;
        let mut child = location.command("stills").spawn().map_err(|e| format!("The engine could not start: {e}"))?;
        job.assign(&child);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            job.kill();
            let _ = child.wait();
            return Err("the engine's pipes could not be opened".into());
        };
        let stderr = child.stderr.take().map(|mut pipe| std::thread::spawn(move || read_tail(&mut pipe, STDERR_KEPT)));
        Ok(StillServer { job, child, stdin: Some(stdin), lines: BufReader::new(stdout).split(b'\n'), stderr })
    }

    /// start(), its job listed in the lane's (Stop ends it), or None when it could not start (said in engine.log).
    fn start_in(lane: &Lane, location: &Location) -> Option<StillServer> {
        match StillServer::start(location) {
            Ok(started) => {
                if let Ok(mut jobs) = lane.processes.lock() {
                    jobs.push(started.job.clone());
                }
                Some(started)
            }
            Err(message) => {
                log(&format!("engine stills: {message}"));
                None
            }
        }
    }

    /// Not killed and still running.
    fn alive(&mut self) -> bool {
        !self.job.killed() && matches!(self.child.try_wait(), Ok(None))
    }

    /// Sends one batch (a `still` request, one line) and hands each answer to `on_line`. True when the engine answered
    /// it to its end; false when the process ended (stopped, or failed): it takes no more.
    fn batch(&mut self, request: &Value, on_line: &mut dyn FnMut(Value)) -> bool {
        let Some(stdin) = self.stdin.as_mut() else { return false };
        if stdin.write_all(format!("{request}\n").as_bytes()).and_then(|()| stdin.flush()).is_err() {
            return false;
        }
        // By bytes, as Location::run reads: a line that is not UTF-8 must not end the reading.
        for line in &mut self.lines {
            let Ok(line) = line else { return false };
            let line = String::from_utf8_lossy(&line);
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(&line) {
                Ok(value) if value.get("event").and_then(Value::as_str) == Some("batch") => return true,
                Ok(value) => on_line(value),
                Err(_) => log(&format!("engine stills: not JSON: {line}")),
            }
        }
        false
    }
}

impl Drop for StillServer {
    /// Its end: stdin closed (where the engine stops), and anything left of it killed with its job.
    fn drop(&mut self) {
        drop(self.stdin.take());
        self.job.kill();
        let _ = self.child.wait();
        if let Some(err) = self.stderr.take().and_then(|t| t.join().ok()).filter(|e| !e.trim().is_empty()) {
            log(&format!("engine stills stderr:\n{err}"));
        }
    }
}

/// Ends one of the lane's processes, if there is one, and lets go of its job.
fn end_server(lane: &Lane, server: &mut Option<StillServer>) {
    if let Some(ended) = server.take() {
        if let Ok(mut slot) = lane.running.lock()
            && slot.as_ref().is_some_and(|job| Arc::ptr_eq(job, &ended.job))
        {
            *slot = None;
        }
        if let Ok(mut jobs) = lane.processes.lock() {
            jobs.retain(|job| !Arc::ptr_eq(job, &ended.job));
        }
        drop(ended);
    }
}

#[cfg(test)]
pub mod tests {
    //! These render (draft, two short synthetic songs, into a temp folder) and are ignored by
    //! default: `cargo test -- --ignored`. WAVEFORM_TEST_ROOT picks an installed copy, to prove it carries all it
    //! needs; the default is this project.
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    /// One of these tests at a time: they count the engine's processes, which are all children of the one test program.
    static TURN: Mutex<()> = Mutex::new(());

    pub fn turn() -> std::sync::MutexGuard<'static, ()> {
        TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn root() -> PathBuf {
        std::env::var_os("WAVEFORM_TEST_ROOT").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
    }

    /// The same with a folder of its own for the engine, for what is kept in user.json.
    pub fn setup_apart(name: &str) -> (Engine, std::sync::mpsc::Receiver<Msg>, PathBuf) {
        let (old, _, dir) = setup(name);
        old.shut_down();
        let apart = dir.join("root");
        fn copy(from: &std::path::Path, to: &std::path::Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                let (from, to) = (entry.path(), to.join(entry.file_name()));
                if from.is_dir() {
                    copy(&from, &to)
                } else {
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        }
        for folder in ["shaders", "assets"] {
            copy(&root().join(folder), &apart.join(folder));
        }
        for file in ["config.toml", "palettes.json"] {
            std::fs::copy(root().join(file), apart.join(file)).unwrap();
        }
        let (tx, rx) = channel();
        (Engine::new(Location::at(&apart).expect("an engine folder"), tx, egui::Context::default()), rx, dir)
    }

    pub fn setup(name: &str) -> (Engine, std::sync::mpsc::Receiver<Msg>, PathBuf) {
        let location = Location::at(&root()).expect("an engine folder");
        let dir = std::env::temp_dir().join(format!("waveform-engine-test-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("songs")).unwrap();
        song(&dir.join("songs").join("One.wav"), 24);
        song(&dir.join("songs").join("Two.wav"), 40);
        let (tx, rx) = channel();
        (Engine::new(location, tx, egui::Context::default()), rx, dir)
    }

    /// The start of the engine's own test song (`stviz/analyze.py`, `synth_song`): a kick every half second over a tone,
    /// quiet up to 20 s, then loud.
    fn song(path: &Path, seconds: u32) {
        const RATE: u32 = 48_000;
        let samples = (0..seconds * RATE).flat_map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            let since = if t >= 1.0 { t % 0.5 } else { 1.0 };
            let turn = |hz: f64, t: f64| (std::f64::consts::TAU * hz * t).sin();
            let kick = if since < 0.3 { turn(60.0, since) * (-since / 0.04).exp() } else { 0.0 };
            let x = (kick + 0.3 * turn(440.0, t)) * if t >= 20.0 { 1.0 } else { 0.12 };
            [(x.clamp(-1.0, 1.0) * 32767.0) as i16; 2]
        });
        let data: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
        let bytes = |n: u32| n.to_le_bytes();
        let format = [&bytes(16)[..], &[1, 0, 2, 0], &bytes(RATE), &bytes(RATE * 4), &[4, 0, 16, 0]].concat();
        let size = data.len() as u32;
        std::fs::write(path, [b"RIFF", &bytes(36 + size)[..], b"WAVEfmt ", &format, b"data", &bytes(size), &data].concat()).unwrap();
    }

    fn job(dir: &Path, songs: &[&str]) -> Value {
        json!({"songs": songs, "look": "default_v3", "redo": "new", "quality": "draft",
               "settings": {"songs_dir": dir.join("songs"), "output_dir": dir.join("out")}})
    }

    /// An engine that cannot start: what the window does before and after it can be seen.
    pub fn nowhere(tx: Sender<Msg>) -> Engine {
        let root = std::env::temp_dir();
        Engine::new(Location { program: root.join("no such program.exe"), root, ffmpeg_dir: None }, tx, egui::Context::default())
    }

    /// A render reads what was chosen from user.json, so it does not begin while that is not written.
    #[test]
    fn a_render_does_not_begin_before_the_last_change_is_written() {
        let (tx, rx) = channel();
        let mut engine = nowhere(tx);
        let (open, gate) = channel::<()>();
        let held: Task = Box::new(move || {
            let _ = gate.recv();
        });
        engine.writer.send(held).unwrap();
        engine.patience = Duration::from_millis(100);
        engine.render(7, json!({}));
        let next = || rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(next(), Msg::Render { run: 7, event: Event::Error { message } } if message.contains("still being saved")));
        assert!(matches!(next(), Msg::RenderExited { run: 7, code: None, .. }) && !engine.rendering());
        // Nor is it told where footage is missing, or footage saved.
        let look = Set::of("footage");
        for set in [None, Some(&[][..])] {
            engine.footage("One", &look, "draft", set, 1);
            assert!(matches!(next(), Msg::Footage { saved, result: Err(why), .. } if saved == set.is_some() && why == STILL_SAVING));
        }
        // Then it does, and cannot be found.
        drop(open);
        engine.patience = Duration::from_secs(30);
        engine.render(8, json!({}));
        assert!(matches!(next(), Msg::RenderExited { run: 8, log, .. } if log.contains("could not start")));
    }

    /// Where footage is missing depends on what was changed before it, so nothing is told, and nothing saved, while that is not written.
    #[test]
    #[ignore]
    fn footage_is_not_judged_before_the_last_change_is_written() {
        let _turn = turn();
        let (mut engine, rx, dir) = setup_apart("footage-saves");
        let clip = dir.join("clip.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=red:s=64x36:r=30:d=26", "-pix_fmt", "yuv420p"])
            .arg(&clip)
            .status();
        assert!(made.unwrap().success());
        engine.save_settings(json!({"songs_dir": dir.join("songs"), "output_dir": dir.join("out")}));
        assert!(engine.wait_for_writes(Duration::from_secs(30)));
        let kept = || std::fs::read_to_string(dir.join("root").join("user.json")).unwrap();
        let (look, pieces) = (Set::of("footage"), [Piece { file: clip.clone(), at: 0.0 }]);
        // Its answer, and whether that is one to a save.
        let next = || loop {
            if let Msg::Footage { saved, result, .. } = rx.recv_timeout(Duration::from_secs(60)).unwrap() {
                return (saved, result.map(|told| told.footage));
            }
        };
        let (open, gate) = channel::<()>();
        let held: Task = Box::new(move || {
            let _ = gate.recv();
        });
        engine.writer.send(held).unwrap();
        engine.patience = Duration::from_millis(100);
        engine.footage("One", &look, "draft", None, 1);
        assert_eq!(next(), (false, Err(STILL_SAVING.to_string())));
        engine.footage("One", &look, "draft", Some(&pieces), 2);
        assert_eq!(next(), (true, Err(STILL_SAVING.to_string())));
        // Nor is it saved later, when nobody waits for it any more.
        drop(open);
        engine.patience = Duration::from_secs(30);
        assert!(engine.wait_for_writes(Duration::from_secs(30)) && !kept().contains("clip.mp4"));
        engine.footage("One", &look, "draft", Some(&pieces), 3);
        assert_eq!(next(), (true, Ok(pieces.to_vec())));
        assert!(kept().contains("clip.mp4"));
        engine.shut_down();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stderr_keeps_its_end() {
        let text: Vec<u8> = (0..20_000).flat_map(|i| format!("line {i}\n").into_bytes()).collect();
        let kept = read_tail(&mut std::io::Cursor::new(text), 1000);
        assert!(kept.len() <= 1000 && kept.ends_with("line 19999\n"), "{kept}");
    }

    #[test]
    fn a_childs_stderr_is_read_to_the_end() {
        // The way run() reads it (read_tail on a std child pipe), on a child that writes in bursts.
        let mut child = Command::new("cmd")
            .args(["/d", "/c", "for /l %i in (1,1,400) do @echo line %i 1>&2"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let mut pipe = child.stderr.take().unwrap();
        let text = read_tail(&mut pipe, STDERR_KEPT);
        let _ = child.wait();
        assert!(text.contains("line 1 ") && text.trim_end().ends_with("line 400"), "{text}");
    }

    fn events_until_exit(rx: &std::sync::mpsc::Receiver<Msg>, mut on: impl FnMut(&Event)) -> (Vec<String>, Option<i32>) {
        let mut kinds = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(600);
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Msg::Render { event, .. }) => {
                    kinds.push(format!("{event:?}").split([' ', '{', '(']).next().unwrap_or("").to_string());
                    on(&event);
                }
                Ok(Msg::RenderExited { code, .. }) => return (kinds, code),
                _ => {}
            }
        }
        panic!("the render did not end");
    }

    /// The engine's processes and their ffmpeg's: the children of this test, and theirs.
    fn engine_processes() -> Vec<String> {
        let script = format!(
            "$all = Get-CimInstance Win32_Process -Filter \"Name = 'WaveForm.exe' or Name = 'ffmpeg.exe'\"
             $ours = @($all | Where-Object ParentProcessId -eq {})
             @($ours) + @($all | Where-Object {{ $_.ParentProcessId -in $ours.ProcessId }}) | ForEach-Object {{ \"$($_.ProcessId) of $($_.ParentProcessId): $($_.CommandLine)\" }}",
            std::process::id()
        );
        let out = Command::new("powershell").args(["-NoProfile", "-Command", &script]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
    }

    #[test]
    #[ignore]
    fn renders_stops_and_renders_again() {
        let _turn = turn();
        let (engine, rx, dir) = setup("render");
        engine.render(1, job(&dir, &["One"]));
        let (kinds, code) = events_until_exit(&rx, |_| {});
        eprintln!("render: {kinds:?} exit {code:?}");
        assert_eq!(code, Some(0));
        assert_eq!(kinds.first().map(String::as_str), Some("Plan"));
        assert_eq!(kinds.last().map(String::as_str), Some("End"));
        assert!(kinds.iter().any(|k| k == "Progress") && kinds.iter().any(|k| k == "Done"));
        assert!(std::fs::metadata(dir.join("out").join("One.mp4")).unwrap().len() > 10_000);

        // Stop in the middle: nothing of the engine may stay behind, and what was made is kept.
        engine.render(1, job(&dir, &["Two"]));
        let mut stopped = false;
        let (kinds, code) = events_until_exit(&rx, |event| {
            if !stopped && matches!(event, Event::Progress { frame, .. } if *frame > 240.0) {
                engine.stop();
                stopped = true;
            }
        });
        eprintln!("stopped: {kinds:?} exit {code:?}");
        assert!(stopped && !kinds.iter().any(|k| k == "Done"));
        std::thread::sleep(Duration::from_millis(500));
        // The picture lane has its own process, ready for pictures.
        let left = engine_processes();
        assert!(left.len() <= 1, "the engine or ffmpeg left behind: {left:#?}");
        let (video, left) = (dir.join("out").join("Two.mp4"), dir.join("out").join("Two.part"));
        assert!(!video.exists() && left.join("0.mp4").exists(), "a stopped render leaves what it made");

        // The next render of that song goes on from there, and takes the folder away.
        engine.render(1, job(&dir, &["Two"]));
        let mut first = None;
        let (_, code) = events_until_exit(&rx, |event| {
            if let Event::Progress { frame, .. } = event {
                first.get_or_insert(*frame);
            }
        });
        eprintln!("went on from frame {first:?}");
        assert_eq!(code, Some(0));
        assert!(first.is_some_and(|frame| frame > 60.0));
        assert!(video.exists() && !left.exists());

        // Three seconds of it again: a new video beside the first, which stays as it is.
        let before = std::fs::metadata(&video).unwrap().modified().unwrap();
        let settings = job(&dir, &[])["settings"].clone();
        engine.render(1, json!({"songs": ["Two"], "redo": "part", "part": [20.0, 23.0], "settings": settings}));
        let (mut made, mut drawn) = (None, 0.0);
        let (kinds, code) = events_until_exit(&rx, |event| match event {
            Event::Done { path, .. } => made = Some(PathBuf::from(path)),
            Event::Progress { frames, .. } => drawn = *frames,
            _ => {}
        });
        eprintln!("a part again: {kinds:?} exit {code:?}, {drawn} frames, {made:?}");
        assert_eq!(code, Some(0));
        assert!((180.0..=210.0).contains(&drawn), "{drawn} frames at 30 a second");
        assert!(made.is_some_and(|made| made != video && made.exists() && made.with_extension("look.json").exists()));
        assert_eq!(std::fs::metadata(&video).unwrap().modified().unwrap(), before);
        engine.shut_down(); // its picture process would be counted by the next test
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Waits for one Msg::Still per path in `outs` and returns them in the order they came (path, ok).
    fn stills_answered(rx: &std::sync::mpsc::Receiver<Msg>, outs: &[PathBuf]) -> Vec<(PathBuf, bool)> {
        let mut got = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(240);
        while got.len() < outs.len() && Instant::now() < deadline {
            if let Ok(Msg::Still { out, ok }) = rx.recv_timeout(Duration::from_secs(1))
                && outs.contains(&out)
            {
                got.push((out, ok));
            }
        }
        got
    }

    #[test]
    #[ignore]
    fn the_picture_lane_keeps_its_process_for_the_song() {
        let _turn = turn();
        let (engine, rx, dir) = setup("stills");
        let song = |name: &str| dir.join("songs").join(format!("{name}.wav")).to_string_lossy().to_string();
        let item = |look: &str, at: &str, tag: &str| StillItem { set: Set::of(look), at: at.into(), out: dir.join(format!("{tag}.jpg")), colors: None };

        // Two batches of one song: both answered, by one process that stays between them.
        let first = vec![item("emblem", "drop", "a1"), item("ocean", "calm", "a2")];
        let started = Instant::now();
        engine.stills(&song("One"), first.clone());
        let got = stills_answered(&rx, &first.iter().map(|i| i.out.clone()).collect::<Vec<_>>());
        eprintln!("first batch: {got:?} in {:?}", started.elapsed());
        assert!(got.len() == 2 && got.iter().all(|(p, ok)| *ok && p.is_file()));
        let second = vec![item("default_v2", "groove", "a3"), item("nebula", "drop", "a4"), item("no_such_visual", "drop", "a5")];
        let started = Instant::now();
        engine.stills(&song("One"), second.clone());
        let got = stills_answered(&rx, &second.iter().map(|i| i.out.clone()).collect::<Vec<_>>());
        eprintln!("second batch: {got:?} in {:?}", started.elapsed());
        assert_eq!(got.iter().map(|(_, ok)| *ok).collect::<Vec<_>>(), [true, true, false], "a look that does not exist fails alone");
        let lane = engine_processes();
        assert!((1..=2).contains(&lane.len()), "the lane's process and its spare, no more: {lane:#?}");

        // Another song while the process is idle: it takes the song.
        let other = vec![item("emblem", "calm", "b1")];
        let started = Instant::now();
        engine.stills(&song("Two"), other.clone());
        let got = stills_answered(&rx, &[other[0].out.clone()]);
        eprintln!("another song, the process idle: {got:?} in {:?}", started.elapsed());
        assert!(got.len() == 1 && got[0].1, "{got:?}");

        // Another song while it is busy: the batch in progress ends (its pictures are not made), the spare takes the new song.
        std::thread::sleep(Duration::from_secs(8)); // the spare gets ready meanwhile
        let busy: Vec<StillItem> = ["aurora", "blob", "bokeh", "clouds", "cubes", "eclipse", "gridrun", "mandala", "saturn", "skyline"]
            .iter()
            .enumerate()
            .map(|(k, look)| item(look, "drop", &format!("c{k}")))
            .collect();
        engine.stills(&song("Two"), busy.clone());
        std::thread::sleep(Duration::from_millis(150));
        let switched = vec![item("default_v3", "drop", "c99")];
        let started = Instant::now();
        engine.stills(&song("One"), switched.clone());
        let mut outs: Vec<PathBuf> = busy.iter().map(|i| i.out.clone()).collect();
        outs.push(switched[0].out.clone());
        let got = stills_answered(&rx, &outs);
        eprintln!("switched while busy: the new song's picture {:?} after {:?}", got.iter().find(|(p, _)| p == &switched[0].out), started.elapsed());
        assert!(got.iter().any(|(p, ok)| p == &switched[0].out && *ok), "{got:?}");

        // Stopped (an update, the app's end): the next batch starts another process and is answered.
        engine.stop_stills();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(engine_processes(), [""; 0], "Stop ends the lane's processes, the idle ones too");
        let after = vec![item("cubes", "drop", "b2")];
        engine.stills(&song("Two"), after.clone());
        let got = stills_answered(&rx, &[after[0].out.clone()]);
        assert!(got.len() == 1 && got[0].1, "after stop_stills: {got:?}");

        // A song that cannot be read: its pictures fail, and the lane goes on.
        std::fs::write(dir.join("songs").join("Broken.wav"), b"not a wave file").unwrap();
        let broken = vec![item("emblem", "drop", "c1")];
        engine.stills(&song("Broken"), broken.clone());
        let got = stills_answered(&rx, &[broken[0].out.clone()]);
        assert!(got.len() == 1 && !got[0].1, "{got:?}");
        let again = vec![item("emblem", "groove", "c2")];
        engine.stills(&song("One"), again.clone());
        let got = stills_answered(&rx, &[again[0].out.clone()]);
        assert!(got.len() == 1 && got[0].1, "{got:?}");

        engine.shut_down();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(engine_processes(), [""; 0], "the lane's process ends with the engine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The live preview's engine: its pictures come ahead of the song, also after a jump and with another look, and a look
    /// it cannot draw is only that look's end.
    #[test]
    #[ignore]
    fn a_look_plays_to_its_song() {
        let _turn = turn();
        let (engine, _rx, dir) = setup("live");
        engine.shut_down(); // no picture lane beside it
        let show = engine.live().unwrap();
        let song = dir.join("songs").join("Two.wav");
        let look = |look: &str, start: Value| {
            let mut request = json!({"song": song, "item": {"look": look}, "width": 640, "height": 360});
            request.as_object_mut().unwrap().extend(start.as_object().unwrap().clone());
            show.look(request);
        };
        let ready = || {
            let deadline = Instant::now() + Duration::from_secs(90);
            while show.ready().is_none() {
                assert!(show.trouble().is_none() && Instant::now() < deadline, "{:?}", show.trouble());
                std::thread::sleep(Duration::from_millis(5));
            }
            show.ready().unwrap()
        };
        // The pictures shown while the song plays for a second and a half from `at`, and the oldest one's age. A card with
        // nothing else to do shows about 90; one that makes a video meanwhile, a few.
        let play = |at: f64| {
            show.jump(at, true);
            let (began, mut shown, mut oldest) = (Instant::now(), Vec::new(), 0f64);
            while began.elapsed() < Duration::from_millis(1500) {
                let now = at + began.elapsed().as_secs_f64();
                shown.extend(show.take(now).map(|p| p.t));
                if shown.len() > 5 {
                    oldest = oldest.max(now - shown.last().unwrap());
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            (shown, oldest)
        };

        look("emblem", json!({"from": "drop"}));
        let first = ready();
        assert!((first.seconds - 40.0).abs() < 0.1 && first.at < first.drops[0].0 && first.moments.contains_key("calm"), "{first:?}");
        let (shown, oldest) = play(first.at);
        eprintln!("emblem from {:.1} s: {} pictures in 1.5 s, the oldest {:.0} ms old", first.at, shown.len(), oldest * 1000.0);
        assert!(shown.len() > 5 && shown.windows(2).all(|w| w[1] > w[0]));
        let (shown, _) = play(30.0);
        assert!(shown.len() > 5 && (30.0..30.5).contains(&shown[0]), "after a jump: {} pictures from {:?}", shown.len(), shown.first());

        look("no_such_visual", json!({"at": 5.0, "playing": true}));
        let deadline = Instant::now() + Duration::from_secs(30);
        while show.trouble().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(show.trouble().is_some_and(|why| why.contains("no_such_visual")), "{:?}", show.trouble());
        look("ocean", json!({"at": 5.0, "playing": true}));
        assert_eq!(ready().seconds, first.seconds);
        let (shown, _) = play(5.0);
        assert!(shown.len() > 5, "another look: {} pictures", shown.len());
        assert_eq!(engine_processes().len(), 1);
        drop(show);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(engine_processes(), [""; 0], "it ends with the preview");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn a_failing_song_says_why_and_the_batch_goes_on() {
        let _turn = turn();
        let (engine, rx, dir) = setup("failing");
        std::fs::write(dir.join("songs").join("Broken.wav"), b"not a wave file").unwrap();
        engine.render(1, job(&dir, &["Broken", "One"]));
        let mut failed = None;
        let (kinds, _) = events_until_exit(&rx, |event| {
            if let Event::Failed { message, .. } = event {
                failed = Some(message.clone());
            }
        });
        eprintln!("batch: {kinds:?} failed: {failed:?}");
        assert!(failed.is_some_and(|m| !m.is_empty()));
        assert!(kinds.iter().any(|k| k == "Done"), "the batch went on after the failure");
        engine.shut_down(); // its picture process would be counted by the next test
        let _ = std::fs::remove_dir_all(&dir);
    }
}
