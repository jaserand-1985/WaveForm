//! WaveForm: one window that drives the StaticTrapeze visualizer engine (`engine\`, part of this program).
//! Pick songs, pick a look, press Render, watch it happen. docs/UI_PLAN.md is the plan.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cache;
mod colors;
mod engine;
mod live;
mod model;
mod player;
mod report;
mod sets;
mod theme;
mod update;
mod views;
mod win;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use engine::{Engine, Location, Msg};
use model::{Info, Run};

/// The app's name where people see it: window title, installer, Start menu. The owner may rename it.
pub const PRODUCT_NAME: &str = "WaveForm";
/// The same without spaces: the executable, folders, the single-instance mutex.
pub const PRODUCT_ID: &str = "WaveForm";
pub const VERSION: &str = env!("WAVEFORM_VERSION");

/// A failure carrying the text shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: u32,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn msg(message: impl Into<String>) -> Self {
        Self { code: 0, message: message.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self { code: error.raw_os_error().unwrap_or(0) as u32, message: error.to_string() }
    }
}

/// This key, pressed afresh this frame on its own. Its repeats while it is held are taken with it.
pub fn pressed_once(i: &mut egui::InputState, which: Key) -> bool {
    let mut fresh = false;
    i.events.retain(|event| match event {
        egui::Event::Key { key, pressed: true, repeat, modifiers, .. } if *key == which && modifiers.matches_logically(Modifiers::NONE) => {
            fresh |= !*repeat;
            false
        }
        _ => true,
    });
    fresh
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum LookMode {
    #[default]
    Fits,
    Default,
    Pick,
    Sets,
    Story,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Moment {
    Calm,
    Groove,
    #[default]
    Drop,
    /// A part of the song other than its drops, for a story.
    Part(sets::Part),
}

impl Moment {
    /// The moment a part of the song is pictured at.
    pub fn of(part: sets::Part) -> Moment {
        if part == sets::Part::Drop { Moment::Drop } else { Moment::Part(part) }
    }

    pub fn word(self) -> &'static str {
        match self {
            Moment::Part(part) => part.word(),
            Moment::Calm => "calm",
            Moment::Groove => "groove",
            Moment::Drop => "drop",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Redo {
    #[default]
    Skip,
    New,
    Keep,
    /// Some seconds of the song's newest video, with the rest as it is.
    Part,
}

impl Redo {
    /// As the engine's render job says it.
    pub fn word(self) -> &'static str {
        match self {
            Redo::Skip => "skip",
            Redo::New => "new",
            Redo::Keep => "keep",
            Redo::Part => "part",
        }
    }
}

/// What the app keeps between starts (eframe's storage; the engine's settings live in user.json).
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    engine_folder: Option<PathBuf>,
    mode: LookMode,
    picked: String,
    drop_look: Option<String>,
    set: String,
    /// The sets saved here (JSON, `sets::Set`).
    sets: String,
    /// The story shown, as it was last changed (JSON).
    story: String,
    moment: Moment,
    // Not what to do with songs already made: every start is "Skip them", so a "Make again" chosen once does not
    // replace finished videos in a later session unasked. A song queued with it keeps it: the queue says so.
    /// The render queue (JSON), the song that was being made first: it is there again after a close or a crash, and
    /// waits for Render.
    queue: String,
    /// Which of its songs have footage that could not be saved, and why (JSON): they still wait for somebody's word.
    footage_failed: String,
}

pub struct App {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub engine: Option<Engine>,
    pub engine_folder: Option<PathBuf>,
    pub info: Option<Info>,
    pub info_error: Option<String>,
    pub loading: bool,
    pub selected: BTreeSet<String>,
    pub anchor: Option<String>,
    pub search: String,
    pub selected_on_start: bool,
    pub mode: LookMode,
    pub picked: String,
    /// The look the drops of the picked one switch to, and whether the gallery is picking that one now.
    pub drop_look: Option<String>,
    pub on_drops: bool,
    /// The set chosen, by its name, and the ones saved here.
    pub set: String,
    pub sets: Vec<sets::Set>,
    /// The story shown: one of the sets with a look for each part of the song, or one with looks changed here. The part
    /// in the large picture, and whether the gallery picks that part's look now.
    pub story: sets::Set,
    pub part: sets::Part,
    pub casting: bool,
    /// The name being typed for a set of the looks picked, and whether the song's own colors go into it.
    pub naming_set: Option<(String, bool)>,
    /// The first click on a set's Delete, which asks: the set.
    pub deleting_set: Option<String>,
    pub moment: Moment,
    pub redo: Redo,
    /// The part of a song to make again (`Redo::Part`), from and to in seconds.
    pub again: [f64; 2],
    pub run: Option<Run>,
    /// Songs waiting to be made, each with what was chosen for it when it was added.
    pub queue: Vec<model::Queued>,
    /// The queued song the engine is making now (back to the front of the queue if it is stopped).
    pub in_progress: Option<model::Queued>,
    /// Songs just dropped on the window: selected once the engine lists them.
    pub select_when_listed: Vec<String>,
    /// A short word in the status line (what a drop did), and since when.
    pub notice: Option<(String, Instant)>,
    /// What WaveForm was doing when it last closed without closing properly (report::started); the banner offers a report.
    pub closed_unexpectedly: Option<String>,
    /// The banner about it was dismissed.
    pub crash_seen: bool,
    /// A report being written (report::write, off the UI thread), and its answer.
    report_slot: Option<report::Slot>,
    /// What report::note last wrote (a render's song and how far).
    noted: String,
    pub stop_asked: bool,
    pub close_asked: bool,
    /// The window was closed while a song's footage was being saved, and closes when that is done.
    pub close_when_saved: bool,
    pub closing: bool,
    pub settings_open: bool,
    pub settings: Value,
    pub settings_error: Option<String>,
    pub settings_dirty: Option<Instant>,
    pub covers: HashMap<String, PathBuf>,
    pub ready: HashSet<PathBuf>,
    pub pending: HashSet<PathBuf>,
    pub failed: HashSet<PathBuf>,
    pub still_song: Option<String>,
    pub lane_song: Option<String>,
    pub updater: Arc<update::UpdateService>,
    pub update_error: Option<String>,
    pub installing: bool,
    /// The song played on the large picture.
    pub live: views::live::Live,
    pub drops: views::drops::Editor,
    pub lyrics: views::lyrics::Sheet,
    pub colors: views::colors::Sheet,
    /// A song's drop list, and the finder's drops it kept as found (`{"list", "kept"}`), as they were when its drops were
    /// switched off in the Look column: switched on, they come back.
    pub drops_kept: HashMap<String, Value>,
    /// The song's footage as the Look column shows it.
    footage: views::looks::FootageRow,
    /// The songs whose footage is being saved: it cannot be changed again before that is answered.
    footage_saving: std::collections::HashSet<String>,
    /// The songs whose footage could not be saved, and why: none of them is made with the footage it had before, unless it is chosen
    /// again or Render is pressed.
    footage_failed: HashMap<String, String>,
    /// A song's Drops or Lyrics switch just flipped in the Look column ((title, "drops" or "lyrics") -> on, when): shown
    /// so until the song list agrees, a few seconds at most (the save and the list's new read take a second or two).
    pub song_switch: HashMap<(String, &'static str), (bool, Instant)>,
    /// A text box had the keyboard when the last frame ended: egui lets go of it on Esc before `keys` can see it.
    was_typing: bool,
    /// The timings kept on disk because they could not be saved (a crash, a close) were sent again this run.
    unsaved_sent: bool,
    pub speech: views::lyrics::Speech,
    /// The model that tells drums from other sounds (Settings, Real drums).
    pub drums: views::lyrics::Speech,
    screenshot: Option<(PathBuf, Instant)>,
    /// Renders started; the last one is `run`'s id.
    pub runs: u64,
    /// Settings saves sent and not answered yet: an answer is shown only when it is the last.
    settings_in_flight: usize,
    /// Songs whose file has no cover picture (the engine said so).
    pub no_cover: HashSet<String>,
    /// The song list the covers were last asked for (a new folder or new songs asks again).
    covers_for: Vec<String>,
    /// The smallest window was fitted to the screen.
    min_size_fitted: bool,
    /// The window title as last set, and the last render whose end was announced.
    shown_title: String,
    announced: u64,
    /// The first click on Stop, which asks; a second one within moments of it is a double-click, not a yes.
    pub stop_asked_at: Option<Instant>,
    /// Settings saves sent so far; an `info` carries the count from when it was asked for, and its settings are
    /// shown only if no save was sent after (an older read of user.json must not undo a newer change).
    saves_sent: u64,
    /// Pictures looked for on disk and not there, while none may be asked for (a render): not looked for again.
    pub absent: HashSet<PathBuf>,
    was_focused: bool,
    last_focus_refresh: Option<Instant>,
    /// The taskbar button's progress bar (made on first use; None after Windows refused one), and the render whose bad
    /// end the window has been looked at since (its red bar goes then).
    taskbar: Option<Option<win::Taskbar>>,
    trouble_seen: u64,
    /// The update "Later" was chosen for (the banner stays hidden for it until the next start).
    pub update_later: Option<String>,
    /// The What's new window is open (the update banner's button).
    pub whats_new: bool,
    /// The graphics card encoder this PC has, for Settings' Encoding choice.
    pub gpu: GpuCheck,
    /// The glass logo of the settings as Settings show it, or why it cannot be used, by what the settings call it.
    pub logo: Option<(String, std::result::Result<egui::TextureHandle, String>)>,
    /// When to look for an update next (an installed copy: soon after start, then every 6 hours while it runs).
    next_update_check: Option<Instant>,
}

/// What Settings say about encoding on the graphics card: asked of the engine the first time Settings open.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum GpuCheck {
    #[default]
    NotAsked,
    Asking,
    /// Its maker: "NVIDIA", "AMD" or "Intel".
    Found(String),
    NoneHere,
    Failed(String),
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        theme::install(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        if let Some(zoom) = std::env::var("WAVEFORM_ZOOM").ok().and_then(|z| z.parse::<f32>().ok()) {
            // A development aid: lay out as at 125 % or 150 % (the window grows to match).
            cc.egui_ctx.set_zoom_factor(zoom);
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1180.0, 760.0)));
        }
        let mut saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        // A development aid for screenshots: start in another look mode.
        let mut shown_part = None;
        match std::env::var("WAVEFORM_LOOK").as_deref() {
            Ok("pick") => saved.mode = LookMode::Pick,
            Ok("default") => saved.mode = LookMode::Default,
            // pick:<visual id>: that look picked (screenshots).
            // pick:<visual id>><visual id>: the second one on its drops.
            Ok(look) if look.starts_with("pick:") => {
                let (main, drop) = look[5..].split_once('>').map_or((&look[5..], None), |(a, b)| (a, Some(b.to_string())));
                (saved.mode, saved.picked, saved.drop_look) = (LookMode::Pick, main.to_string(), drop);
            }
            // sets, sets:<name>
            // story, story:<name>, story:<name>:<part>: that part's look being picked.
            Ok(look) if look.starts_with("story") => {
                let mut words = look[5..].trim_start_matches(':').split(':');
                let name = words.next().unwrap_or_default();
                let story = sets::ready_made().iter().find(|s| s.name == name).cloned().unwrap_or_default();
                (saved.mode, saved.story, shown_part) =
                    (LookMode::Story, serde_json::to_string(&story).unwrap_or_default(), words.next().and_then(sets::Part::named));
            }
            Ok(look) if look.starts_with("sets") => (saved.mode, saved.set) = (LookMode::Sets, look[4..].trim_start_matches(':').to_string()),
            _ => {}
        }
        let updater = Arc::new(update::UpdateService::new(update::Version::parse(VERSION).unwrap_or_default()));
        let ctx = cc.egui_ctx.clone();
        updater.set_status_callback(move || ctx.request_repaint());
        let mut app = App::bare(saved, updater);
        if let Some(part) = shown_part {
            (app.part, app.casting) = (part, true);
        }
        // WAVEFORM_FAKE_CRASH=what it was doing: the banner as after a crash (a development aid for screenshots).
        app.closed_unexpectedly = std::env::var("WAVEFORM_FAKE_CRASH").ok().or_else(report::started);
        app.settings_open = std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "settings");
        app.whats_new = std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "whatsnew"); // with WAVEFORM_FAKE_UPDATE
        app.screenshot = std::env::var_os("WAVEFORM_SCREENSHOT").map(|p| (PathBuf::from(p), Instant::now()));
        // A development aid (WAVEFORM_FAKE_UPDATE=0.9.9.9): an update "found", to look at the banner. Installing it
        // fails safely: there is nothing to download.
        if let Some(version) = std::env::var("WAVEFORM_FAKE_UPDATE").ok().and_then(|v| update::Version::parse(&v)) {
            app.updater.pretend_update(version);
        }
        if app.screenshot.is_none() {
            // Not in a screenshot run beside the real one: those timings are the real one's to send.
            app.lyrics.editor.unsaved_dir = Some(cache::data_dir().join("lyrics-not-saved"));
            app.lyrics.editor.load_unsaved();
        }
        app.connect(&cc.egui_ctx);
        std::thread::spawn(cache::prune);
        app
    }

    /// The app with nothing read yet and no engine: what new() starts from, and what the tests drive.
    fn bare(saved: Saved, updater: Arc<update::UpdateService>) -> App {
        let (tx, rx) = channel();
        App {
            tx,
            rx,
            engine: None,
            engine_folder: saved.engine_folder,
            info: None,
            info_error: None,
            loading: false,
            selected: BTreeSet::new(),
            anchor: None,
            search: String::new(),
            selected_on_start: false,
            mode: saved.mode,
            picked: saved.picked,
            drop_look: saved.drop_look,
            on_drops: false,
            set: saved.set,
            sets: serde_json::from_str(&saved.sets).unwrap_or_default(),
            story: serde_json::from_str(&saved.story).unwrap_or_default(),
            part: sets::Part::Drop,
            casting: false,
            naming_set: None,
            deleting_set: None,
            moment: saved.moment,
            redo: Redo::Skip,
            again: [0.0, 10.0],
            run: None,
            queue: serde_json::from_str(&saved.queue).unwrap_or_default(),
            in_progress: None,
            select_when_listed: Vec::new(),
            notice: None,
            closed_unexpectedly: None,
            crash_seen: false,
            report_slot: None,
            noted: String::new(),
            stop_asked: false,
            close_asked: false,
            close_when_saved: false,
            closing: false,
            settings_open: false,
            settings: Value::Null,
            settings_error: None,
            settings_dirty: None,
            covers: HashMap::new(),
            ready: HashSet::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            still_song: None,
            lane_song: None,
            updater,
            update_error: None,
            installing: false,
            live: views::live::Live::default(),
            drops: views::drops::Editor::default(),
            lyrics: views::lyrics::Sheet::default(),
            colors: views::colors::Sheet::default(),
            drops_kept: HashMap::new(),
            footage: Default::default(),
            footage_saving: Default::default(),
            footage_failed: serde_json::from_str(&saved.footage_failed).unwrap_or_default(),
            song_switch: HashMap::new(),
            was_typing: false,
            unsaved_sent: false,
            speech: views::lyrics::Speech::default(),
            drums: views::lyrics::Speech::default(),
            screenshot: None,
            runs: 0,
            settings_in_flight: 0,
            no_cover: HashSet::new(),
            covers_for: Vec::new(),
            min_size_fitted: false,
            shown_title: PRODUCT_NAME.to_string(),
            announced: 0,
            stop_asked_at: None,
            saves_sent: 0,
            absent: HashSet::new(),
            was_focused: true,
            last_focus_refresh: None,
            update_later: None,
            whats_new: false,
            gpu: GpuCheck::NotAsked,
            logo: None,
            next_update_check: None,
            taskbar: None,
            trouble_seen: 0,
        }
    }

    /// What the next start begins with.
    fn kept(&self) -> Saved {
        // The song being made waits first the next time, and goes on from where it is now.
        let current = self.run.as_ref().filter(|run| !run.ended).and_then(|run| run.current.as_ref());
        let making = self.in_progress.clone().map(|item| model::Queued { left: current.and_then(|c| item.left_by(c)).or(item.left.clone()), ..item });
        let queue: Vec<&model::Queued> = making.iter().chain(self.queue.iter()).collect();
        // Of a song that does not wait nothing is kept: whoever adds it then sees which footage it has.
        let failed: HashMap<_, _> = self.footage_failed.iter().filter(|(song, _)| queue.iter().any(|item| item.title == **song)).collect();
        Saved {
            engine_folder: self.engine_folder.clone(),
            mode: self.mode,
            picked: self.picked.clone(),
            drop_look: self.drop_look.clone(),
            set: self.set.clone(),
            sets: serde_json::to_string(&self.sets).unwrap_or_default(),
            story: serde_json::to_string(&self.story).unwrap_or_default(),
            moment: self.moment,
            queue: serde_json::to_string(&queue).unwrap_or_default(),
            footage_failed: serde_json::to_string(&failed).unwrap_or_default(),
        }
    }

    /// An app for tests: no window, no engine, nothing saved.
    #[cfg(test)]
    pub fn for_test() -> App {
        App::bare(Saved::default(), Arc::new(update::UpdateService::new(update::Version::default())))
    }

    /// Finds the engine and asks it what there is.
    pub fn connect(&mut self, ctx: &egui::Context) {
        self.gpu = GpuCheck::NotAsked; // another engine may find another encoder (another ffmpeg)
        self.live.close();
        if let Some(old) = self.engine.take() {
            old.shut_down(); // nothing of the old one may run on unwatched, its threads included
        }
        self.engine = Location::find(self.engine_folder.as_deref()).map(|location| Engine::new(location, self.tx.clone(), ctx.clone()));
        self.info_error = None;
        self.covers_for.clear();
        // The old engine's picture queue is gone: nothing it was asked for will come.
        self.pending.clear();
        self.failed.clear();
        self.absent.clear();
        self.lane_song = None;
        self.lyrics_engine_restarted(); // a listening or a read in flight never answers now
        if let Some(engine) = &self.engine {
            self.loading = true;
            engine.info(self.saves_sent);
            // Only an installed copy updates itself; a development folder is updated with git.
            if engine.location.is_bundled() && std::env::var_os("WAVEFORM_DEV").is_none() && self.next_update_check.is_none() {
                self.next_update_check = Some(Instant::now() + Duration::from_secs(3));
            }
        }
    }

    pub fn refresh(&mut self) {
        if let Some(engine) = &self.engine {
            self.loading = true;
            engine.info(self.saves_sent);
        }
    }

    /// A render is on, from Render until its engine process has exited (not only until its `end`).
    pub fn rendering(&self) -> bool {
        self.run.as_ref().is_some_and(|run| !run.ended) || self.engine.as_ref().is_some_and(Engine::rendering)
    }

    /// A sheet lies over the Look and the Render columns.
    pub fn sheet_open(&self) -> bool {
        self.settings_open || self.drops.open || self.lyrics.open || self.colors.open
    }

    /// No settings change is waiting to be sent or written.
    pub fn settings_settled(&self) -> bool {
        self.settings_dirty.is_none() && self.settings_in_flight == 0
    }

    /// Sends a settings change now instead of a moment later.
    pub fn save_settings_now(&mut self) {
        if self.settings_dirty.take().is_some()
            && let Some(engine) = &self.engine
        {
            self.settings_in_flight += 1;
            self.saves_sent += 1;
            engine.save_settings(self.settings.clone());
        }
    }

    /// Every change that waits for a moment of rest goes out now.
    pub fn send_saves(&mut self) {
        self.save_settings_now();
        self.save_drops_now();
        self.save_colors_now();
        self.save_lyric_timing_now();
    }

    /// Before the app closes or an update replaces the engine: every change sent and written.
    pub fn flush_saves(&mut self) {
        self.send_saves();
        if let Some(engine) = &self.engine
            && !engine.wait_for_writes(Duration::from_secs(8))
        {
            engine::log("the last changes were not written within 8 s");
        }
    }

    /// The song the pictures show: the first selected one, else the one shown last.
    pub fn picture_song(&self) -> Option<&model::Song> {
        let info = self.info.as_ref()?;
        info.songs
            .iter()
            .find(|s| self.selected.contains(&s.title))
            .or_else(|| self.still_song.as_ref().and_then(|t| info.songs.iter().find(|s| &s.title == t)))
    }

    fn handle(&mut self, ctx: &egui::Context, msg: Msg) {
        match msg {
            Msg::Info { saves, result: Ok(info) } => {
                self.loading = false;
                self.info_error = None;
                let mut info = *info;
                if saves != self.saves_sent {
                    // Read before the last save: what a song's footage is has been told since (`footage_told`).
                    for song in &mut info.songs {
                        if let Some(known) = self.info.as_ref().and_then(|have| have.songs.iter().find(|s| s.title == song.title)) {
                            song.footage.clone_from(&known.footage);
                        }
                    }
                }
                cache::forget_times(); // a song or shader may have changed since
                self.absent.clear();
                let titles: Vec<String> = info.songs.iter().map(|s| s.title.clone()).collect();
                if titles != self.covers_for
                    && let Some(engine) = &self.engine
                {
                    engine.covers(&cache::covers_dir()); // the engine skips the ones it has made already
                    self.covers_for = titles;
                }
                // "Not made" is selected on the first list that has songs (a songs folder chosen later counts).
                if !self.selected_on_start && !info.songs.is_empty() {
                    // Not the ones waiting in a queue kept from last time: they have their choices already.
                    let queued = |s: &&model::Song| self.queue.iter().any(|q| q.title == s.title);
                    self.selected = info.songs.iter().filter(|s| !s.done && !queued(s)).map(|s| s.title.clone()).collect();
                    self.selected_on_start = true;
                    if std::env::var_os("WAVEFORM_AUTORENDER").is_some() {
                        // A development aid: render what is selected at once (used with a test folder).
                        let songs: Vec<String> = self.selected.iter().cloned().collect();
                        self.add_to_queue(&info, &songs, false);
                        self.start_render(&info);
                        // WAVEFORM_SELECT=title: that song selected meanwhile, as if the next one were being set up.
                        if let Ok(title) = std::env::var("WAVEFORM_SELECT") {
                            self.selected = [title].into();
                        }
                    }
                    if std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "drops") {
                        self.info = Some(info.clone());
                        self.open_drops(); // a development aid for screenshots
                    }
                    if std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "colors") {
                        self.info = Some(info.clone());
                        self.open_colors(); // a development aid for screenshots
                    }
                    if std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "lyrics" || s == "timing") {
                        self.lyrics.editor_on_start = std::env::var("WAVEFORM_SHEET").is_ok_and(|s| s == "timing");
                        self.info = Some(info.clone());
                        if let Ok(title) = std::env::var("WAVEFORM_SELECT") {
                            self.selected = [title].into();
                        }
                        self.open_lyrics(); // a development aid for screenshots
                    }
                } else {
                    self.selected.retain(|t| info.songs.iter().any(|s| &s.title == t));
                }
                // Not while a save is out, and not from a read of user.json older than the last save sent.
                if self.settings_settled() && saves == self.saves_sent {
                    self.settings = info.settings.clone();
                    // Songs just dropped are listed now (or never will be): they become the selection.
                    if !self.select_when_listed.is_empty() {
                        let found: BTreeSet<String> =
                            std::mem::take(&mut self.select_when_listed).into_iter().filter(|t| info.songs.iter().any(|s| &s.title == t)).collect();
                        if let Some(first) = found.iter().next() {
                            self.still_song = Some(first.clone());
                            self.selected = found;
                        }
                    }
                }
                for song in &info.songs {
                    let path = cache::cover_path(&song.title);
                    if path.is_file() {
                        self.covers.insert(song.title.clone(), path);
                    }
                }
                let shown = self.lyrics.song.as_ref().and_then(|t| self.info.as_ref()?.songs.iter().find(|s| &s.title == t)).map(|s| s.lyrics_stamp);
                self.info = Some(info);
                self.switches_listed();
                self.lyrics_follow_list(shown);
                if !std::mem::replace(&mut self.unsaved_sent, true) {
                    let titles: Vec<String> = self.info.as_ref().map_or(Vec::new(), |i| i.songs.iter().map(|s| s.title.clone()).collect());
                    self.lyrics.editor.only_listed(&titles.iter().map(String::as_str).collect::<Vec<_>>());
                    self.save_lyric_timings_aside(); // the engine answers: what a crash or a close left unsaved goes again
                }
                // A development aid (WAVEFORM_DROP=file;folder): those dropped on the window, once.
                static DROP_AID: std::sync::Once = std::sync::Once::new();
                if let Some(paths) = std::env::var_os("WAVEFORM_DROP") {
                    DROP_AID.call_once(|| self.add_dropped(std::env::split_paths(&paths).collect()));
                }
            }
            Msg::Info { result: Err(message), .. } => {
                self.loading = false;
                self.info_error = Some(message);
            }
            Msg::Settings(result) => {
                self.settings_in_flight = self.settings_in_flight.saturating_sub(1);
                // An older answer must not undo a newer change: only the last one in flight is shown.
                let last = self.settings_in_flight == 0 && self.settings_dirty.is_none();
                match result {
                    Ok(settings) => {
                        self.settings_error = None;
                        if last {
                            self.settings = settings;
                        }
                    }
                    Err(message) => self.settings_error = Some(message),
                }
                if last {
                    self.refresh();
                }
            }
            Msg::Cover { title, path } => match path {
                Some(path) => {
                    // The same file may hold a new cover now: let egui read it again.
                    ctx.forget_image(&views::file_uri(&path));
                    self.no_cover.remove(&title);
                    self.covers.insert(title, path);
                }
                None => {
                    self.no_cover.insert(title);
                }
            },
            Msg::Still { out, ok } => {
                self.pending.remove(&out);
                if ok {
                    self.failed.remove(&out);
                    self.ready.insert(out);
                } else {
                    self.failed.insert(out);
                }
            }
            Msg::Render { run: id, event } => {
                if let Some(run) = self.run.as_mut().filter(|r| r.id == id) {
                    run.apply(event);
                    // Kept on disk in steps of 5 %: if WaveForm ends here, the next start (and its report) says where.
                    if let Some(c) = &run.current {
                        let pct = if c.frames > 0.0 { (c.frame / c.frames * 20.0).floor() as u32 * 5 } else { 0 };
                        let doing = format!("rendering \"{}\" at {pct} % ({} quality, {})", c.title, run.quality, c.look.as_deref().unwrap_or("listening"));
                        if doing != self.noted {
                            report::note(&doing);
                            self.noted = doing;
                        }
                    }
                }
            }
            Msg::RenderExited { run: id, code, log } => {
                let Some(run) = self.run.as_mut().filter(|r| r.id == id) else { return };
                // The engine said `end` (a song that failed is in the list with its reason; the queue goes on).
                let finished_well = run.job_done && !run.stopped && run.error.is_none();
                {
                    if !run.job_done && !run.stopped && code != Some(0) && run.error.is_none() {
                        let last = log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
                        let how = report::exit_words(code);
                        run.error = Some(if last.is_empty() { format!("The engine stopped ({how}).") } else { format!("The engine stopped ({how}): {last}") });
                        engine::log(&format!("render: the engine stopped ({how})"));
                        let song = run.current.as_ref().map_or(String::new(), |c| format!(" while making \"{}\"", c.title));
                        report::remember(&format!("the engine stopped{song} ({how}): {last}"));
                    }
                    if let Some(current) = run.current.take().filter(|_| !run.job_done) {
                        // What was made of it stays where it is: the next render of the song goes on from there.
                        let left = self.in_progress.as_ref().and_then(|item| item.left_by(&current));
                        let message = match (run.stopped, left.as_ref().map_or(0, |left| left.percent)) {
                            (true, 0) => "Stopped before it was finished.".to_string(),
                            (true, at) => format!("Stopped at {at} %. Render it again to go on from there."),
                            (false, 0) => "Not finished: the engine stopped.".to_string(),
                            (false, at) => format!("Not finished: the engine stopped at {at} %. Render it again to go on from there."),
                        };
                        if let Some(item) = self.in_progress.as_mut() {
                            item.left = left;
                        }
                        run.finished.push(model::Finished {
                            title: current.title,
                            path: None,
                            seconds: 0.0,
                            flash: 0.0,
                            flash_over_s: 0.0,
                            message: Some(message),
                            note: None,
                        });
                    }
                }
                let item = self.in_progress.take();
                if finished_well && self.start_next() {
                    self.refresh(); // the song just made shows as made
                    return;
                }
                // Stopped or broken: the song that was not finished waits at the front again.
                if !finished_well && let Some(item) = item {
                    self.queue.insert(0, item);
                }
                self.end_run();
            }
            Msg::Timeline { song, result } => self.timeline_arrived(song, result),
            Msg::Drops { song, result } => self.drops_saved(song, result),
            Msg::Colors { song, result } => self.colors_arrived(song, result),
            Msg::ColorsSaved { song, result } => self.colors_saved(song, result),
            Msg::Footage { song, turn, saved, result } => self.footage_told(song, turn, saved, result),
            Msg::Encoders(result) => {
                self.gpu = match result {
                    Ok(Some(maker)) => GpuCheck::Found(maker),
                    Ok(None) => GpuCheck::NoneHere,
                    Err(message) => GpuCheck::Failed(message),
                }
            }
            Msg::Audio { out, result } => {
                if !self.lyric_audio_arrived(&out, &result, ctx) && !self.live.sound_arrived(&out, &result, ctx) && !player::Whole::unwanted(&out, &result) {
                    self.audio_arrived(out, result)
                }
            }
            Msg::Lyrics { song, result } => self.lyrics_arrived(song, result),
            Msg::LyricTiming { song, result } => self.lyric_timing_saved(song, result),
            Msg::LyricsProgress { song, frac } => self.lyrics_progress(song, frac),
            Msg::Speech(result) => self.speech_arrived(result),
            Msg::SpeechProgress { done, total } => self.speech.progress(done, total),
            Msg::OldSpeech(bytes) => self.speech.old = bytes,
            Msg::Drums(result) => self.drums_arrived(result),
            Msg::DrumsProgress { done, total } => self.drums.progress(done, total),
            Msg::CoversDone => {
                // A song the engine gave no answer for (it stopped part way) has no cover: no endless shimmer.
                if let Some(info) = &self.info {
                    for song in info.songs.iter().filter(|s| !self.covers.contains_key(&s.title)) {
                        self.no_cover.insert(song.title.clone());
                    }
                }
            }
        }
    }

    /// Saves the settings a moment after the last change, once no slider is held and no text is
    /// being typed.
    fn save_settings_when_settled(&mut self, ctx: &egui::Context) {
        let Some(since) = self.settings_dirty else { return };
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused();
        if busy || since.elapsed() < Duration::from_millis(250) {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        self.save_settings_now();
    }

    pub(crate) fn keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.text_edit_focused();
        // Esc in a text box: egui has already taken the keyboard from it, before this frame's code runs.
        let left_box = self.was_typing && !typing;
        // Esc belongs to an open list or the close dialog first: they close themselves.
        let esc_taken = self.close_asked || egui::Popup::is_any_open(ctx);
        let sheet = self.sheet_open();
        // Only read keys inside input_mut: egui's context lock is not re-entrant, so memory_mut in
        // there would hang the window for good.
        let (find, esc, all) = ctx.input_mut(|i| {
            (
                !sheet && i.consume_key(Modifiers::COMMAND, Key::F), // the search is under a sheet
                // Held, it acts once: the press that leaves a text box must not be followed, half a second later, by
                // repeats that close the sheet and lose what was typed.
                !esc_taken && pressed_once(i, Key::Escape),
                !typing && !sheet && i.consume_key(Modifiers::COMMAND, Key::A),
            )
        });
        let search = egui::Id::unique("song-search");
        if find {
            ctx.memory_mut(|m| m.request_focus(search));
        }
        if esc {
            // In a text box (the lyrics being pasted, a name, the search) Esc only leaves the box: what was typed stays.
            if typing {
                if let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            } else if left_box {
                // egui left the box already: nothing closes
            } else if self.lyrics.open && self.lyrics.editor.open {
                self.lyric_escape(); // tapping ends first; then the editor goes back to the sheet
            } else if self.lyrics.open {
                self.close_lyrics();
            } else if self.drops.open {
                self.close_drops();
            } else if self.colors.open {
                self.close_colors();
            } else if self.settings_open {
                self.settings_open = false;
            } else {
                self.live.off();
            }
        }
        if all && let Some(info) = &self.info {
            let needle = self.search.to_lowercase();
            self.selected.extend(info.songs.iter().filter(|s| s.title.to_lowercase().contains(&needle)).map(|s| s.title.clone()));
        }
    }

    /// While a batch renders (hours, often behind other windows) the title and the taskbar say how far it is,
    /// and the taskbar button asks for attention when it ends.
    fn window_title(&mut self, ctx: &egui::Context) {
        let title = match self.run.as_ref() {
            Some(run) if !run.ended => {
                let (at, of) = self.place_in_run(run);
                match &run.current {
                    Some(c) if c.frames > 0.0 => format!("{:.0} % · {at} of {of} · {PRODUCT_NAME}", c.frame / c.frames * 100.0),
                    _ => format!("{at} of {of} · {PRODUCT_NAME}"),
                }
            }
            _ => PRODUCT_NAME.to_string(),
        };
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }
        if let Some(run) = self.run.as_ref().filter(|r| r.ended && r.id != self.announced) {
            self.announced = run.id;
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
    }

    /// The taskbar button's progress bar: the batch while it renders (the songs made, and how far the one in progress
    /// is), red when a render ended with an error or a failed song until the window is looked at, else none.
    fn taskbar_progress(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::Win32(w) = handle.as_raw() else { return };
        let progress = match self.run.as_ref() {
            Some(run) if !run.ended => {
                let (at, of) = self.place_in_run(run);
                let frac = run.current.as_ref().filter(|c| c.frames > 0.0).map_or(0.0, |c| (c.frame / c.frames).clamp(0.0, 1.0));
                win::Progress::Normal((((at - 1) as f64 + frac) / of.max(1) as f64 * 1000.0).round() as u64)
            }
            Some(run) if (run.error.is_some() || run.failed > 0) && !run.stopped && run.id != self.trouble_seen => {
                if ctx.input(|i| i.focused) {
                    self.trouble_seen = run.id;
                    win::Progress::None
                } else {
                    win::Progress::Error
                }
            }
            _ => win::Progress::None,
        };
        // A development aid (WAVEFORM_FAKE_PROGRESS=0.4, or "error"): the bar without a render, to look at.
        let progress = match std::env::var("WAVEFORM_FAKE_PROGRESS").ok() {
            Some(v) if v == "error" => win::Progress::Error,
            Some(v) => v.parse::<f64>().map_or(progress, |x| win::Progress::Normal((x.clamp(0.0, 1.0) * 1000.0) as u64)),
            None => progress,
        };
        if self.taskbar.is_none() {
            if progress == win::Progress::None {
                return; // nothing to show yet: no COM object made for nothing
            }
            self.taskbar = Some(win::Taskbar::new());
        }
        if let Some(Some(taskbar)) = self.taskbar.as_mut() {
            taskbar.show(w.hwnd.get() as _, progress);
        }
    }

    fn take_screenshot(&mut self, ctx: &egui::Context) {
        // A development aid (WAVEFORM_SCREENSHOT=file.png): the window once it has settled.
        let Some((path, since)) = self.screenshot.clone() else { return };
        ctx.request_repaint_after(Duration::from_millis(200));
        let at = std::env::var("WAVEFORM_SCREENSHOT_AT").ok().and_then(|s| s.parse::<u64>().ok());
        let settled = match at {
            Some(seconds) => since.elapsed() > Duration::from_secs(seconds),
            None => self.info.is_some() && self.pending.is_empty() && !self.drops.loading && !self.colors.loading && since.elapsed() > Duration::from_secs(4),
        };
        if settled || since.elapsed() > Duration::from_secs(90) {
            self.screenshot = None;
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                let size = image.resolution();
                let pixels: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(buffer) = image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, pixels) {
                    let _ = buffer.save(&path);
                }
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }

    /// A close while a render runs is cancelled and asked about, also from the taskbar while the window is minimized
    /// (then only logic() runs, so this is called from there): the window comes back to show the question. One while a song's
    /// footage is being saved, which takes seconds, waits for that and says so.
    fn close_request(&mut self, ctx: &egui::Context) {
        let screenshot_run = std::env::var_os("WAVEFORM_SCREENSHOT").is_some();
        let (rendering, saving) = (self.rendering(), !self.footage_saving.is_empty());
        if ctx.input(|i| i.viewport().close_requested()) && (rendering || saving) && !self.closing && !screenshot_run {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            (self.close_asked, self.close_when_saved) = (rendering, !rendering);
        }
        if self.close_when_saved && !saving {
            self.close_now(ctx);
        }
    }

    fn close_now(&mut self, ctx: &egui::Context) {
        (self.closing, self.close_asked, self.close_when_saved) = (true, false, false);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The first frame: 1180 x 760 points does not fit a 1080p screen at 150 % or a 768-pixel-high one, so the
    /// smallest size is fitted to the screen, and a window larger than the screen is made to fit. A maximized
    /// window is left as it is (setting a size would un-maximize it).
    fn fit_window(&mut self, ctx: &egui::Context) {
        if self.min_size_fitted {
            return;
        }
        let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) else { return };
        self.min_size_fitted = true;
        let room = (monitor - egui::vec2(40.0, 100.0)).max(egui::vec2(640.0, 480.0));
        let fit = egui::vec2(1180.0, 760.0).min(room);
        if fit != egui::vec2(1180.0, 760.0) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(fit));
        }
        let maximized = ctx.input(|i| i.viewport().maximized == Some(true));
        if let Some(inner) = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size())
            && !maximized
            && (inner.x > monitor.x || inner.y > monitor.y)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(inner.min(room)));
        }
    }

    /// The songs folder is read again when the window comes back into focus (at most every 10 s, not while one is
    /// being read): a song added or replaced there, or a video made elsewhere, shows without a restart.
    fn refresh_on_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused == Some(true));
        if focused && !self.was_focused && !self.loading && self.last_focus_refresh.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            self.last_focus_refresh = Some(Instant::now());
            if self.info.is_some() {
                self.refresh();
            }
        }
        self.was_focused = focused;
    }

    /// An installed copy looks for an update soon after it starts, then every 6 hours while it stays open (a batch
    /// can run all night): a release made meanwhile shows in the banner without a restart.
    fn check_for_updates(&mut self, ctx: &egui::Context) {
        let Some(due) = self.next_update_check else { return };
        let now = Instant::now();
        if now < due {
            ctx.request_repaint_after(due - now);
            return;
        }
        self.next_update_check = Some(now + Duration::from_secs(6 * 3600));
        if !self.installing {
            let updater = self.updater.clone();
            std::thread::spawn(move || {
                updater.check();
            });
        }
    }

    fn close_guard(&mut self, ctx: &egui::Context) {
        if self.close_when_saved {
            let modal = egui::Modal::new(egui::Id::unique("close-while-saving")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(egui::RichText::new("Saving a song's footage").font(theme::semibold(17.0)));
                ui.add_space(4.0);
                ui.label(
                    "WaveForm closes by itself when that is done. It reads the video first, which takes a few seconds, longer for a long one. \
                     If you close it now, what you changed may not be saved.",
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Stay open").clicked() {
                        self.close_when_saved = false;
                    }
                    if ui.add(egui::Button::new(egui::RichText::new("Close now").color(theme::ERROR))).clicked() {
                        self.close_now(ctx);
                    }
                });
            });
            if modal.should_close() {
                self.close_when_saved = false;
            }
        }
        if !self.close_asked {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("close-while-rendering")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(egui::RichText::new("A render is running").font(theme::semibold(17.0)));
            ui.add_space(4.0);
            ui.label("Closing stops it. The song in progress is not saved; finished videos stay, and the queue is there next time.");
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Keep rendering").clicked() {
                    self.close_asked = false;
                }
                if ui.add(egui::Button::new(egui::RichText::new("Stop and close").color(theme::ERROR))).clicked() {
                    self.stop_run();
                    if let Some(engine) = &self.engine {
                        engine.stop_all();
                    }
                    (self.close_asked, self.close_when_saved) = (false, !self.footage_saving.is_empty());
                    if !self.close_when_saved {
                        self.close_now(ctx);
                    }
                }
            });
        });
        if modal.should_close() {
            self.close_asked = false;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("header").exact_size(56.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add(egui::Image::new(egui::include_image!("../assets/icon.png")).texture_options(views::SMOOTH).fit_to_exact_size(egui::Vec2::splat(28.0)));
                ui.label(egui::RichText::new(PRODUCT_NAME).font(theme::semibold(theme::HEADING)).color(theme::TEXT));
                let ready = self.engine.is_some() && self.info.as_ref().is_some_and(|i| i.problems.is_empty()) && self.info_error.is_none();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Settings needs the engine: the problems view has its own way out.
                    if !ready {
                        return;
                    }
                    let label = if self.settings_open { "Close settings" } else { "Settings" };
                    let response = ui.add(egui::Button::new(label).min_size(egui::Vec2::new(0.0, 32.0))).on_hover_text("Options for every render (Esc closes)");
                    if response.clicked() {
                        self.settings_open = !self.settings_open;
                        if self.settings_open {
                            self.close_drops();
                            self.close_lyrics();
                            self.close_colors();
                        }
                    }
                    // A song's drops and lyrics: the Look column, beside the song they belong to.
                    if self.updater.is_update_available() && !self.settings_open {
                        let dot = response.rect.right_top() + egui::Vec2::new(-4.0, 4.0);
                        ui.painter().circle_filled(dot, 4.0, theme::CYAN);
                    }
                });
            });
        });
    }

    fn status_line(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status").exact_size(36.0).frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let state = match (&self.engine, &self.info, &self.run) {
                    (None, _, _) => "Engine not found".to_string(),
                    (_, _, Some(run)) if !run.ended => {
                        let (at, of) = self.place_in_run(run);
                        format!("Rendering {at} of {of}")
                    }
                    (_, None, _) => "Starting the engine".to_string(),
                    (_, Some(info), _) if !info.problems.is_empty() => "Engine not ready".to_string(),
                    _ => "Engine ready".to_string(),
                };
                let mut line = state;
                if let Some(info) = &self.info {
                    let made = info.songs.iter().filter(|s| s.done).count();
                    line += &format!("  ·  {made} of {} made  ·  Videos go to {}", info.songs.len(), info.output_dir);
                }
                // What a drop just did, for a few seconds.
                match self.notice.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(10)) {
                    Some((text, at)) => {
                        ui.label(egui::RichText::new(text).font(theme::small()).color(theme::CYAN));
                        ui.ctx().request_repaint_after(Duration::from_secs(10).saturating_sub(at.elapsed()));
                    }
                    None => {
                        views::quiet(ui, line);
                    }
                }
                // Open folder is in the Render column, beside where the videos go.
            });
        });
    }
}

impl App {
    /// One column: a card in `rect` (less `margin`), its content cut at the rectangle's edges, so nothing in it can
    /// widen it or reach into its neighbour. `covered`: a sheet is over it (it takes no input).
    /// The songs, the Look and the Render columns, and the sheets that open over the last two. `window`: the parent of
    /// the file dialogs (None in the tests, which draw this without a window).
    pub fn main_columns(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let covered = self.sheet_open(); // the sheet's columns take no focus under it
        egui::Panel::left("songs")
            .exact_size(320.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 8, top: 8, bottom: 16 }))
            .show(ui, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    self.songs(ui, window);
                });
            });
        let sheet_rect = ui.available_rect_before_wrap();
        // The Look and Render columns each in a fixed rectangle, cut at its edges. As egui panels, a line wider
        // than the Render column (a long word, a path) moved the edge egui gives back to the central panel, and the
        // Look column was drawn over the Render one (the owner: "the LOOK tab overlaps the Render tab").
        let split = sheet_rect.right() - 320.0;
        let render_rect = egui::Rect::from_min_max(egui::pos2(split, sheet_rect.top()), sheet_rect.max);
        let look_rect = egui::Rect::from_min_max(sheet_rect.min, egui::pos2(split, sheet_rect.bottom()));
        self.column(ui, render_rect, egui::Margin { left: 8, right: 16, top: 8, bottom: 16 }, covered, |app, ui| app.render_panel(ui, window));
        self.column(ui, look_rect, egui::Margin { left: 8, right: 8, top: 8, bottom: 16 }, covered, |app, ui| app.looks(ui, window));
        self.settings_sheet(ui, sheet_rect, window);
        self.drops_sheet(ui, sheet_rect);
        self.lyrics_sheet(ui, sheet_rect, window);
        self.colors_sheet(ui, sheet_rect, window);
    }

    fn column(&mut self, ui: &mut egui::Ui, rect: egui::Rect, margin: egui::Margin, covered: bool, body: impl FnOnce(&mut App, &mut egui::Ui)) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.shrink_clip_rect(rect);
            if covered {
                ui.disable();
            }
            egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    body(self, ui);
                });
            });
        });
    }
}

impl eframe::App for App {
    /// Everything that is not drawing. eframe calls this before each ui(), and also while the window is minimized,
    /// when ui() is not called at all: a render's messages, saves and a close from the taskbar are handled then too.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(ctx, msg);
        }
        self.save_settings_when_settled(ctx);
        self.save_drops_when_settled(ctx);
        self.save_colors_when_settled(ctx);
        self.save_lyric_timing_when_settled(ctx);
        if self.lyrics.open && self.lyrics.editor.open {
            self.lyric_tick(ctx); // also while the window is minimized: a replay, a pause after a line
        }
        self.live_tick(ctx);
        self.go_on_when_saved();
        self.close_request(ctx);
        self.finish_update(ctx);
        self.fit_window(ctx);
        self.refresh_on_focus(ctx);
        self.take_dropped_files(ctx);
        self.check_for_updates(ctx);
        self.finish_report(ctx);
        if self.rendering() {
            ctx.request_repaint_after(Duration::from_millis(100)); // the bar eases between events
        }
        self.window_title(ctx);
        self.taskbar_progress(ctx, frame); // also while minimized, when ui() is not called
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        self.close_guard(&ctx);
        self.take_screenshot(&ctx);
        views::songs::drop_overlay(&ctx);

        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(theme::BG)).show(ui, |ui| {
            self.header(ui);
            self.update_banner(ui);
            self.whats_new_window(ui.ctx());
            self.crash_banner(ui);
            self.status_line(ui);
            let ready = self.engine.is_some() && self.info.as_ref().is_some_and(|i| i.problems.is_empty()) && self.info_error.is_none();
            // While a render runs its panel and Stop stay, whatever a refresh says; the status line tells.
            let render_on = self.rendering() && self.info.is_some();
            if !ready && !render_on {
                self.problems(ui, Some(frame));
                return;
            }
            self.main_columns(ui, Some(frame));
        });
        self.was_typing = ctx.text_edit_focused();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.kept());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        report::closed();
        // Out of sight at once: the saves below may take seconds, and a WaveForm started meanwhile must not find this
        // window, bring it forward and quit (it waits for this one to end instead: win::single_instance).
        win::hide_own_windows();
        self.live.close();
        self.save_lyric_timings_aside();
        self.flush_saves(); // a name typed or a drop moved just before closing is kept
        // A timing by hand that could not be saved is the one thing that cannot be made again: said, not lost unseen.
        // The answers are read with the engine put aside, so that nothing asks it for more now.
        let engine = self.engine.take();
        while let Ok(msg) = self.rx.try_recv() {
            if let Msg::LyricTiming { song, result } = msg {
                self.lyric_timing_saved(song, result);
            }
        }
        self.engine = engine;
        let lost = self.lyrics.editor.not_saved();
        if let Some((_, why)) = lost.first() {
            let songs: Vec<&str> = lost.iter().map(|(s, _)| s.as_str()).collect();
            let kept = if self.lyrics.editor.unsaved_dir.is_some() { "\n\nIt is kept, and WaveForm saves it when it starts again." } else { "" };
            win::message_box("WaveForm", &format!("Your timing of the lyrics of {} could not be saved:\n\n{why}{kept}", songs.join(", ")));
        }
        if let Some(engine) = &self.engine {
            engine.shut_down();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::BG.to_normalized_gamma_f32()
    }
}

fn main() -> eframe::Result {
    // WaveForm started by WaveForm to be its engine (engine.rs): no window, and none of what follows.
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|a| a == waveform_engine::cli::FLAG).is_some() {
        std::process::exit(waveform_engine::cli::run(args));
    }
    // The build checks that the update signature code works on this machine (build.ps1).
    if std::env::args().any(|a| a == "--self-check") {
        std::process::exit(if update::crypto::self_test() && update::Version::parse(VERSION).is_some() { 0 } else { 1 });
    }
    // A screenshot run (a development aid) runs beside an open WaveForm and keeps its window state elsewhere.
    let screenshot_run = std::env::var_os("WAVEFORM_SCREENSHOT").is_some();
    if !screenshot_run && !win::single_instance() {
        return Ok(());
    }
    say_why_on_failure();
    if std::env::var_os("WAVEFORM_TEST_FAILURE").is_some() {
        panic!("a test of the message shown when WaveForm cannot go on"); // a development aid: shows that message
    }
    // The 48 px drawing (tools\app_icon.py): Windows scales it for the title bar and taskbar far better than the 256.
    let icon = egui::IconData { rgba: include_bytes!("../assets/icon_48.rgba").to_vec(), width: 48, height: 48 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(PRODUCT_NAME)
            .with_app_id(PRODUCT_ID)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1180.0, 760.0])
            .with_icon(Arc::new(icon)),
        persist_window: std::env::var_os("WAVEFORM_ZOOM").is_none(),
        persistence_path: screenshot_run.then(|| std::env::temp_dir().join("WaveForm-screenshot").join("app.ron")),
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(PRODUCT_ID, options, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    if let Err(error) = &result {
        engine::log(&format!("WaveForm could not start: {error}"));
        win::message_box(PRODUCT_NAME, &failure_text(&error.to_string()));
    }
    result
}

/// WaveForm has no console window: a crash or a window that cannot open would end it without a word. Every panic is
/// written to engine.log; one on the main thread (WaveForm ends) is also said in a message box.
fn say_why_on_failure() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let detail = payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = info.location().map_or(String::new(), |l| format!(" ({}:{})", l.file(), l.line()));
        engine::log(&format!("WaveForm stopped: {detail}{place}"));
        if std::thread::current().name() == Some("main") {
            win::message_box(PRODUCT_NAME, &failure_text(&detail));
        }
        previous(info);
    }));
}

/// The words for a failure. Windows' error 8 when a window is made means its global atom table is full (some program
/// has filled it since Windows started; seen on 2026-12-09): nothing WaveForm can do, and a restart empties it.
fn failure_text(detail: &str) -> String {
    let log = cache::data_dir().join("engine.log");
    if ["0x80070008", "os error 8", "Not enough memory resources"].iter().any(|s| detail.contains(s)) {
        "WaveForm could not open its window: Windows has run out of the resources new windows need.\n\n\
         A program on this PC has been using them up since Windows started. Restart Windows to free them, then start \
         WaveForm again."
            .to_string()
    } else {
        format!("WaveForm stopped because of an error:\n\n{detail}\n\nThe details are in {}.", log.display())
    }
}

#[cfg(test)]
mod tests {
    use super::failure_text;

    #[test]
    fn a_full_atom_table_is_explained_and_other_failures_quoted() {
        let accesskit = r#"called `Result::unwrap()` on an `Err` value: Error { code: HRESULT(0x80070008), message: "Not enough memory resources are available to process this command." }"#;
        assert!(failure_text(accesskit).contains("Restart Windows"));
        assert!(failure_text("Os error: Not enough memory resources are available (os error 8)").contains("Restart Windows"));
        let other = failure_text("index out of bounds");
        assert!(other.contains("index out of bounds") && other.contains("engine.log") && !other.contains("Restart"));
    }
}

/// The main screen as a person uses it: drawn whole, each control found by its name the way a screen reader finds it
/// (egui's accessibility output) and clicked with the pointer where it is drawn. Written after "i can only mouse select
/// ones to the right of selected": the Quality row's first three segments had the Ids of the Look column's three (the
/// two columns are sibling Uis, which share a scope in egui), so the Look column's took their clicks and their names.
#[cfg(test)]
mod screen {
    use super::*;
    use eframe::egui::accesskit::Role;
    use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, Vec2};
    use serde_json::json;

    struct Screen {
        app: App,
        ctx: egui::Context,
        /// The window's size.
        size: Vec2,
        /// The named things of the last frame, what they are and where each is drawn.
        named: Vec<(String, Role, Rect)>,
        /// Those of them that cannot be used.
        off: Vec<String>,
        /// What egui painted to say two widgets share an Id (debug builds: "🔥 ...").
        clashes: Vec<String>,
        /// All the words drawn in the last frame.
        words: Vec<String>,
        /// What the last frame told the window to do.
        told: Vec<egui::ViewportCommand>,
    }

    fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    impl Screen {
        /// The window at the size it opens at.
        fn new(app: App) -> Screen {
            Screen::sized(app, Vec2::new(1280.0, 800.0))
        }

        fn sized(app: App, size: Vec2) -> Screen {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            ctx.enable_accesskit();
            let mut s = Screen { app, ctx, size, named: Vec::new(), off: Vec::new(), clashes: Vec::new(), words: Vec::new(), told: Vec::new() };
            for _ in 0..3 {
                s.frame(vec![]); // the layout settles
            }
            s
        }

        /// Frames until a sheet has slid in or out (0.18 s; a frame is 1/60 s here).
        fn settle(&mut self) {
            for _ in 0..20 {
                self.frame(vec![]);
            }
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.frame_of(RawInput { events, ..Default::default() });
        }

        /// The window's own X is clicked.
        fn close(&mut self) {
            let mut raw = RawInput::default();
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            self.frame_of(raw);
        }

        fn frame_of(&mut self, raw: RawInput) {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), ..raw };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(raw, |ui| {
                app.live_tick(ui.ctx());
                app.go_on_when_saved();
                app.close_request(ui.ctx());
                app.close_guard(ui.ctx());
                // As App::ui lays it out: the header, the banners and the status line, then the columns.
                egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(theme::BG)).show(ui, |ui| {
                    app.header(ui);
                    app.update_banner(ui);
                    app.whats_new_window(ui.ctx());
                    app.crash_banner(ui);
                    app.status_line(ui);
                    app.main_columns(ui, None);
                });
            });
            if let Some(update) = &out.platform_output.accesskit_update {
                self.off = update.nodes.iter().filter(|(_, node)| node.is_disabled()).filter_map(|(_, node)| Some(node.label()?.to_string())).collect();
                self.named = update
                    .nodes
                    .iter()
                    .filter_map(|(_, node)| {
                        let b = node.bounds()?;
                        Some((
                            node.label()?.to_string(),
                            node.role(),
                            Rect::from_min_max(Pos2::new(b.x0 as f32, b.y0 as f32), Pos2::new(b.x1 as f32, b.y1 as f32)),
                        ))
                    })
                    .collect();
            }
            out.textures_delta.clear();
            self.told = out.viewport_output.remove(&egui::ViewportId::ROOT).map_or(Vec::new(), |window| window.commands);
            let mut all = Vec::new();
            out.shapes.iter().for_each(|c| texts(&c.shape, &mut all));
            self.clashes.extend(all.iter().filter(|t| t.contains('🔥')).cloned());
            self.words = all;
        }

        fn says(&self, words: &str) -> bool {
            self.words.iter().any(|w| w == words)
        }

        /// Where the control called `name` is drawn (a control, not the words shown beside it).
        fn find(&self, name: &str) -> Option<Rect> {
            self.named.iter().find(|(n, role, _)| n == name && *role != Role::Label).map(|(_, _, r)| *r)
        }

        fn rect(&self, name: &str) -> Rect {
            self.find(name).unwrap_or_else(|| {
                panic!("no control named {name:?} on the screen; there are {:?}", self.named.iter().map(|(n, ..)| n.as_str()).collect::<Vec<_>>())
            })
        }

        fn press(&mut self, at: Pos2) {
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
            self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
        }

        fn click_at(&mut self, at: Pos2) {
            self.frame(vec![Event::PointerMoved(at)]);
            self.press(at);
            self.frame(vec![]);
        }

        /// A double-click, a moment after any click before it: egui counts clicks less than 0.3 s apart as one
        /// double- or triple-click.
        fn double_click_at(&mut self, at: Pos2) {
            self.settle();
            self.frame(vec![Event::PointerMoved(at)]);
            self.press(at);
            self.press(at);
            self.frame(vec![]);
        }

        fn click(&mut self, name: &str) {
            let at = self.rect(name).center();
            self.click_at(at);
        }

        /// Where the slider called `name` has its handle at `value` (0..2): egui insets the handle's travel at both
        /// ends (views::slider_inset).
        fn slider_at(&self, name: &str, value: f64) -> Pos2 {
            let rail = self.rect(name);
            let inset = views::slider_inset(&self.ctx.global_style(), rail.height());
            Pos2::new(rail.left() + inset + (rail.width() - 2.0 * inset) * (value / 2.0) as f32, rail.center().y)
        }
    }

    fn app() -> App {
        let mut app = App::for_test();
        let q = |width, height, fps, samples| model::Quality { width, height, fps, samples };
        let visual = |id: &str, title: &str, kind: &str| model::Visual {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            emblem: id == "emblem",
            backdrop: id == "emblem",
            ..Default::default()
        };
        app.info = Some(Info {
            songs: vec![model::Song {
                title: "A Song".into(),
                file: "C:\\music\\A Song.flac".into(),
                seconds: 180.0,
                lyrics: Some("timed".into()),
                lyrics_on: true,
                ..Default::default()
            }],
            visuals: vec![
                visual("emblem", "Emblem", "default"),
                visual("default_v2", "Default v2", "channel"),
                visual("default_v3", "Default v3", "channel"),
                visual("ocean", "Ocean", "world"),
                visual("default_v4", "Glasswing", "pick"),
            ],
            default: "emblem".into(),
            quality: "high".into(),
            qualities: [("draft", q(1280, 720, 30, 1)), ("standard", q(2560, 1440, 60, 2)), ("high", q(2560, 1440, 60, 4)), ("4k", q(3840, 2160, 60, 2))]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            songs_dir: "C:\\music".into(),
            output_dir: "C:\\videos".into(),
            ..Default::default()
        });
        app.settings = serde_json::json!({"video": {"quality": "high"}});
        app.selected = ["A Song".to_string()].into();
        app
    }

    /// egui itself finds two widgets with one Id (debug builds): the screen in every state it has must have none.
    #[test]
    fn no_two_controls_share_an_id() {
        let mut s = Screen::new(app());
        let check = |s: &mut Screen, state: &str| {
            s.frame(vec![]);
            s.frame(vec![]);
            assert!(s.clashes.is_empty(), "{state}: {:?}", s.clashes);
        };
        check(&mut s, "the main screen");
        for mode in [LookMode::Story, LookMode::Sets, LookMode::Pick, LookMode::Default, LookMode::Fits] {
            s.app.mode = mode;
            check(&mut s, &format!("the Look column in {mode:?}"));
        }
        s.app.open_colors();
        check(&mut s, "the Appearance sheet, reading the song's colors");
        let five = |c: &str| vec![c.to_string(); 5];
        s.app.colors.start = Some(model::Palettes {
            cover: five("#334455"),
            emblem: five("#7744aa"),
            palettes: [("ember".to_string(), five("#aa4411")), ("ocean".to_string(), five("#114488"))].into(),
            lightness: colors::HOUSE_L.to_vec(),
            ..Default::default()
        });
        s.app.colors.own.stops[1] = Some("#ff0000".into());
        s.app.colors.own.react = [Some(0.5), None, Some(1.5)];
        (s.app.colors.own.fit, s.app.colors.own.vignette, s.app.colors.own.brightness) = (0.5, 1.4, 0.6);
        check(&mut s, "the Appearance sheet, with colors, reactions, a cover size, a cover brightness and a vignette of the song's own");
        s.app.close_colors();
        s.app.open_drops();
        check(&mut s, "the Drops sheet");
        s.app.close_drops();
        s.app.open_lyrics();
        check(&mut s, "the Lyrics sheet");
        s.app.close_lyrics();
        s.app.settings_open = true;
        check(&mut s, "the Settings sheet");
        s.app.settings_open = false;
        s.app.updater.pretend_update(update::Version([9, 9, 9, 9]));
        s.app.whats_new = true;
        check(&mut s, "the update banner and What's new");
    }

    #[test]
    fn every_quality_and_every_look_mode_takes_a_click() {
        let mut s = Screen::new(app());
        let mode = s.app.mode;
        for (name, key) in [("Draft", "draft"), ("Standard", "standard"), ("4K", "4k"), ("High", "high"), ("Draft", "draft")] {
            s.click(name);
            assert_eq!(s.app.get_str(&["video", "quality"], ""), key, "clicking {name}");
            assert_eq!(s.app.mode, mode, "clicking the quality {name} changed the look mode");
        }
        for (name, m) in
            [("Story", LookMode::Story), ("Sets", LookMode::Sets), ("Pick", LookMode::Pick), ("Default", LookMode::Default), ("Fits each song", LookMode::Fits)]
        {
            s.click(name);
            assert_eq!(s.app.mode, m, "clicking {name}");
            assert_eq!(s.app.get_str(&["video", "quality"], ""), "draft", "clicking the look mode {name} changed the quality");
        }
    }

    /// Some seconds of a video again: chosen in the row about songs already made, their times typed as a clock shows them.
    #[test]
    fn a_part_of_a_video_is_chosen_and_timed() {
        let mut s = Screen::sized(app(), Vec2::new(1180.0, 760.0));
        s.app.info.as_mut().unwrap().songs[0].done = true;
        s.settle();
        assert!(s.find("From").is_none());
        s.click("Already made");
        s.settle();
        s.click("Make a part again");
        s.settle();
        assert_eq!((s.app.redo, s.app.again), (Redo::Part, [0.0, 10.0]));
        assert!(s.says("0:00.0 to 0:10.0 again") && s.clashes.is_empty(), "{:?} {:?}", s.words, s.clashes);
        for (name, typed) in [("From", "1:25"), ("to", "95.5")] {
            s.click(name);
            let select = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
            let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
            s.frame(vec![key(egui::Key::A, select)]);
            s.frame(vec![Event::Text(typed.into())]);
            s.frame(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
            s.settle();
        }
        assert_eq!(s.app.again, [85.0, 95.5]);
        assert!(s.rect("to").right() < s.size.x, "the row is within the column");
        let info = s.app.info.clone().unwrap();
        s.app.add_to_queue(&info, &["A Song".to_string()], false);
        s.settle();
        assert_eq!(s.app.queue[0].part, Some([85.0, 95.5]));
        assert!(s.words.iter().any(|w| w.starts_with("1:25.0 to 1:35.5 again")), "{:?}", s.words);
        assert!(s.find("From").is_none(), "no song is selected now");
    }

    /// Glasswing is a look of its own, under Pick, not a version of Default (the owner, 2026-12-15); Default's versions
    /// fit one row in the gallery and in Settings.
    #[test]
    fn glasswing_is_under_pick_not_default() {
        let mut s = Screen::sized(app(), Vec2::new(1180.0, 760.0));
        s.click("Pick");
        s.settle();
        assert!(s.find("Glasswing (new)").is_some(), "Glasswing is under Pick");
        s.click("Default");
        s.settle();
        assert_eq!(s.rect("Emblem (default)").top(), s.rect("Default v3").top());
        assert!(!s.named.iter().any(|(n, ..)| n.starts_with("Glasswing")), "Glasswing is not a version of Default");
        s.click("Default v3");
        assert_eq!(s.app.get_str(&["look", "default"], ""), "default_v3");

        s.app.settings_open = true;
        s.settle();
        // Settings is drawn last, above the gallery, which also has a tile named Emblem.
        let tile = |name: &str| s.named.iter().rev().find(|(n, role, _)| n == name && *role == Role::RadioButton).map(|t| t.2);
        let (first, last) = (tile("Emblem").expect("settings tile"), tile("Default v3").expect("settings tile"));
        assert_eq!(first.top(), last.top());
        assert!(last.right() < (first.left() + s.rect("Close").right()) / 2.0, "Default's versions overlap the other settings column");
        assert!(tile("Glasswing").is_none(), "Settings offers only Default's versions");
    }

    /// The song's own reactions in its Colors sheet: a slider takes a click where it is drawn and the song has its own
    /// value; "Use Settings'" or a double-click gives it back to Settings, whose value it then shows.
    #[test]
    fn a_song_reacts_its_own_way_from_its_colors_sheet() {
        let mut app = app();
        app.settings = serde_json::json!({"video": {"quality": "high"}, "react": {"camera": 0.8}});
        let mut s = Screen::new(app);
        s.app.open_colors();
        s.settle();
        assert_eq!(s.app.colors.own.react, [None; 3]);
        assert!(s.find("Use Settings'").is_none(), "nothing of the song's own yet");
        let at = s.slider_at("Camera movement", 1.5);
        s.click_at(at);
        assert_eq!(s.app.colors.own.react, [Some(1.5), None, None], "a click on the camera slider at 150 %");
        assert!(s.app.colors.dirty.is_some(), "and it is to be saved");
        s.click("Use Settings'");
        assert_eq!(s.app.colors.own.react, [None; 3], "Use Settings' gives it back to Settings");
        let at = s.slider_at("Kick brightness", 0.5);
        s.click_at(at);
        assert_eq!(s.app.colors.own.react, [None, Some(0.5), None], "a click on the kick slider at 50 %");
        s.double_click_at(at);
        assert_eq!(s.app.colors.own.react, [None; 3], "a double-click gives it back to Settings");
        let at = s.slider_at("Drop flash", 0.0);
        s.click_at(at);
        assert_eq!(s.app.colors.own.react, [None, None, Some(0.0)], "the flash off for this song");
        s.app.save_colors_now();
        assert_eq!(s.app.colors.settled, Some(serde_json::json!({"react": {"flash": 0.0}})), "what is saved and drawn with");
        assert_eq!(s.app.get_f64(&["react", "flash"], 1.0), 1.0, "Settings are as they were");
    }

    /// Settings' Encoding choice takes a click, the graphics card and back to the CPU, and says what this PC has.
    #[test]
    fn the_encoding_choice_takes_a_click() {
        // A window tall enough for the whole sheet: Encoding is low in its right column.
        let mut s = Screen::sized(app(), Vec2::new(1280.0, 2200.0));
        s.app.gpu = GpuCheck::Found("AMD".into());
        s.app.settings_open = true;
        s.settle();
        s.click("Graphics card");
        assert_eq!(s.app.get_str(&["video", "encoder"], ""), "gpu", "clicking Graphics card");
        s.settle();
        s.click("CPU");
        assert_eq!(s.app.get_str(&["video", "encoder"], ""), "cpu", "clicking CPU");
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);
    }

    /// The equalizer switch in a song's Colors sheet, beside the choice of its badge: only for a logo with one printed
    /// round its name (Settings' logo as the engine read it, or a picture chosen for the song), never for its cover or
    /// WaveForm's badge, off until it is switched on, the song's own, and inside the smallest window.
    #[test]
    fn the_badge_equalizer_switch_is_the_songs_own_and_only_for_such_a_logo() {
        let size = Vec2::new(1180.0, 760.0); // the smallest window
        let mut s = Screen::sized(app(), size);
        s.app.open_colors();
        s.settle();
        let shown = |s: &Screen| s.named.iter().any(|(n, _, _)| n == "Play its equalizer");
        assert!(!shown(&s), "WaveForm's badge has no equalizer to play");
        s.app.info.as_mut().unwrap().badge_has_equalizer = true;
        s.settle();
        assert!(shown(&s), "Settings' logo has one");
        let r = s.rect("Play its equalizer");
        assert!(r.bottom() <= size.y - 16.0 && r.right() <= size.x - 16.0, "the switch at {r:?} is cut off in a {size:?} window");
        assert!(!s.app.colors.own.equalizer && s.app.colors.own.to_value().is_none(), "off until it is chosen");
        s.click("Play its equalizer");
        assert!(s.app.colors.own.equalizer);
        assert_eq!(s.app.colors.own.to_value(), Some(serde_json::json!({"equalizer": true})), "saved with the song's colours");
        assert!(!s.app.colors.own.recolors(), "it changes no colour");
        s.click("Play its equalizer");
        assert!(!s.app.colors.own.equalizer);
        for (badge, has) in [(Some("cover"), false), (Some("waveform"), false), (Some("C:\\logos\\mine.png"), true)] {
            s.app.colors.own.badge = badge.map(str::to_string);
            s.settle();
            assert_eq!(shown(&s), has, "{badge:?}");
        }
    }

    /// The owner: the box lyrics are pasted in "is not layout responsive". It fills the Lyrics sheet down to Save and
    /// Cancel at any window size and scrolls inside, so long lyrics never push them out of the sheet.
    #[test]
    fn the_lyrics_box_fills_the_sheet_and_keeps_save_in_view() {
        let long = (1..=90).map(|k| format!("A sung line, number {k}")).collect::<Vec<_>>().join("\n");
        for size in [Vec2::new(1180.0, 760.0), Vec2::new(1600.0, 1100.0)] {
            for (text, timed) in [(long.as_str(), Some("hand")), ("One line", None)] {
                let mut s = Screen::sized(app(), size);
                s.app.lyrics.open = true;
                s.app.lyrics.song = Some("A Song".into());
                let state =
                    model::Lyrics { written: Some(text.into()), from: Some("app".into()), timed: timed.map(Into::into), on: true, ..Default::default() };
                s.app.lyrics.state = Some(state);
                s.app.lyrics.editing = Some(text.into());
                s.settle();
                let save = s.rect("Save");
                assert!(save.bottom() <= size.y - 16.0, "Save at {save:?} is cut off in a {size:?} window");
                assert!(save.bottom() >= size.y - 140.0, "Save at {save:?}: the box does not fill a {size:?} window");
            }
        }
    }

    /// Settings' sliders take a click where they are drawn, and a double-click puts one back at 100 %. In a window tall
    /// enough to show them without scrolling the sheet (in the 800-point one they are just under its fold).
    #[test]
    fn the_settings_sliders_take_a_click() {
        let mut s = Screen::sized(app(), Vec2::new(1280.0, 1000.0));
        s.app.settings_open = true;
        s.settle();
        let at = s.slider_at("Camera movement", 0.5);
        s.click_at(at);
        assert_eq!(s.app.get_f64(&["react", "camera"], 1.0), 0.5);
        s.double_click_at(at);
        assert_eq!(s.app.get_f64(&["react", "camera"], 0.0), 1.0);
    }

    /// Settings' Match colors: the logo takes each look's colors unless switched off, the cover only when switched on (the
    /// owner, 2026-12-20: "default on", then "default off for cover art"). Either changes the pictures' key.
    #[test]
    fn match_colors_is_on_for_the_logo_and_off_for_the_cover() {
        let mut s = Screen::new(app());
        s.app.settings_open = true;
        s.settle();
        let song = s.app.info.as_ref().and_then(|i| i.songs.first().cloned()).expect("a song");
        let before = s.app.still(&song, "ocean", Moment::Drop);
        s.click("Match colors: Logo");
        assert_eq!(s.app.settings.pointer("/look/badge_recolor"), Some(&serde_json::json!(false)), "on until switched off");
        let logo_off = s.app.still(&song, "ocean", Moment::Drop);
        s.click("Match colors: Cover");
        assert_eq!(s.app.settings.pointer("/look/cover_recolor"), Some(&serde_json::json!(true)), "off until switched on");
        let cover_on = s.app.still(&song, "ocean", Moment::Drop);
        assert!(before != logo_off && logo_off != cover_on && before != cover_on, "each switch makes other pictures");
    }

    /// Settings' glass logo: once a picture is chosen it shows and has its switches, each of which is on. One that cannot be
    /// used says why.
    #[test]
    fn a_glass_logo_has_its_places_to_switch_off() {
        let dir = std::env::temp_dir().join(format!("waveform-glass-logo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (clear, full) = (dir.join("mark.png"), dir.join("full.png"));
        image::RgbaImage::from_fn(300, 80, |x, _| image::Rgba([255, 255, 255, if x < 150 { 255 } else { 0 }])).save(&clear).unwrap();
        image::RgbaImage::from_pixel(300, 80, image::Rgba([255; 4])).save(&full).unwrap();
        let mut s = Screen::sized(app(), Vec2::new(1280.0, 1400.0));
        s.app.settings_open = true;
        s.settle();
        let switches = ["Opening", "Circles", "Ending", "Colors"].map(|name| format!("Glass logo: {name}"));
        assert!(switches.iter().all(|name| s.named.iter().all(|(n, ..)| n != name)), "nothing to switch without a picture");
        s.app.set_setting(&["logo", "picture"], serde_json::json!(clear));
        s.settle();
        assert!(matches!(&s.app.logo, Some((_, Ok(shown))) if shown.resolution() == [640, 171]));
        let song = s.app.info.as_ref().and_then(|i| i.songs.first().cloned()).expect("a song");
        for (name, key) in switches.iter().zip(["opening", "circle", "credits", "recolor"]) {
            let before = s.app.still(&song, "ocean", Moment::Drop);
            s.click(name);
            assert_eq!(s.app.settings.pointer(&format!("/logo/{key}")), Some(&serde_json::json!(false)), "{name}: on until switched off");
            assert_ne!(s.app.still(&song, "ocean", Moment::Drop), before, "{name}: other pictures");
        }
        s.app.set_setting(&["logo", "picture"], serde_json::json!(full));
        s.settle();
        assert!(s.words.iter().any(|w| w.contains("clear background")), "{:?}", s.words);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Everything in the Colors sheet shows in the window at the size it opens at and at the smallest it can be made:
    /// the reactions are under the badge choice, under the picture.
    #[test]
    fn the_colors_sheet_fits_the_smallest_window() {
        for size in [Vec2::new(1280.0, 800.0), Vec2::new(1180.0, 760.0)] {
            let mut s = Screen::sized(app(), size);
            s.app.open_colors();
            s.app.colors.own.react = [Some(0.5), Some(0.5), Some(0.5)];
            s.settle();
            for name in ["Camera movement", "Kick brightness", "Drop flash", "Use Settings'", "Close"] {
                let r = s.rect(name);
                assert!(r.bottom() <= size.y - 16.0 && r.right() <= size.x - 16.0, "{name} at {r:?} is cut off in a {size:?} window");
            }
        }
    }

    /// The owner: "an option for different circles for ones that use them, like to be able to choose circle_spikes for
    /// clouds". A look picked with more than one ring gets a Ring row; a ring chosen there is that look's (Settings'
    /// look.rings), Auto lets it go; a look with one ring, or rings off in Settings, has no row.
    #[test]
    fn a_look_with_a_choice_of_rings_gets_a_ring_row() {
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            let rings = ["spikes", "bars", "wave"].map(String::from).to_vec();
            info.visuals.push(model::Visual { id: "clouds".into(), title: "Clouds".into(), kind: "world".into(), rings, ..Default::default() });
        }
        (app.mode, app.picked) = (LookMode::Pick, "ocean".into());
        let mut s = Screen::new(app);
        assert!(s.find("Spikes").is_none(), "a look with no choice of rings has no Ring row");
        s.app.picked = "clouds".into();
        s.settle();
        assert!(s.clashes.is_empty(), "two controls share an Id with the Ring row: {:?}", s.clashes);
        s.click("Spikes");
        assert_eq!(s.app.settings.pointer("/look/rings/clouds"), Some(&serde_json::json!("spikes")));
        assert!(s.app.settings_dirty.is_some(), "saved a moment later");
        let queued = s.app.info.clone().map(|info| {
            s.app.add_to_queue(&info, &["A Song".to_string()], false);
            s.app.queue.last().map(|q| (q.look_words.clone(), q.settings.pointer("/look/rings/clouds").cloned()))
        });
        assert_eq!(queued.flatten(), Some(("Clouds, spikes ring".into(), Some(serde_json::json!("spikes")))), "the song keeps the ring it was added with");
        s.click("Auto");
        assert_eq!(s.app.settings.pointer("/look/rings/clouds"), None, "Auto: each song's own again");
        s.app.settings["look"]["circle"] = serde_json::json!(false);
        s.settle();
        assert!(s.find("Spikes").is_none(), "rings off in Settings: no Ring row");
    }

    /// Play on the large picture: the song starts at the moment shown, and the picture, Space, the time bar, the moments
    /// and the gallery do what they say while it plays.
    #[test]
    fn a_song_plays_on_the_large_picture() {
        use views::live::{Live, State};
        let (live, told) = Live::for_test("A Song", 30.0);
        let last = || told.try_iter().last().unwrap_or_default();
        let told_turn = |said: &Value| said["turn"].as_u64().unwrap();
        let mut app = app();
        (app.mode, app.picked, app.live) = (LookMode::Pick, "ocean".into(), live);
        let mut s = Screen::new(app);
        assert!(s.find("Place in the song").is_none());
        let small = s.rect("Play the preview").width();
        s.click("Play the preview");
        assert_eq!((&s.app.live.state, last()["from"].as_str()), (&State::Starting, Some("drop")));
        s.app.live.pretend_ready(1, 10.0);
        s.settle();
        assert_eq!(s.app.live.state, State::Playing);
        assert!(s.rect("Pause the preview").width() > 1.3 * small, "it is larger while the song plays");

        s.click("groove");
        assert_eq!((s.app.moment, last()["at"].as_f64()), (Moment::Groove, Some(4.0)));
        s.click("groove");
        assert_eq!(last()["at"].as_f64(), Some(4.0), "again: it is a place to jump to");
        s.frame(vec![Event::PointerMoved(s.rect("Pause the preview").center())]);
        s.frame(vec![]);
        let bar = s.rect("Place in the song");
        s.click_at(bar.center());
        assert!((s.app.live.place() - 15.0).abs() < 1.0, "at {}", s.app.live.place());
        assert_eq!(s.app.live.state, State::Playing);
        s.click("Pause the preview");
        assert_eq!(s.app.live.state, State::Paused);
        s.settle();
        let quarter = bar.lerp_inside(egui::vec2(0.25, 0.5));
        let button = |pressed| Event::PointerButton { pos: quarter, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        s.frame(vec![Event::PointerMoved(quarter), button(true), button(false)]);
        assert!((s.app.live.place() - 7.5).abs() < 1.0, "a quick click, at {}", s.app.live.place());
        assert_eq!(s.app.live.state, State::Paused);
        let press = |s: &mut Screen, key: Key, repeat: bool| {
            s.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE }]);
        };
        let space = |s: &mut Screen| {
            press(s, Key::Space, false);
            press(s, Key::Space, true); // held
        };
        space(&mut s);
        assert_eq!(s.app.live.state, State::Playing);
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);

        // A sheet over it pauses it, and Space belongs to the sheet.
        s.app.settings_open = true;
        s.settle();
        space(&mut s);
        assert_eq!(s.app.live.state, State::Paused);
        s.app.settings_open = false;
        s.settle();

        // Closed, the still picture is back in its place.
        s.click("Play the preview");
        assert_eq!(s.app.live.state, State::Playing);
        s.settle();
        let large = s.rect("Pause the preview").width();
        s.frame(vec![Event::PointerMoved(s.rect("Pause the preview").center() + egui::vec2(20.0, 20.0))]);
        s.frame(vec![]);
        s.click("Close the preview");
        s.settle();
        assert_eq!((&s.app.live.state, s.find("Place in the song"), last()), (&State::Off, None, serde_json::json!({"stop": true})));
        assert!(s.rect("Play the preview").width() < large / 1.3, "the gallery has its rows back");
        s.click("Play the preview");
        s.app.live.pretend_ready(told_turn(&last()), 10.0);
        s.settle();
        assert_eq!(s.app.live.state, State::Playing);

        // A render has the graphics card to itself.
        s.app.run = Some(Run {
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
            lengths: Default::default(),
            video_fps: 60.0,
        });
        s.settle();
        assert_eq!((&s.app.live.state, s.app.live.on()), (&State::Paused, false));
        s.click("Play the preview");
        space(&mut s);
        assert_eq!(s.app.live.state, State::Paused);
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);
    }

    /// A story plays as a whole. A click on a part jumps there, and a look picked for it comes in while the song goes on.
    #[test]
    fn a_story_plays_and_is_changed_meanwhile() {
        use views::live::{Live, State};
        let (live, told) = Live::for_test("A Song", 30.0);
        let last = || told.try_iter().last().unwrap_or_default();
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            for look in ["saturn", "periapsis", "orbit", "nebula", "aurora_ii", "magnetar"] {
                info.visuals.push(model::Visual {
                    id: look.into(),
                    title: look.to_uppercase(),
                    kind: "world".into(),
                    rings: vec!["none".into()],
                    ..Default::default()
                });
            }
        }
        (app.mode, app.live) = (LookMode::Story, live);
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.settle();
        assert!(s.says("Odyssey: PERIAPSIS in the drop"), "{:?}", s.words);
        s.click("Play the preview");
        let asked = last();
        assert_eq!((&asked["item"]["look"], &asked["item"]["parts"]["break"], &asked["from"]), (&"saturn".into(), &"aurora_ii".into(), &"drop".into()));
        s.app.live.pretend_ready(1, 10.0);
        s.settle();
        assert!(s.says("Odyssey on A Song"), "{:?}", s.words);

        s.click("Break: AURORA_II");
        assert_eq!((last()["at"].as_f64(), &s.app.live.state), (Some(20.0), &State::Playing));
        let told_other = s.app.live.spare_for_test();
        s.settle();
        s.click("NEBULA");
        s.settle();
        let asked = told_other.try_iter().find(|said| said.get("song").is_some()).expect("the changed story is asked for");
        assert_eq!((&asked["item"]["parts"]["break"], &asked["playing"]), (&"nebula".into(), &true.into()));
        assert_eq!(s.app.live.state, State::Playing);
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);
    }

    /// The same with the engine's processes and a song: it starts, plays in time, and another look takes over while the song
    /// goes on. WAVEFORM_TEST_LOOKS=phoenix_rising,heartwood measures other looks (four at most: the gallery shows one row).
    #[test]
    #[ignore]
    fn a_song_plays_and_changes_its_look() {
        use views::live::State;
        let _turn = engine::tests::turn();
        let (engine, rx, dir) = engine::tests::setup("live-window");
        let looks = std::env::var("WAVEFORM_TEST_LOOKS").unwrap_or("emblem,ocean".into());
        let looks: Vec<&str> = looks.split(',').collect();
        let mut app = app();
        let song = dir.join("songs").join("Two.wav").to_string_lossy().to_string();
        app.live = views::live::Live::with_song("Two", &song);
        if let Some(info) = &mut app.info {
            (info.songs[0].title, info.songs[0].file) = ("Two".into(), song);
            info.visuals = looks.iter().map(|id| model::Visual { id: id.to_string(), title: id.to_uppercase(), ..Default::default() }).collect();
            info.default = String::new();
        }
        (app.selected, app.mode, app.picked) = (["Two".to_string()].into(), LookMode::Pick, looks[0].into());
        (app.rx, app.engine) = (rx, Some(engine));
        let mut s = Screen::new(app);
        let wait = |s: &mut Screen, what: &str, so: &dyn Fn(&Screen) -> bool| {
            // The oldest picture shown meanwhile, in seconds of the song.
            let (since, mut oldest) = (Instant::now(), 0f64);
            while !so(s) {
                assert!(since.elapsed() < Duration::from_secs(60) && !matches!(s.app.live.state, State::Failed(_)), "{what}: {:?}", s.app.live.state);
                while let Ok(msg) = s.app.rx.try_recv() {
                    s.app.handle(&s.ctx.clone(), msg);
                }
                s.frame(vec![]);
                if s.app.live.state == State::Playing && s.app.live.shown().1 > 30 {
                    oldest = oldest.max(s.app.live.shown().2);
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            eprintln!("{what}: {:.2} s, the oldest picture shown {:.0} ms old", since.elapsed().as_secs_f64(), oldest * 1000.0);
            oldest
        };
        let plays = |s: &mut Screen, seconds: f64| {
            let (from, before) = (s.app.live.place(), s.app.live.shown().1);
            let oldest = wait(s, &format!("{} plays", s.app.live.shown().0), &|s| s.app.live.place() >= from + seconds);
            let shown = s.app.live.shown().1 - before;
            eprintln!("   {:.1} pictures a second", shown as f64 / seconds);
            assert!(shown as f64 > 15.0 * seconds && oldest < 0.5);
        };
        s.click("Play the preview");
        wait(&mut s, "the first look and the song", &|s| s.app.live.state == State::Playing);
        plays(&mut s, 2.0);
        for id in &looks[1..] {
            s.click(&id.to_uppercase());
            wait(&mut s, &format!("{id} takes over"), &|s| s.app.live.shown().0 == id.to_uppercase());
            assert_eq!(s.app.live.state, State::Playing, "the song goes on");
            plays(&mut s, 2.0);
        }
        s.click("calm");
        plays(&mut s, 1.0);
        s.app.live.close();
        s.app.engine.take().unwrap().shut_down();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A story: a click on a part of the song shows it and lets the gallery pick its look, the changed story is kept under
    /// a name, and it goes into the queue with every part.
    #[test]
    fn a_song_says_what_its_footage_is() {
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            info.visuals.push(model::Visual {
                id: "footage".into(),
                title: "Footage".into(),
                kind: "pick".into(),
                rings: vec!["none".into()],
                ..Default::default()
            });
        }
        app.mode = LookMode::Pick;
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.settle();
        assert!(!s.says("Its video:"), "only the look Footage has one");
        s.click("Footage (new)");
        s.settle();
        assert!(s.says("Its video:"));
        assert!(s.says("none picked yet"));
        assert!(s.find("Remove").is_none());
        let song = s.app.info.as_ref().unwrap().songs[0].clone();
        let before = (s.app.still(&song, "footage", Moment::Drop), s.app.still(&song, "ocean", Moment::Drop));

        // The engine tells of a file that is shorter than the song.
        let tell = |s: &mut Screen, told: serde_json::Value| answer(s, &song.title, || Ok(Box::new(serde_json::from_value(told.clone()).unwrap())));
        let about = |seconds: f64| json!({"width": 2560, "height": 1440, "fps": 60.0, "seconds": seconds});
        let short = "The look \"Footage\" is on screen and has no video from 1:05.2 to 3:18.0 (\"flight.mp4\" ends at 1:05.2).";
        let one = json!({"file": "D:\\films\\flight.mp4", "at": 0.0, "about": about(65.2)});
        tell(&mut s, json!({"footage": "D:\\films\\flight.mp4", "pieces": [one], "missing": [[65.2, 198.0]], "problem": short}));
        assert!(s.says("flight.mp4  \u{b7}  2560 \u{d7} 1440, 60 a second, 1:05") && s.find("Remove").is_some());
        assert!(s.says(short));
        // The next one would begin where this one ends.
        assert!(s.says("Another begins at") && s.says("1:05.2"));
        let now = s.app.info.as_ref().unwrap().songs[0].clone();
        assert_eq!(now.footage.len(), 1, "the song has it at once");
        let with_one = s.app.still(&now, "footage", Moment::Drop);
        assert_ne!(with_one, before.0, "its picture is another one with this footage");
        assert_eq!(s.app.still(&now, "ocean", Moment::Drop), before.1, "a look without footage keeps its pictures");

        // Two pieces, one of them gone from the disk. The problem is what the engine says for the look on screen.
        let two = json!([{"file": "D:\\films\\flight.mp4", "at": 0.0}, {"file": "D:\\films\\landing.mp4", "at": 65.233}]);
        let told = json!([{"about": about(65.2)}, {"problem": "The footage \"landing.mp4\" is not there any more."}]);
        tell(&mut s, json!({"footage": two, "pieces": told, "missing": [], "problem": null}));
        assert!(s.says("flight.mp4  \u{b7}  from 0:00.0  \u{b7}  2560 \u{d7} 1440, 60 a second, 1:05"));
        assert!(s.says("landing.mp4  \u{b7}  from 1:05.233  \u{b7}  cannot be read"));
        assert!(!s.says(short));
        let now = s.app.info.as_ref().unwrap().songs[0].clone();
        assert_ne!(s.app.still(&now, "footage", Moment::Drop), with_one);

        // One that cannot be read says why, and an answer about another song or to an older question says nothing.
        let turn = s.app.footage.turn();
        s.app.footage_told("Another Song".into(), turn, false, Err("no".into()));
        s.app.footage_told(song.title.clone(), turn - 1, false, Err("late".into()));
        s.app.footage_told(song.title.clone(), turn, false, Err("This is not a video.".into()));
        s.settle();
        assert!(s.says("This is not a video.") && !s.says("late"));
        // Another song has none.
        assert!(!s.says("none picked yet"));
        s.app.info.as_mut().unwrap().songs[0].footage.clear();
        s.settle();
        assert!(s.says("none picked yet") && s.find("Remove").is_none() && !s.says("This is not a video."));
        // A story that has the look in one part needs footage there only, and the next piece would begin with it.
        tell(&mut s, json!({"footage": null, "pieces": [], "missing": [[42.5, 61.867]], "problem": null}));
        assert!(s.says("none picked yet, needed from 0:42.5 to 1:01.867") && s.says("0:42.5"));
    }

    /// The look Footage picked, with two songs in the list and the first one shown.
    fn footage_screen() -> Screen {
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            info.visuals.push(model::Visual { id: "footage".into(), title: "Footage".into(), kind: "pick".into(), ..Default::default() });
            info.songs.push(model::Song { title: "B Song".into(), seconds: 120.0, ..info.songs[0].clone() });
        }
        (app.mode, app.picked) = (LookMode::Pick, "footage".into());
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.settle();
        s
    }

    /// The engine answers what the footage of the song shown is, until nothing more is asked. (Where it names other files than the
    /// list of songs did, these are asked about once more.)
    fn answer(s: &mut Screen, song: &str, told: impl Fn() -> std::result::Result<Box<model::Footage>, String>) {
        for _ in 0..3 {
            let turn = s.app.footage.turn();
            s.app.footage_told(song.into(), turn, false, told());
            s.settle();
            if s.app.footage.turn() == turn {
                return;
            }
        }
        panic!("it goes on asking");
    }

    /// The engine's answer about files that begin at these moments.
    fn footage_of(files: &[(&str, f64)], missing: &[(f64, f64)]) -> std::result::Result<Box<model::Footage>, String> {
        let about = json!({"width": 2560, "height": 1440, "fps": 60.0, "seconds": 9.0});
        let list: Vec<_> = files.iter().map(|(file, at)| json!({"file": file, "at": at, "about": about})).collect();
        Ok(Box::new(serde_json::from_value(json!({"footage": list, "pieces": list, "missing": missing})).unwrap()))
    }

    /// Answers come in any order. What was saved last is what a song has, whatever an older question brings and whichever song is shown.
    #[test]
    fn a_late_answer_does_not_undo_a_songs_footage() {
        let mut s = footage_screen();
        let has =
            |s: &Screen, k: usize| s.app.info.as_ref().unwrap().songs[k].footage.iter().map(|p| p.file.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let list = |s: &Screen, k: usize, footage: Vec<waveform_engine::footage::Piece>| {
            let mut info = s.app.info.clone().unwrap();
            info.songs[k].footage = footage;
            Ok(Box::new(info))
        };
        let (question, songs_asked) = (s.app.footage.turn(), s.app.saves_sent);
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0), ("b.mp4", 20.0)]));
        s.app.footage_told("A Song".into(), save, true, footage_of(&[("a.mp4", 10.0), ("b.mp4", 20.0)], &[]));
        assert_eq!(has(&s, 0), ["a.mp4", "b.mp4"]);
        let still = s.app.still(&s.app.info.as_ref().unwrap().songs[0].clone(), "footage", Moment::Drop);
        // The question from before it, and the list of songs from before it.
        s.app.footage_told("A Song".into(), question, false, footage_of(&[("a.mp4", 10.0)], &[(20.0, 30.0)]));
        let (ctx, old) = (s.ctx.clone(), list(&s, 0, vec![]));
        s.app.handle(&ctx, engine::Msg::Info { saves: songs_asked, result: old });
        s.settle();
        assert_eq!(has(&s, 0), ["a.mp4", "b.mp4"]);
        assert!(s.words.iter().any(|w| w.starts_with("a.mp4")) && s.words.iter().any(|w| w.starts_with("b.mp4")));
        assert_eq!(s.app.still(&s.app.info.as_ref().unwrap().songs[0].clone(), "footage", Moment::Drop), still);
        // A list that was asked for after it is believed.
        let new = list(&s, 1, vec![waveform_engine::footage::Piece { file: "x.mp4".into(), at: 0.0 }]);
        let count = s.app.saves_sent;
        s.app.handle(&ctx, engine::Msg::Info { saves: count, result: new });
        assert_eq!((has(&s, 0).len(), has(&s, 1)), (2, vec!["x.mp4".to_string()]));

        // Another song is shown while the first one's is being saved: it is asked about at once, and has nothing of the first one's.
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0), ("b.mp4", 20.0), ("c.mp4", 30.0)]));
        s.app.selected = ["B Song".to_string()].into();
        s.settle();
        let question = s.app.footage.turn();
        assert!(question > save && s.words.iter().any(|w| w.starts_with("x.mp4")) && !s.words.iter().any(|w| w.starts_with("a.mp4")));
        s.app.footage_told("A Song".into(), save, true, footage_of(&[("a.mp4", 10.0), ("b.mp4", 20.0), ("c.mp4", 30.0)], &[]));
        s.app.footage_told("B Song".into(), question, false, footage_of(&[("x.mp4", 0.0)], &[(9.0, 120.0)]));
        s.settle();
        assert_eq!((has(&s, 0).len(), has(&s, 1)), (3, vec!["x.mp4".to_string()]));
        assert!(s.says("0:09.0") && s.find("Choose…").is_some());
        // Nor is it lost when that could not be saved.
        s.app.footage_told("A Song".into(), save, true, Err("The disk is full.".into()));
        s.settle();
        assert!(s.says("A Song: not saved. The disk is full.") && has(&s, 0).len() == 3);
    }

    /// While a song's footage is being saved it cannot be changed again, not after another song was shown either: the list here is still
    /// the one from before, and a change made of that would undo what is being saved.
    #[test]
    fn footage_is_not_changed_while_it_is_saved() {
        let mut s = footage_screen();
        let show = |s: &mut Screen, song: &str| {
            s.app.selected = [song.to_string()].into();
            s.settle();
        };
        let told = |s: &mut Screen, song: &str, turn: u64, saved: bool, files: &[(&str, f64)]| {
            s.app.footage_told(song.into(), turn, saved, footage_of(files, &[]));
        };
        let locked = |s: &Screen| (s.off.contains(&"Remove".to_string()), s.off.contains(&"Saving…".to_string()));
        let has = |s: &Screen, name: &str| s.words.iter().any(|w| w.starts_with(name));
        answer(&mut s, "A Song", || footage_of(&[("a.mp4", 10.0)], &[]));
        assert_eq!((locked(&s), s.find("Replace…").is_some()), ((false, false), true));

        // b.mp4 is chosen. Then another song is shown, which can be changed at once, and then the first one again.
        let both = [("a.mp4", 10.0), ("b.mp4", 20.0)];
        let save = s.app.footage_saves("A Song", &pieces_of(&both));
        s.settle();
        assert_eq!(locked(&s), (true, true));
        show(&mut s, "B Song");
        answer(&mut s, "B Song", || footage_of(&[("x.mp4", 0.0)], &[]));
        assert_eq!(locked(&s), (false, false));
        let turn = s.app.footage.turn();
        show(&mut s, "A Song");
        assert_eq!((locked(&s), has(&s, "a.mp4")), ((true, true), true));
        assert_eq!(s.app.footage.turn(), turn, "nothing is asked that would be old before it is told");
        // Neither the answer to what was asked then nor a beginning that somebody sets opens it.
        let late = s.app.footage.turn();
        told(&mut s, "A Song", late, false, &[("a.mp4", 10.0)]);
        s.app.footage.begin_at(50.0);
        s.settle();
        assert_eq!(locked(&s), (true, true));

        // It is saved. What was asked before that is old by now, and is asked again.
        told(&mut s, "A Song", save, true, &both);
        told(&mut s, "A Song", late, false, &[("a.mp4", 10.0)]);
        s.settle();
        assert_eq!((locked(&s), has(&s, "a.mp4"), has(&s, "b.mp4")), ((false, false), true, true));
        assert!(s.app.footage.turn() > late && s.says("0:50.0") && s.find("Choose…").is_some(), "the beginning that was set stays");

        // One that could not be saved opens it as well, and says why.
        let save = s.app.footage_saves("A Song", &[]);
        show(&mut s, "B Song");
        show(&mut s, "A Song");
        assert!(locked(&s).0);
        s.app.footage_told("A Song".into(), save, true, Err("The disk is full.".into()));
        s.settle();
        assert_eq!((locked(&s).0, has(&s, "b.mp4"), s.says("A Song: not saved. The disk is full.")), (false, true, true));
        answer(&mut s, "A Song", || footage_of(&both, &[]));
        assert_eq!((locked(&s), s.says("A Song: not saved. The disk is full.")), ((false, false), true));
    }

    fn pieces_of(files: &[(&str, f64)]) -> Vec<waveform_engine::footage::Piece> {
        files.iter().map(|&(file, at)| waveform_engine::footage::Piece { file: file.into(), at }).collect()
    }

    /// The screen of `footage_screen` with an engine of which nothing is heard: what it would say is told by the test.
    fn footage_screen_that_renders() -> Screen {
        let mut s = footage_screen();
        s.app.engine = Some(engine::tests::nowhere(std::sync::mpsc::channel().0));
        s
    }

    /// The song being made is done, or the engine stopped without a word.
    fn render_ends(s: &mut Screen, well: bool) {
        let (ctx, run) = (s.ctx.clone(), s.app.runs);
        if well {
            s.app.handle(&ctx, engine::Msg::Render { run, event: model::Event::End { rendered: 1, failed: 0 } });
        }
        s.app.handle(&ctx, engine::Msg::RenderExited { run, code: well.then_some(0), log: String::new() });
        s.settle();
    }

    fn pump(s: &mut Screen, until: impl Fn(&App) -> bool) {
        let since = Instant::now();
        while !until(&s.app) {
            assert!(since.elapsed() < Duration::from_secs(120), "{:?}", s.words);
            if let Ok(msg) = s.app.rx.recv_timeout(Duration::from_millis(20)) {
                s.app.handle(&s.ctx.clone(), msg);
            }
            s.frame(vec![]);
        }
    }

    /// Render pressed while the song's footage is being saved: its video starts when that is done, and never with the footage from
    /// before.
    #[test]
    fn a_render_waits_for_its_songs_footage() {
        const WAITS: &str = "Its footage is being saved. It starts after that.";
        let waits = |s: &Screen| s.app.run.as_ref().is_some_and(|run| run.waits && !run.ended) && s.app.in_progress.is_none();
        let making = |s: &Screen| s.app.in_progress.as_ref().map(|item| item.title.clone());
        let saved = |s: &mut Screen, turn: u64| {
            s.app.footage_told("A Song".into(), turn, true, footage_of(&[("a.mp4", 10.0)], &[]));
            s.settle();
        };
        let mut s = footage_screen_that_renders();
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.click("Render");
        s.settle();
        assert!(waits(&s) && s.says(WAITS) && s.app.runs == 0 && s.app.queue.len() == 1);
        saved(&mut s, save);
        assert_eq!((waits(&s), making(&s), s.app.runs, s.says(WAITS)), (false, Some("A Song".into()), 1, false));
        // The engine stops: the song is first in the queue again, and the run has ended.
        render_ends(&mut s, false);
        assert_eq!((s.app.queue[0].title.as_str(), s.app.rendering()), ("A Song", false));

        // It could not be saved: the song stays in the queue, the reason is there, and Render makes it with the footage it has.
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.click("Render the queue");
        s.settle();
        assert!(waits(&s));
        s.app.footage_told("A Song".into(), save, true, Err("The disk is full.".into()));
        s.settle();
        let run = s.app.run.as_ref().unwrap();
        assert!(run.ended && run.error.as_ref().unwrap().contains("could not be saved: The disk is full."), "{:?}", run.error);
        assert_eq!((s.app.queue.len(), s.app.runs, s.app.rendering()), (1, 1, false));
        s.click("Render the queue");
        assert_eq!((making(&s), s.app.runs), (Some("A Song".into()), 2));
        render_ends(&mut s, false);

        // Stopped while it waits: nothing starts when the footage is saved.
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.click("Render the queue");
        s.settle();
        assert!(waits(&s));
        s.app.stop_run();
        s.settle();
        assert!(s.app.run.as_ref().is_some_and(|run| run.ended && run.stopped));
        saved(&mut s, save);
        assert_eq!((making(&s), s.app.runs, s.app.queue.len()), (None, 2, 1));

        // Taken out of the queue while it waits: there is nothing to do.
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.click("Render the queue");
        s.settle();
        assert!(waits(&s));
        s.app.queue.clear();
        s.settle();
        assert!(s.app.run.as_ref().is_some_and(|run| run.ended) && s.app.runs == 2);
        saved(&mut s, save);

        // Another song is first: that one is made meanwhile, and the next one waits when its turn comes.
        let info = s.app.info.clone().unwrap();
        s.app.add_to_queue(&info, &["B Song".to_string(), "A Song".to_string()], false);
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.app.start_render(&info);
        assert_eq!((making(&s), s.app.runs), (Some("B Song".into()), 3));
        render_ends(&mut s, true);
        assert!(waits(&s) && s.says(WAITS) && s.app.rendering());
        saved(&mut s, save);
        assert_eq!((waits(&s), making(&s), s.app.runs), (false, Some("A Song".into()), 4));
    }

    /// A song whose footage could not be saved is not made with the footage from before when its turn comes, however many songs were made
    /// since. It is when somebody has chosen the footage again, or presses Render.
    #[test]
    fn a_failed_save_is_remembered_till_the_songs_turn() {
        const MARK: &str = "Its footage was not saved";
        let making = |s: &Screen| s.app.in_progress.as_ref().map(|item| item.title.clone());
        let waiting = |s: &Screen| s.app.queue.iter().map(|item| item.title.clone()).collect::<Vec<_>>();
        let save = |s: &mut Screen| s.app.footage_saves("A Song", &pieces_of(&[("new.mp4", 0.0)]));
        let fail = |s: &mut Screen, turn: u64| {
            s.app.footage_told("A Song".into(), turn, true, Err("The disk is full.".into()));
            s.settle();
        };
        // The first of these is being made, A Song is the last one, and it has footage that would do.
        let begin = |titles: &[&str], look: &str| {
            let mut s = footage_screen_that_renders();
            let mut info = s.app.info.clone().unwrap();
            info.songs[0].footage = pieces_of(&[("old.mp4", 0.0)]);
            info.songs.push(model::Song { title: "C Song".into(), ..info.songs[1].clone() });
            s.app.info = Some(info.clone());
            s.settle();
            for title in titles {
                s.app.picked = if *title == "A Song" { look } else { "footage" }.into();
                s.app.add_to_queue(&info, &[title.to_string()], false);
            }
            s.app.picked = "footage".into();
            s.app.start_render(&info);
            assert_eq!((making(&s).as_deref(), s.app.runs), (Some(titles[0]), 1));
            s
        };
        let refused = |s: &Screen, runs: u64| {
            let run = s.app.run.as_ref().unwrap();
            assert!(run.ended && !s.app.rendering(), "nothing is made any more");
            assert_eq!((making(s), waiting(s), s.app.runs), (None, vec!["A Song".to_string()], runs));
            let error = run.error.as_ref().unwrap();
            assert!(error.contains("\"A Song\" was not started") && error.contains("The disk is full.") && s.says(MARK), "{error}");
        };

        // It fails while the song before it is being made, and that one is finished.
        let mut s = begin(&["B Song", "A Song"], "footage");
        let turn = save(&mut s);
        fail(&mut s, turn);
        assert!(making(&s).as_deref() == Some("B Song") && s.app.rendering() && s.says(MARK), "it is said at once");
        render_ends(&mut s, true);
        refused(&s, 1);
        // Render makes it with what it had.
        s.click("Render the queue");
        assert_eq!((making(&s).as_deref(), s.app.runs, s.says(MARK)), (Some("A Song"), 2, false));

        // The other way round, and with one more song between the two.
        let mut s = begin(&["B Song", "A Song"], "footage");
        let turn = save(&mut s);
        render_ends(&mut s, true);
        assert!(s.app.run.as_ref().is_some_and(|run| run.waits));
        fail(&mut s, turn);
        refused(&s, 1);
        let mut s = begin(&["B Song", "C Song", "A Song"], "footage");
        let turn = save(&mut s);
        fail(&mut s, turn);
        render_ends(&mut s, true);
        assert_eq!((making(&s).as_deref(), waiting(&s), s.app.runs), (Some("C Song"), vec!["A Song".to_string()], 2));
        render_ends(&mut s, true);
        refused(&s, 2);

        // Chosen again meanwhile, and saved: it is made in its turn. While that is being saved it waits.
        for early in [true, false] {
            let mut s = begin(&["B Song", "A Song"], "footage");
            let turn = save(&mut s);
            fail(&mut s, turn);
            let turn = save(&mut s);
            s.settle();
            assert!(!s.says(MARK));
            if early {
                s.app.footage_told("A Song".into(), turn, true, footage_of(&[("new.mp4", 0.0)], &[]));
            }
            render_ends(&mut s, true);
            if !early {
                assert!(s.app.run.as_ref().is_some_and(|run| run.waits && !run.ended) && making(&s).is_none());
                s.app.footage_told("A Song".into(), turn, true, footage_of(&[("new.mp4", 0.0)], &[]));
                s.settle();
            }
            assert_eq!((making(&s).as_deref(), s.app.runs), (Some("A Song"), 2));
        }

        // In another look its footage is not on screen, so it does not matter.
        let mut s = begin(&["B Song", "A Song"], "ocean");
        let turn = save(&mut s);
        fail(&mut s, turn);
        assert!(!s.says(MARK));
        render_ends(&mut s, true);
        assert_eq!((making(&s).as_deref(), s.app.runs), (Some("A Song"), 2));
    }

    /// Render makes one song with the footage that it has: the one that the queue stopped at. The others whose footage could not be saved
    /// still stop it, also after WaveForm was closed and opened again.
    #[test]
    fn render_takes_the_footage_from_before_for_one_song_only() {
        const MARK: &str = "Its footage was not saved";
        #[derive(Default)]
        struct Kept(HashMap<String, String>);
        impl eframe::Storage for Kept {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.into(), value);
            }
            fn remove_string(&mut self, key: &str) {
                self.0.remove(key);
            }
            fn flush(&mut self) {}
        }
        let new = [("new.mp4", 0.0)];
        let fail = |s: &mut Screen, song: &str| {
            let turn = s.app.footage_saves(song, &pieces_of(&new));
            s.app.footage_told(song.into(), turn, true, Err(format!("No room for {song}.")));
            s.settle();
        };
        let save = |s: &mut Screen, song: &str| {
            let turn = s.app.footage_saves(song, &pieces_of(&new));
            s.app.footage_told(song.into(), turn, true, footage_of(&new, &[]));
            s.settle();
        };
        let queue = |s: &mut Screen, titles: &[&str]| {
            let info = s.app.info.clone().unwrap();
            for title in titles {
                s.app.add_to_queue(&info, &[title.to_string()], false);
            }
            s.settle();
        };
        // The song that is made, how many wait, how many of these are marked, and how many renders have begun.
        let state = |s: &Screen| {
            let making = s.app.in_progress.as_ref().map_or(String::new(), |item| item.title.clone());
            (making, s.app.queue.len(), s.words.iter().filter(|w| *w == MARK).count(), s.app.runs)
        };
        let making = |song: &str, waiting: usize, marked: usize, runs: u64| (song.to_string(), waiting, marked, runs);
        let stopped_at = |s: &Screen, song: &str| {
            let run = s.app.run.as_ref().unwrap();
            let why = format!("\"{song}\" was not started, because its footage could not be saved: No room for {song}.");
            assert!(run.ended && s.app.queue[0].title == song && s.words.iter().any(|w| w.starts_with(&why)), "{:?} {:?}", run.error, s.words);
        };
        let begin = || {
            let mut s = footage_screen_that_renders();
            let info = s.app.info.as_mut().unwrap();
            info.songs.push(model::Song { title: "C Song".into(), ..info.songs[1].clone() });
            info.songs.iter_mut().for_each(|song| song.footage = pieces_of(&[("old.mp4", 0.0)]));
            s
        };
        // B Song is made, and neither of the other two could be saved meanwhile.
        let stopped = || {
            let mut s = begin();
            queue(&mut s, &["B Song", "A Song", "C Song"]);
            s.click("Render the queue");
            fail(&mut s, "A Song");
            fail(&mut s, "C Song");
            assert_eq!(state(&s), making("B Song", 2, 2, 1));
            render_ends(&mut s, true);
            assert_eq!(state(&s), making("", 2, 2, 1));
            stopped_at(&s, "A Song");
            s
        };

        // The first of the two is chosen again, or Render says that it is well as it is. The other one waits for a word of its own.
        for again in [true, false] {
            let mut s = stopped();
            if again {
                save(&mut s, "A Song");
            }
            s.click("Render the queue");
            assert_eq!(state(&s), making("A Song", 1, 1, 2), "chosen again: {again}");
            render_ends(&mut s, true);
            assert_eq!(state(&s), making("", 1, 1, 2), "chosen again: {again}");
            stopped_at(&s, "C Song");
            s.click("Render the queue");
            assert_eq!(state(&s), making("C Song", 0, 0, 3), "chosen again: {again}");
        }

        // It is chosen again and fails again: that is news, and said before anything is made. So is it of the next one when the first
        // one is taken out of the queue.
        let mut s = stopped();
        fail(&mut s, "A Song");
        s.click("Render the queue");
        assert_eq!(state(&s), making("", 2, 2, 1));
        stopped_at(&s, "A Song");
        s.app.queue.remove(0);
        s.settle();
        s.click("Render the queue");
        assert_eq!(state(&s), making("", 1, 1, 1));
        stopped_at(&s, "C Song");
        assert!(s.app.footage_failed.contains_key("A Song"));

        // Another song's render takes nothing from those that are not in the queue.
        let mut s = begin();
        fail(&mut s, "A Song");
        queue(&mut s, &["B Song"]);
        s.click("Render the queue");
        render_ends(&mut s, true);
        queue(&mut s, &["A Song"]);
        assert_eq!(state(&s), making("", 1, 1, 1));
        s.click("Render the queue");
        assert_eq!(state(&s), making("", 1, 1, 1));
        stopped_at(&s, "A Song");
        s.click("Render the queue");
        assert_eq!(state(&s), making("A Song", 0, 0, 2));

        // Closed and opened again. Only what waits is kept.
        let mut s = stopped();
        s.app.queue.pop();
        let mut storage = Kept::default();
        eframe::App::save(&mut s.app, &mut storage);
        let saved: Saved = eframe::get_value(&storage, eframe::APP_KEY).unwrap();
        let mut app = App::bare(saved, Arc::new(update::UpdateService::new(update::Version::default())));
        assert_eq!(app.footage_failed.keys().collect::<Vec<_>>(), ["A Song"]);
        (app.info, app.engine, app.settings) = (s.app.info.take(), s.app.engine.take(), s.app.settings.clone());
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.settle();
        assert_eq!(state(&s), making("", 1, 1, 0));
        s.click("Render the queue");
        assert_eq!(state(&s), making("", 1, 1, 0));
        stopped_at(&s, "A Song");
        s.click("Render the queue");
        assert_eq!(state(&s), making("A Song", 0, 0, 1));
    }

    /// The window closed while a song's footage is being saved: it closes when that is done, and stays when it could not be.
    #[test]
    fn a_close_waits_for_a_songs_footage() {
        use egui::ViewportCommand::{CancelClose, Close};
        const SAYS: &str = "Saving a song's footage";
        let mut s = footage_screen_that_renders();
        s.close();
        assert!(!s.told.contains(&CancelClose), "there is nothing to wait for");

        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.close();
        assert!(s.told.contains(&CancelClose) && !s.told.contains(&Close));
        s.settle();
        assert!(s.says(SAYS) && !s.told.contains(&Close));
        s.app.footage_told("A Song".into(), save, true, Err("The disk is full.".into()));
        s.settle();
        assert!(!s.says(SAYS) && !s.app.closing && s.words.iter().any(|w| w.contains("Still open: the footage of \"A Song\" was not saved.")));
        assert!(s.says("The disk is full."), "{:?}", s.words);

        // Stay open: it does, saved or not.
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.close();
        s.settle();
        s.click("Stay open");
        s.app.footage_told("A Song".into(), save, true, footage_of(&[("a.mp4", 10.0)], &[]));
        s.settle();
        assert!(!s.app.closing && !s.says(SAYS));

        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.close();
        s.app.footage_told("A Song".into(), save, true, footage_of(&[("a.mp4", 10.0)], &[]));
        s.frame(vec![]);
        assert!(s.told.contains(&Close) && s.app.closing);
        s.close();
        assert!(!s.told.contains(&CancelClose));

        // With a render the question is that one first. Its answer does not leave the footage behind.
        let mut s = footage_screen_that_renders();
        let save = s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.click("Render");
        s.settle();
        s.close();
        s.settle();
        assert!(s.says("A render is running") && !s.says(SAYS));
        s.click("Stop and close");
        s.settle();
        assert!(s.says(SAYS) && !s.app.closing && s.app.run.as_ref().is_some_and(|run| run.ended));
        s.app.footage_told("A Song".into(), save, true, footage_of(&[("a.mp4", 10.0)], &[]));
        s.frame(vec![]);
        assert!(s.told.contains(&Close) && s.app.runs == 0);

        let mut s = footage_screen_that_renders();
        s.app.footage_saves("A Song", &pieces_of(&[("a.mp4", 10.0)]));
        s.close();
        s.settle();
        assert!(s.words.iter().any(|w| w.contains("If you close it now, what you changed may not be saved.")), "{:?}", s.words);
        s.click("Close now");
        assert!(s.app.closing);
    }

    /// A question about the footage that has no answer is not taken for one that nothing is missing: it says why, and asks again when
    /// somebody wants it. Where somebody has set the beginning a file can still be chosen.
    #[test]
    fn a_failed_question_about_footage_can_be_asked_again() {
        let mut s = footage_screen();
        let fail = |s: &mut Screen| {
            let turn = s.app.footage.turn();
            s.app.footage_told("A Song".into(), turn, false, Err("The song could not be read.".into()));
            s.settle();
            turn
        };
        let tell = |s: &mut Screen, missing: &[(f64, f64)]| answer(s, "A Song", || footage_of(&[("a.mp4", 42.5)], missing));
        // The very first one.
        let turn = fail(&mut s);
        assert!(s.says("The song could not be read.") && s.off.contains(&"Choose…".to_string()) && !s.says("0:00.0"));
        assert_eq!(s.app.footage.turn(), turn, "it does not ask by itself");
        s.app.footage.begin_at(50.0);
        s.settle();
        assert!(!s.off.contains(&"Choose…".to_string()) && s.says("0:50.0"));
        s.click("Try again");
        s.settle();
        assert!(s.app.footage.turn() == turn + 1 && s.find("Try again").is_none() && !s.says("The song could not be read."));
        assert!(s.says("0:50.0"), "the beginning that was set stays");
        tell(&mut s, &[(51.5, 61.0)]);

        // Known for High, and not for Draft: what was missing there does not count here.
        let mut s = footage_screen();
        tell(&mut s, &[(51.5, 61.0)]);
        assert!(s.says("0:51.5") && s.find("Choose…").is_some());
        s.app.settings = json!({"video": {"quality": "draft"}});
        s.settle();
        fail(&mut s);
        assert!(!s.says("0:51.5") && s.off.contains(&"Choose…".to_string()) && s.find("Try again").is_some());
        assert!(s.words.iter().any(|w| w.starts_with("a.mp4") && w.contains("2560")), "what the file is stays in sight: {:?}", s.words);
        s.click("Try again");
        s.settle();
        tell(&mut s, &[(52.0, 61.0)]);
        assert!(s.says("0:52.0") && !s.off.contains(&"Choose…".to_string()));
    }

    /// A clip or a song that was written again is another one, also within a second: its footage is asked about again and its pictures
    /// have other names. So it is when silence is cut off or not, which moves the whole song.
    #[test]
    fn a_file_written_again_is_asked_about_again() {
        let dir = std::env::temp_dir().join(format!("waveform-again-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (song, clip) = (dir.join("A Song.wav"), dir.join("a.mp4"));
        let write = |file: &std::path::Path, ms: u64| {
            std::fs::write(file, "x").unwrap();
            let at = std::time::UNIX_EPOCH + Duration::from_millis(1_800_000_000_000 + ms);
            std::fs::File::options().append(true).open(file).unwrap().set_modified(at).unwrap();
        };
        write(&song, 0);
        write(&clip, 0);
        let mut s = footage_screen();
        if let Some(info) = s.app.info.as_mut() {
            info.songs[0].file = song.to_string_lossy().into_owned();
            info.songs[0].footage = vec![waveform_engine::footage::Piece { file: clip.clone(), at: 0.0 }];
        }
        s.settle();
        let now = |s: &Screen| {
            let song = s.app.info.as_ref().unwrap().songs[0].clone();
            (s.app.footage.turn(), s.app.still(&song, "footage", Moment::Drop), s.app.still(&song, "ocean", Moment::Drop))
        };
        let mut before = now(&s);
        s.settle();
        assert_eq!(now(&s), before, "nothing has changed");
        type Change<'a> = &'a dyn Fn(&mut Screen);
        let changes: [(&str, Change, bool); 4] = [
            ("the clip", &|_| write(&clip, 300), false),
            ("the song", &|_| write(&song, 300), true),
            ("trim_silence", &|s| s.app.settings["timing"]["trim_silence"] = json!(false), true),
            ("real_drums", &|s| s.app.settings["timing"]["real_drums"] = json!(true), true),
        ];
        for (what, change, others) in changes {
            change(&mut s);
            cache::forget_times(); // as each new list of songs does
            s.settle();
            let after = now(&s);
            assert!(after.0 > before.0 && after.1 != before.1, "{what}");
            assert_eq!(after.2 != before.2, others, "{what}: a look without footage");
            before = after;
        }

        // It is written again after it was asked about, and the new list of songs comes just before the answer, which is about the file
        // from before. That answer is not taken for one about this file. So it is with a file that is being saved.
        let clips = [(clip.to_str().unwrap(), 0.0)];
        let known = |s: &Screen| s.find("Choose…").is_some() && !s.off.contains(&"Choose…".to_string());
        // A list of songs brings the settings as they are saved. After this one nothing changes but the file.
        let listed = |s: &mut Screen| {
            let (ctx, saves, info) = (s.ctx.clone(), s.app.saves_sent, s.app.info.clone().unwrap());
            s.app.handle(&ctx, engine::Msg::Info { saves, result: Ok(Box::new(info)) });
        };
        listed(&mut s);
        s.settle();
        let turn = s.app.footage.turn();
        listed(&mut s);
        s.settle();
        assert_eq!(s.app.footage.turn(), turn, "nothing has changed");
        for (k, saved) in [(1, false), (2, true)] {
            let turn = if saved { s.app.footage_saves("A Song", &pieces_of(&clips)) } else { s.app.footage.turn() };
            write(&clip, 300 + k);
            listed(&mut s);
            let ctx = s.ctx.clone();
            s.app.handle(&ctx, engine::Msg::Footage { song: "A Song".into(), turn, saved, result: footage_of(&clips, &[(9.0, 20.0)]) });
            s.settle();
            assert!(s.app.footage.turn() == turn + 1 && !known(&s), "it is asked about again, saved: {saved}");
            answer(&mut s, "A Song", || footage_of(&clips, &[(12.0, 20.0)]));
            assert!(s.app.footage.turn() == turn + 1 && known(&s) && s.says("0:12.0"), "saved: {saved}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The whole way with the engine: a clip is chosen and Render pressed at once. The video shows that clip and not the one before,
    /// and one that is no video changes nothing.
    #[test]
    #[ignore]
    fn a_clip_chosen_just_before_render_is_in_the_video() {
        let _turn = engine::tests::turn();
        let (engine, rx, dir) = engine::tests::setup_apart("clip-render");
        let clip = |name: &str, color: &str| {
            let file = dir.join(name);
            let source = format!("color={color}:s=320x180:r=30:d=26");
            let made =
                std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", &source, "-pix_fmt", "yuv420p"]).arg(&file).status();
            assert!(made.unwrap().success());
            waveform_engine::footage::Piece { file, at: 0.0 }
        };
        let (old, new) = (clip("old.mp4", "red"), clip("new.mp4", "blue"));
        std::fs::write(dir.join("text.mp4"), "no video").unwrap();
        let kept = || std::fs::read_to_string(dir.join("root").join("user.json")).unwrap();
        engine.save_settings(json!({"songs_dir": dir.join("songs"), "output_dir": dir.join("out"), "video": {"quality": "draft"}}));
        let mut app = App::for_test();
        (app.rx, app.engine) = (rx, Some(engine));
        (app.mode, app.picked, app.selected_on_start) = (LookMode::Pick, "footage".into(), true);
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.app.engine.as_ref().unwrap().info(0);
        pump(&mut s, |app| app.info.is_some());
        s.app.selected = ["One".to_string()].into();
        s.settle();
        let choose = |s: &mut Screen, piece: &waveform_engine::footage::Piece| {
            let turn = s.app.footage_saves("One", std::slice::from_ref(piece));
            let set = sets::Set::of("footage");
            s.app.engine.as_ref().unwrap().footage("One", &set, "draft", Some(std::slice::from_ref(piece)), turn);
        };
        choose(&mut s, &old);
        pump(&mut s, |app| app.footage_saving.is_empty());
        assert!(kept().contains("old.mp4"));
        // Saved beside another change: neither is lost.
        choose(&mut s, &new);
        s.app.settings["title"]["show"] = json!("off");
        s.app.settings_dirty = Some(Instant::now());
        s.frame(vec![]);
        s.click("Render");
        assert!(s.app.run.as_ref().is_some_and(|run| run.waits) && s.app.runs == 0);
        pump(&mut s, |app| app.run.as_ref().is_some_and(|run| run.ended));
        let run = s.app.run.as_ref().unwrap();
        assert_eq!((run.rendered, &run.error), (1, &None), "{:?}", run.finished.iter().map(|f| &f.message).collect::<Vec<_>>());
        assert!(kept().contains("new.mp4") && kept().contains("off") && !kept().contains("old.mp4"), "{}", kept());
        let note: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("out").join("One.look.json")).unwrap()).unwrap();
        assert!(note["footage"][0]["file"].as_str().unwrap().ends_with("new.mp4"), "{note}");
        // The middle of its picture is blue.
        let blue = |video: &std::path::Path| {
            let raw = std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-ss", "12", "-i"])
                .arg(video)
                .args(["-frames:v", "1", "-vf", "scale=1:1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
                .output()
                .unwrap()
                .stdout;
            assert!(raw[2] > 150 && raw[0] < 60, "{raw:?}");
        };
        blue(&dir.join("out").join("One.mp4"));

        let before = kept();
        choose(&mut s, &waveform_engine::footage::Piece { file: dir.join("text.mp4"), at: 0.0 });
        pump(&mut s, |app| app.footage_saving.is_empty());
        s.settle();
        assert!(kept() == before && s.words.iter().any(|w| w.contains("no video that ffmpeg can read")), "{:?}", s.words);

        // The same while another song is being made, and this one is next: it is not made with the footage that it still has.
        let files = |s: &Screen| s.app.run.as_ref().unwrap().finished.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>();
        let info = s.app.info.clone().unwrap();
        let other = info.visuals.iter().find(|v| v.id == "emblem").unwrap().id.clone();
        s.app.redo = Redo::New; // One has a video by now
        for (title, look) in [("Two", other), ("One", "footage".into())] {
            s.app.picked = look;
            s.app.add_to_queue(&info, &[title.to_string()], false);
        }
        s.app.start_render(&info);
        pump(&mut s, |app| app.run.as_ref().is_some_and(|run| run.current.is_some()));
        choose(&mut s, &waveform_engine::footage::Piece { file: dir.join("text.mp4"), at: 0.0 });
        pump(&mut s, |app| app.footage_saving.is_empty());
        assert!(s.app.in_progress.as_ref().is_some_and(|item| item.title == "Two"), "it failed while the first one was being made");
        pump(&mut s, |app| app.run.as_ref().is_some_and(|run| run.ended));
        let run = s.app.run.as_ref().unwrap();
        assert!(run.rendered == 1 && run.error.as_ref().is_some_and(|why| why.contains("\"One\" was not started")), "{:?}", run.error);
        assert!(files(&s).len() == 1 && files(&s)[0].contains("Two") && s.app.queue[0].title == "One" && kept() == before);
        // Render makes it with the footage it has.
        s.settle();
        s.click("Render the queue");
        pump(&mut s, |app| app.run.as_ref().is_some_and(|run| run.ended));
        let run = s.app.run.as_ref().unwrap();
        assert_eq!((run.rendered, &run.error, s.app.queue.len()), (1, &None, 0));
        let video = std::path::PathBuf::from(&files(&s)[0]);
        let note: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(video.with_extension("look.json")).unwrap()).unwrap();
        assert!(note["footage"][0]["file"].as_str().unwrap().ends_with("new.mp4"), "{note}");
        blue(&video);
        s.app.engine.take().unwrap().shut_down();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where the next file begins is where one is missing in a video of the quality chosen, once the engine has said so. Till then
    /// none can be chosen, for it would begin with the song. One that takes another one's place says that it does.
    #[test]
    fn the_next_footage_begins_where_some_is_missing() {
        let mut s = footage_screen();
        assert!(s.find("Reading…").is_some() && s.find("Choose…").is_none() && !s.says("0:00.0"));
        let tell = |s: &mut Screen, files: &[(&str, f64)], missing: &[(f64, f64)]| answer(s, "A Song", || footage_of(files, missing));
        tell(&mut s, &[], &[(42.5, 61.0)]);
        assert!(s.find("Choose…").is_some() && s.says("0:42.5"));
        tell(&mut s, &[("a.mp4", 42.5)], &[(51.5, 61.0)]);
        assert!(s.find("Choose…").is_some() && s.says("0:51.5"));
        // Another number of frames a second is another question. The same one is not.
        let turn = s.app.footage.turn();
        for (quality, more) in [("4k", 0), ("draft", 1), ("standard", 2)] {
            s.app.settings = json!({"video": {"quality": quality}});
            s.settle();
            assert_eq!(s.app.footage.turn(), turn + more, "{quality}");
            assert_eq!(s.find("Choose…").is_some(), more == 0, "{quality}");
        }
        assert!(s.words.iter().any(|w| w.starts_with("a.mp4")), "what was told stays in sight");
        // Nothing is missing: a file would take the place of the first one, not begin with the song.
        tell(&mut s, &[("a.mp4", 42.5), ("b.mp4", 51.5)], &[]);
        assert!(s.find("Replace…").is_some() && s.find("Choose…").is_none() && s.says("0:42.5") && !s.says("0:00.0"));
    }

    #[test]
    fn a_story_is_changed_part_by_part_and_kept() {
        use sets::Part;
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            for look in ["saturn", "periapsis", "orbit", "nebula", "aurora_ii", "magnetar"] {
                info.visuals.push(model::Visual {
                    id: look.into(),
                    title: look.to_uppercase(),
                    kind: "world".into(),
                    rings: vec!["none".into()],
                    ..Default::default()
                });
            }
        }
        app.mode = LookMode::Story;
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0));
        s.settle();
        assert_eq!((s.app.story.name.as_str(), s.app.casting), ("Odyssey", false), "the one ready-made story this version has the looks of");
        assert!(s.find("In Bloom").is_none());
        let song = s.app.info.as_ref().unwrap().songs[0].clone();
        assert_ne!(
            s.app.set_still(&song, &sets::Set::of("orbit"), Moment::of(Part::Open)),
            s.app.still(&song, "orbit", Moment::Drop),
            "a part has a picture of its own"
        );

        s.click("Break: AURORA_II");
        s.settle();
        assert_eq!((s.app.part, s.app.casting), (Part::Break, true));
        s.click("NEBULA");
        s.settle();
        assert_eq!(s.app.story.own_look(Part::Break), Some("nebula"));
        assert!(s.find("Break: NEBULA").is_some());
        s.click("Build: NEBULA");
        s.settle();
        s.click("No change");
        s.settle();
        assert_eq!(s.app.story.own_look(Part::Build), None);
        assert!(s.find("Build: same").is_some());
        s.click("Verse: SATURN");
        s.settle();
        assert!(s.find("Same as Verse").is_none(), "the verse always has a look");
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);

        s.click("Save as\u{2026}");
        s.settle();
        assert_eq!(s.app.naming_set.as_ref().unwrap().0, "My Odyssey");
        s.click("Save");
        s.settle();
        assert_eq!((s.app.story.name.as_str(), s.app.mode, s.app.casting, s.app.sets.len()), ("My Odyssey", LookMode::Story, false, 1));
        let info = s.app.info.clone().unwrap();
        s.app.add_to_queue(&info, &["A Song".to_string()], false);
        let q = s.app.queue.last().unwrap();
        assert_eq!(q.job()["parts"], serde_json::json!({"open": "orbit", "break": "nebula", "last": "magnetar", "end": "orbit"}));
        assert_eq!((q.look.as_str(), q.drop_look.as_deref()), ("saturn", Some("periapsis")));
        assert!(q.look_words.starts_with("My Odyssey: ORBIT, SATURN, PERIAPSIS, NEBULA"), "{}", q.look_words);

        s.click("Odyssey");
        s.settle();
        assert_eq!(s.app.story.own_look(Part::Break), Some("aurora_ii"), "the ready-made one is as it was");
        s.click("My Odyssey");
        s.settle();
        s.click("Delete\u{2026}");
        s.settle();
        s.click("Delete this set");
        s.settle();
        assert_eq!((s.app.sets.len(), s.app.story.name.as_str()), (0, "Odyssey"));
        s.app.mode = LookMode::Sets;
        s.settle();
        assert!(s.find("Odyssey").is_none(), "stories are not among the sets");
    }

    /// A look picked can have another on its drops, and both are kept as a set with their rings and the song's own colors:
    /// the set then goes into the queue whole, over the colors of the song it is made with.
    #[test]
    fn a_look_for_the_drops_and_a_set_of_both() {
        let mut app = app();
        if let Some(info) = app.info.as_mut() {
            info.visuals.push(model::Visual {
                id: "voltage".into(),
                title: "Voltage".into(),
                kind: "pick".into(),
                rings: vec!["none".into()],
                ..Default::default()
            });
            info.songs[0].colors = Some(serde_json::json!({"hue": 40.0}));
            info.songs.push(model::Song { title: "Other".into(), colors: Some(serde_json::json!({"vivid": 1.5, "fit": 0.5})), ..Default::default() });
        }
        (app.mode, app.picked) = (LookMode::Pick, "ocean".into());
        app.settings["look"]["rings"] = serde_json::json!({"ocean": "bars"});
        let mut s = Screen::sized(app, Vec2::new(1280.0, 1200.0)); // both rows of sets in view
        let song = s.app.info.as_ref().unwrap().songs[0].clone();
        s.click("On drops: same look");
        s.settle();
        assert!(s.find("Same look").is_some() && s.find("Ocean").is_none(), "the look itself is \"no other one\"");
        s.click("Voltage (new)");
        s.settle();
        assert_eq!((s.app.picked.as_str(), s.app.drop_look.as_deref()), ("ocean", Some("voltage")));
        assert!(s.find("On drops: Voltage").is_some());
        let pair = s.app.pick_set();
        assert_ne!(s.app.set_still(&song, &pair, Moment::Drop), s.app.still(&song, "ocean", Moment::Drop), "its own pictures");

        s.click("Save as set\u{2026}");
        s.settle();
        s.app.naming_set.as_mut().unwrap().0 = "Lightning Sea".into();
        s.settle();
        s.click("Save");
        assert!(s.app.sets.is_empty(), "a ready-made set's name is taken");
        s.app.naming_set.as_mut().unwrap().0 = "Mine".into();
        s.settle();
        s.click("Save");
        s.settle();
        assert_eq!((s.app.mode, s.app.set.as_str()), (LookMode::Sets, "Mine"));
        assert!(s.find("Lightning Sea").is_some() && s.find("Roots to Stars").is_none(), "the ready-made ones this version has the looks of");
        let info = s.app.info.clone().unwrap();
        s.app.add_to_queue(&info, &["Other".to_string()], false);
        let q = s.app.queue.last().unwrap();
        assert_eq!((q.look.as_str(), q.drop_look.as_deref(), q.look_words.as_str()), ("ocean", Some("voltage"), "Mine: Ocean, bars ring, Voltage on drops"));
        assert_eq!(q.colors, Some(serde_json::json!({"hue": 40.0, "fit": 0.5})), "the set's colors, the rest the song's own");
        assert_eq!(q.settings.pointer("/look/rings/ocean"), Some(&serde_json::json!("bars")));

        // A ready-made one asks for no colors, so the song keeps its own as they are when it is made.
        s.click("Lightning Sea");
        s.settle();
        assert!(s.find("Delete\u{2026}").is_none(), "only one's own sets can be deleted");
        s.app.add_to_queue(&info, &["Other".to_string()], false);
        assert_eq!(s.app.queue.last().unwrap().colors, None);
        s.click("Mine");
        s.settle();
        s.click("Delete\u{2026}");
        s.settle();
        s.click("Delete this set");
        s.settle();
        assert!(s.app.sets.is_empty() && s.app.set_shown(&info).unwrap().0.name == "Lightning Sea");
        assert!(s.clashes.is_empty(), "{:?}", s.clashes);
    }
}
