//! Lyrics: one song's words in its video, on every look. They come from the song file's own tags or are
//! given here (pasted, or an LRC file with times), and WaveForm times them to the singing by listening: a speech
//! model, downloaded once. Every change goes to the engine at once (`stviz.api lyrics`).

use eframe::egui::{self, Color32, Rect, RichText, Stroke, Vec2};
use serde_json::{Value, json};

use crate::App;
use crate::model::Lyrics;
use crate::theme::{self, CAUTION, ERROR, HAIRLINE, TEXT};
use crate::views;

#[derive(Default)]
pub struct Sheet {
    pub open: bool,
    pub song: Option<String>,
    pub state: Option<Lyrics>,
    /// An answer is awaited for the song shown.
    pub loading: bool,
    pub error: Option<String>,
    /// A song being timed by listening, and how far (one at a time).
    pub timing: Option<(String, f64)>,
    /// The text box, while lyrics are pasted or edited.
    pub editing: Option<String>,
    /// Timing by hand (lyric_timing.rs): shown in the sheet's place while open.
    pub editor: super::lyric_timing::Editor,
    /// "Forget my timing…" was clicked once: the second click forgets.
    forget_asked: bool,
    /// "Forget them…" (the lyrics given here) was clicked once.
    forget_text_asked: bool,
    /// A development aid (WAVEFORM_SHEET=timing): the editor opens once the lyrics are read.
    pub editor_on_start: bool,
}

/// A model that is downloaded on request: the speech model, which times lyrics (Settings and the Lyrics sheet both show it), and
/// the one that tells drums from other sounds (Settings).
#[derive(Default)]
pub struct Speech {
    /// None until the engine has said.
    pub ready: Option<bool>,
    pub to_fetch: f64,
    /// Downloading: bytes done and in all.
    pub fetching: Option<(f64, f64)>,
    pub error: Option<String>,
    /// What an older WaveForm's speech files take, in bytes: nothing uses them now.
    pub old: u64,
    /// "Delete them…" was clicked once: the second click deletes.
    delete_asked: bool,
    asked: bool,
}

impl Speech {
    /// What the engine says of it. Whether that was the end of a download.
    fn arrived(&mut self, result: Result<Value, String>) -> bool {
        match result {
            Ok(v) => {
                self.ready = v.get("ready").and_then(Value::as_bool);
                self.to_fetch = v.get("to_fetch").and_then(Value::as_f64).unwrap_or(0.0);
            }
            Err(message) => self.error = Some(message),
        }
        self.fetching.take().is_some()
    }

    pub fn progress(&mut self, done: f64, total: f64) {
        if self.fetching.is_some() {
            self.fetching = Some((done, total));
        }
    }

    /// Its state in one line: how far the download is, or the way to start one. Whether that was clicked.
    fn row(&self, ui: &mut egui::Ui, name: &str, about: &str, why: &str) -> bool {
        if let Some((done, total)) = self.fetching {
            ui.vertical(|ui| {
                views::quiet(ui, format!("Downloading the {name}: {} of {}", gb(done), gb(total.max(done))));
                ui.allocate_ui(Vec2::new(ui.available_width().min(260.0), 10.0), |ui| views::progress_bar(ui, (done / total.max(1.0)) as f32));
            });
            return false;
        }
        let mut clicked = false;
        match self.ready {
            Some(true) => {
                ui.label(RichText::new("Downloaded").color(TEXT)).on_hover_text(about);
            }
            Some(false) => clicked = views::accent_button(ui, &format!("Download ({})", gb(self.to_fetch)), true).on_hover_text(why).clicked(),
            None => {
                views::quiet(ui, "Looking…");
            }
        }
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).font(theme::small()).color(ERROR));
        }
        clicked
    }
}

fn style_name(style: &str) -> &'static str {
    match style {
        "highlight" => "Highlight",
        "rise" => "Rise",
        "cinema" => "Cinema",
        _ => "Karaoke",
    }
}

/// A text file from another program: UTF-8 (with or without its mark), UTF-16 with its mark (Notepad's "Unicode"),
/// else Windows' own code page for Western languages ("ANSI"), so that an é stays an é.
pub fn any_text(bytes: &[u8]) -> String {
    let utf16 = |b: &[u8], le: bool| {
        let units: Vec<u16> = b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    // Windows-1252: Latin-1 but for 0x80 to 0x9F.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™',
        'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }).collect()
}

/// The same lyrics, whatever the line ends and the space round them.
fn same_words(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace("\r\n", "\n").lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string();
    norm(a) == norm(b)
}

fn gb(bytes: f64) -> String {
    if bytes >= 1e9 { format!("{:.1} GB", bytes / 1e9) } else { format!("{:.0} MB", (bytes / 1e6).max(1.0)) }
}

impl App {
    pub fn open_lyrics(&mut self) {
        let was_open = self.lyrics.open;
        self.settings_open = false;
        self.close_drops();
        self.close_colors();
        self.lyrics.open = true;
        let song = self.picture_song().map(|s| s.title.clone()).or_else(|| self.info.as_ref().and_then(|i| i.songs.first()).map(|s| s.title.clone()));
        if let Some(song) = song {
            if !was_open && self.lyrics.song.as_deref() == Some(song.as_str()) && !self.lyrics.loading {
                // The song held from before is read again (a render may have timed it since); what was read shows
                // meanwhile.
                self.change_lyrics(json!({}));
            } else {
                self.load_lyrics(&song);
            }
        }
        self.ask_speech();
    }

    /// The song list was read again: the song the sheet shows is read again too when its lyrics changed (a render
    /// timed it, an LRC was changed outside the app).
    pub fn lyrics_follow_list(&mut self, old_stamp: Option<f64>) {
        let Some(song) = self.lyrics.song.clone().filter(|_| self.lyrics.open && !self.lyrics.loading) else { return };
        let stamp = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == song)).map(|s| s.lyrics_stamp);
        if old_stamp.is_some() && stamp.is_some() && old_stamp != stamp && self.lyrics.editing.is_none() {
            self.change_lyrics(json!({}));
        }
    }

    pub fn close_lyrics(&mut self) {
        if self.lyrics.editor.open {
            self.leave_lyric_editor();
        }
        self.save_lyric_timing_now();
        self.stop_lyric_playing();
        self.drop_lyric_sound();
        self.lyrics.open = false;
        self.lyrics.editing = None;
    }

    pub fn load_lyrics(&mut self, song: &str) {
        if self.lyrics.song.as_deref() == Some(song) && (self.lyrics.state.is_some() || self.lyrics.loading) {
            return;
        }
        self.save_lyric_timing_now();
        self.stop_lyric_playing();
        self.lyrics.editor.put_aside(); // the next song's lines come with its answer; unsaved ones are kept
        self.lyrics.song = Some(song.to_string());
        (self.lyrics.state, self.lyrics.error, self.lyrics.editing) = (None, None, None);
        (self.lyrics.forget_asked, self.lyrics.forget_text_asked) = (false, false);
        self.change_lyrics(json!({}));
    }

    /// Sends a change for the song shown (`{}`: none, only asks how it stands).
    fn change_lyrics(&mut self, change: Value) {
        if let (Some(engine), Some(song)) = (&self.engine, &self.lyrics.song) {
            if change.get("time").is_some() {
                self.lyrics.timing = Some((song.clone(), 0.0));
                engine.time_lyrics(song); // its own job, for Stop
            } else {
                self.lyrics.loading = true;
                engine.lyrics(song, change);
            }
        }
    }

    /// The engine was replaced (Try again on the problems screen): what the old one was doing never answers. A
    /// listening and a read in flight are let go, the song shown is read again, a sound being cut is asked again.
    pub(crate) fn lyrics_engine_restarted(&mut self) {
        (self.lyrics.timing, self.lyrics.loading) = (None, false);
        if self.lyrics.open && self.lyrics.song.is_some() {
            self.change_lyrics(json!({}));
        }
        self.lyric_engine_restarted();
    }

    pub fn lyrics_arrived(&mut self, song: String, result: Result<Box<Lyrics>, String>) {
        if self.lyrics.timing.as_ref().is_some_and(|(s, _)| *s == song) {
            self.lyrics.timing = None;
        }
        if let Ok(state) = &result {
            // The song list and the stills follow what changed (lyrics timed, given, forgotten, switched).
            let now = if !state.lines.is_empty() {
                Some("timed")
            } else if state.written.is_some() {
                Some("written")
            } else {
                None
            };
            let row = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == song));
            if row.is_some_and(|r| {
                r.lyrics.as_deref() != now || r.lyrics_on != state.on || r.lyrics_style != state.style || (now == Some("timed") && state.heard.is_some())
            }) {
                self.refresh();
            }
            if self.speech.ready != Some(state.model) && self.speech.fetching.is_none() {
                (self.speech.ready, self.speech.to_fetch) = (Some(state.model), state.to_fetch);
            }
        }
        if self.lyrics.song.as_deref() != Some(song.as_str()) {
            return;
        }
        self.lyrics.loading = false;
        match result {
            Ok(state) => {
                (self.lyrics.state, self.lyrics.error) = (Some(*state), None);
                self.lyric_lines_arrived(&song);
                if std::mem::take(&mut self.lyrics.editor_on_start) {
                    self.lyric_editor_for_screenshot();
                }
            }
            Err(message) if message == crate::engine::STOPPED => {} // Stop: the song keeps what it had, nothing to say
            Err(message) => self.lyrics.error = Some(message),
        }
    }

    pub fn lyrics_progress(&mut self, song: String, frac: f64) {
        if let Some((s, f)) = self.lyrics.timing.as_mut()
            && *s == song
        {
            *f = frac;
        }
    }

    /// Asks once whether the speech model is here.
    pub fn ask_speech(&mut self) {
        if self.speech.ready.is_none()
            && !self.speech.asked
            && let Some(engine) = &self.engine
        {
            self.speech.asked = true;
            engine.speech(false);
            engine.old_speech(false);
        }
    }

    pub fn fetch_speech(&mut self) {
        if let Some(engine) = &self.engine {
            (self.speech.fetching, self.speech.error) = (Some((0.0, self.speech.to_fetch)), None);
            engine.speech(true);
        }
    }

    pub fn speech_arrived(&mut self, result: Result<Value, String>) {
        if self.speech.arrived(result) && self.lyrics.open {
            self.lyrics.state = None;
            self.change_lyrics(json!({}));
        }
    }

    /// The speech model's state and the way to get it: one line, for Settings and the sheet.
    pub fn speech_row(&mut self, ui: &mut egui::Ui) {
        self.ask_speech();
        let why = "Once. It listens to a song to time its lyrics, on this PC; nothing is sent anywhere.";
        if self.speech.row(ui, "speech model", "Whisper large-v3 turbo, run on this PC", why) {
            self.fetch_speech();
        }
    }

    /// Whether what moves on the drums answers real drums only: the switch, or before it the way to get the model for it.
    pub fn drums_row(&mut self, ui: &mut egui::Ui) {
        if !std::mem::replace(&mut self.drums.asked, true)
            && let Some(engine) = &self.engine
        {
            engine.drums(false);
        }
        if self.drums.ready == Some(true) && self.drums.fetching.is_none() {
            let mut on = self.get_bool(&["timing", "real_drums"], false);
            if views::toggle(ui, &mut on, "Real drums").changed() {
                self.set_setting(&["timing", "real_drums"], json!(on));
            }
            ui.label(RichText::new(if on { "Kicks, snares and toms only" } else { "Every sudden sound, notes too" }).color(TEXT));
            return;
        }
        let why = "Once. It takes a song's drums out of the rest of its sound, on this PC; nothing is sent anywhere.";
        if self.drums.row(ui, "drum model", "", why)
            && let Some(engine) = &self.engine
        {
            (self.drums.fetching, self.drums.error) = (Some((0.0, self.drums.to_fetch)), None);
            engine.drums(true);
        }
    }

    /// Who downloads the drum model wants real drums: they are on from then.
    pub fn drums_arrived(&mut self, result: Result<Value, String>) {
        if self.drums.arrived(result) && self.drums.ready == Some(true) {
            self.set_setting(&["timing", "real_drums"], json!(true));
        }
    }

    /// The files an older WaveForm timed lyrics with, and a way to be rid of them (Settings, only where there are any).
    pub fn old_speech_row(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(gb(self.speech.old as f64)).color(TEXT));
        let label = if self.speech.delete_asked { "Delete them?" } else { "Delete them…" };
        let hover = "Frees the space. The speech model WaveForm uses now, and your lyrics and their times, stay.";
        if views::button(ui, label).on_hover_text(hover).clicked()
            && std::mem::replace(&mut self.speech.delete_asked, true)
            && let Some(engine) = &self.engine
        {
            self.speech.delete_asked = false;
            engine.old_speech(true);
        }
    }

    pub fn lyrics_sheet(&mut self, ui: &mut egui::Ui, area: Rect, window: Option<&eframe::Frame>) {
        let t = ui.ctx().animate_bool_with_time(egui::Id::unique("lyrics-sheet"), self.lyrics.open, 0.18);
        if t <= 0.0 {
            return;
        }
        let rect = Rect::from_min_max(egui::pos2(area.left() + area.width() * (1.0 - t), area.top()), area.max);
        egui::Area::new(egui::Id::unique("lyrics-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
            let frame = egui::Frame::new()
                .fill(theme::PANEL)
                .stroke(Stroke::new(1.0, HAIRLINE))
                .corner_radius(theme::R_PANEL)
                .inner_margin(egui::Margin::same(20))
                .outer_margin(egui::Margin { left: 8, right: 16, top: 8, bottom: 16 })
                .shadow(egui::Shadow { offset: [-6, 0], blur: 24, spread: 0, color: Color32::from_black_alpha(140) });
            frame.show(ui, |ui| {
                let size = rect.size() - Vec2::new(64.0, 64.0);
                ui.set_min_size(size);
                ui.set_max_size(size);
                self.lyrics_body(ui, window);
            });
        });
    }

    /// ‹ the song › : returns a song chosen.
    pub fn lyrics_song_picker(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let titles: Vec<String> = self.info.as_ref().map_or(Vec::new(), |i| i.songs.iter().map(|s| s.title.clone()).collect());
        let current = self.lyrics.song.clone().unwrap_or_default();
        let index = titles.iter().position(|t| *t == current);
        let mut chosen = None;
        if ui.add_enabled(index.is_some_and(|i| i > 0), egui::Button::new("‹")).on_hover_text("The song before").clicked()
            && let Some(i) = index
        {
            chosen = Some(titles[i - 1].clone());
        }
        let mut pick = current.clone();
        egui::ComboBox::from_id_salt("lyrics-song").selected_text(&current).width(260.0).height(420.0).truncate().show_ui(ui, |ui| {
            for title in &titles {
                ui.selectable_value(&mut pick, title.clone(), title);
            }
        });
        if pick != current {
            chosen = Some(pick);
        }
        if ui.add_enabled(index.is_some_and(|i| i + 1 < titles.len()), egui::Button::new("›")).on_hover_text("The song after").clicked()
            && let Some(i) = index
        {
            chosen = Some(titles[i + 1].clone());
        }
        chosen
    }

    fn lyrics_body(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        if self.lyrics.editor.open {
            self.lyric_editor(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Lyrics").font(theme::semibold(theme::HEADING)).color(TEXT));
            ui.add_space(12.0);
            if let Some(song) = self.lyrics_song_picker(ui) {
                self.load_lyrics(&song);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if views::button(ui, "Close").on_hover_text("Esc").clicked() {
                    self.close_lyrics();
                }
            });
        });
        ui.add_space(2.0);
        if let Some(error) = &self.lyrics.error {
            ui.label(RichText::new(error).font(theme::small()).color(ERROR));
        }
        // A timing by hand that could not be saved: said for as long as it lasts. It is kept, and tried again.
        for (song, why) in self.lyrics.editor.not_saved() {
            let words = format!("Your timing of {song} is not saved: {why}. It is kept: open it in Timing to try again.");
            ui.label(RichText::new(words).font(theme::small()).color(ERROR));
        }
        let Some(state) = self.lyrics.state.clone() else {
            views::quiet(ui, if self.lyrics.loading { "Reading the song's lyrics…" } else { "" });
            return;
        };
        let song = self.lyrics.song.clone().unwrap_or_default();
        let timing_here = self.lyrics.timing.as_ref().filter(|(s, _)| *s == song).map(|(_, f)| *f);
        let timing_other = self.lyrics.timing.as_ref().is_some_and(|(s, _)| *s != song);
        let from = match state.from.as_deref() {
            Some("app") => "Given here",
            Some("song") => "From the song file",
            _ => "",
        };
        let status = match (state.timed.as_deref(), state.written.is_some()) {
            (Some("own"), _) => "Your timed lyrics (an LRC file).".to_string(),
            (Some("hand"), _) => "Your timing.".to_string(),
            (Some(_), _) => {
                // "From the song file, timed by listening", or "Timed by listening" when the words are not here.
                let timed = if from.is_empty() { "Timed by listening".to_string() } else { format!("{from}, timed by listening") };
                match state.heard {
                    Some(h) => format!("{timed}: it heard {:.0} % of the words.", h * 100.0),
                    None => format!("{timed}."),
                }
            }
            (None, true) => format!("{from}. Not timed yet: they are timed when the video is made, or now."),
            (None, false) => "None. Paste them here, use an LRC file, or put them in the song file's lyrics tag.".to_string(),
        };
        views::quiet(ui, status);
        if self.settings.pointer("/look/lyrics") == Some(&Value::Bool(false)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Lyrics are off for every song.").font(theme::small()).color(CAUTION));
                if views::button(ui, "Turn them on").on_hover_text("Settings, Lyrics").clicked() {
                    self.set_setting(&["look", "lyrics"], json!(true));
                }
            });
        }
        ui.add_space(8.0);
        let has_any = state.written.is_some() || state.timed.is_some();
        let mut on = state.on;
        ui.add_enabled_ui(has_any, |ui| {
            ui.horizontal(|ui| {
                if views::toggle(ui, &mut on, "In this song's video").on_hover_text("Shown at the bottom, whatever the look").changed() {
                    self.change_lyrics(json!({"on": on}));
                }
                ui.label(RichText::new(if on { "In this song's video" } else { "Not in this song's video" }).color(TEXT));
            });
        });
        // Words in ( ): backing vocals and echoes. Left out only when asked: they are timed again then.
        // A timing by hand or an LRC given keeps its words as they are: the choice would change nothing there.
        let mut skip = state.skip_parens;
        let kept = match state.timed.as_deref() {
            Some("hand") => Some("Your timing keeps the words as you timed them. Forget your timing first to change this."),
            Some("own") => Some("Lyrics given with their times (an LRC) keep their words as they are."),
            _ => None,
        };
        if ui
            .add_enabled(kept.is_none(), egui::Checkbox::new(&mut skip, "Leave out words in ( )"))
            .on_hover_text("Backing vocals and echoes in ( ) are not shown and not timed. The lyrics are timed again.")
            .on_disabled_hover_text(kept.unwrap_or_default())
            .changed()
        {
            self.change_lyrics(json!({"skip_parens": skip}));
        }
        // This song's own style, or Settings' for every song.
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Style").color(TEXT));
            ui.add_space(8.0);
            let mut style = state.style.clone();
            let default = format!("As in Settings ({})", style_name(&state.default_style));
            let mut changed = ui.radio_value(&mut style, None, default).on_hover_text("Settings, Lyrics, Style: the same for every song").changed();
            for (value, help) in [
                ("karaoke", "The line fills with color as it is sung; the next one waits under it"),
                ("highlight", "The line lights up whole when its turn comes; the next one waits under it"),
                ("rise", "Each word rises into place as it is sung"),
                ("cinema", "Quiet, with a hairline drawn under the line as it is sung"),
            ] {
                changed |= ui.radio_value(&mut style, Some(value.to_string()), style_name(value)).on_hover_text(help).changed();
            }
            if changed {
                self.change_lyrics(json!({"style": style}));
            }
        });
        ui.add_space(8.0);
        // Also during a render, so the songs after it can be got ready: the engine never writes a timing over one that
        // changed while it listened (timing.write_if_unchanged, the render's own timing too).
        ui.horizontal_wrapped(|ui| {
            let hand = state.timed.as_deref() == Some("hand");
            let can_time = state.written.is_some() && !matches!(state.timed.as_deref(), Some("own" | "hand"));
            if hand {
                // Two steps: the timing set by hand goes, and the one before it comes back.
                let label = if self.lyrics.forget_asked { "Forget it?" } else { "Forget my timing…" };
                let free = timing_here.is_none();
                let response = ui.add_enabled_ui(free, |ui| views::button(ui, label)).inner.on_hover_text(if state.before {
                    "Back to the timing before yours"
                } else {
                    "Your timing goes: they are timed again when the video is made, or now"
                });
                if response.clicked() {
                    if self.lyrics.forget_asked {
                        self.lyrics.forget_asked = false;
                        self.lyrics.editor.forget(&song);
                        self.change_lyrics(json!({"forget_timing": true}));
                    } else {
                        self.lyrics.forget_asked = true;
                    }
                }
            }
            if can_time {
                if self.speech.ready == Some(false) || !state.model {
                    if self.speech.fetching.is_none() {
                        let label = format!("Get the speech model ({})", gb(self.speech.to_fetch.max(state.to_fetch)));
                        if views::accent_button(ui, &label, true)
                            .on_hover_text("Downloaded once. It listens to a song to time its lyrics, on this PC.")
                            .clicked()
                        {
                            self.fetch_speech();
                        }
                    }
                } else {
                    let label = if state.timed.is_some() { "Time them again" } else { "Time them now" };
                    let free = timing_here.is_none() && !timing_other;
                    let response = if state.timed.is_some() {
                        ui.add_enabled_ui(free, |ui| views::button(ui, label)).inner
                    } else {
                        views::accent_button(ui, label, free)
                    };
                    let response = response.on_hover_text("Listens to the song, a minute or two").on_disabled_hover_text("One song at a time");
                    if response.clicked() {
                        self.change_lyrics(json!({"time": true}));
                    }
                }
            }
            if views::button(ui, if state.from.as_deref() == Some("app") { "Edit…" } else { "Paste lyrics…" })
                .on_hover_text("One sung line a line. Lines like [Chorus] are left out.")
                .clicked()
            {
                self.lyrics.editing = Some(state.written.clone().unwrap_or_default());
            }
            if views::button(ui, "Use an LRC file…").on_hover_text("Lyrics with their times, from a lyrics editor").clicked()
                && let Some(file) = views::dialog(window).set_title("Timed lyrics").add_filter("LRC", &["lrc", "txt"]).pick_file()
            {
                match std::fs::read(&file) {
                    Ok(bytes) => {
                        let text = any_text(&bytes);
                        self.lyrics.editor.forget(&song);
                        self.change_lyrics(json!({"text": text}));
                    }
                    Err(e) => self.lyrics.error = Some(format!("{}: {e}", file.display())),
                }
            }
            if state.from.as_deref() == Some("app") {
                // Two steps, as Forget my timing: the lyrics and their timing go together.
                let label = if self.lyrics.forget_text_asked { "Forget them?" } else { "Forget them…" };
                let hover = if state.timed.as_deref() == Some("hand") {
                    "The lyrics given here go, and your timing of them; the song file's own, if any, are used"
                } else {
                    "The lyrics given here go; the song file's own, if any, are used"
                };
                if views::button(ui, label).on_hover_text(hover).clicked() {
                    if std::mem::take(&mut self.lyrics.forget_text_asked) {
                        self.lyrics.editor.forget(&song);
                        self.change_lyrics(json!({"text": ""}));
                    } else {
                        self.lyrics.forget_text_asked = true;
                    }
                }
            }
        });
        if let Some(frac) = timing_here {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                views::quiet(ui, format!("Listening to the song… {:.0} %", frac * 100.0));
                if views::button(ui, "Stop").on_hover_text("Stops listening. The song keeps the lyrics it had").clicked()
                    && let Some(engine) = &self.engine
                {
                    engine.stop_listening();
                }
            });
            ui.allocate_ui(Vec2::new(ui.available_width().min(360.0), 10.0), |ui| views::progress_bar(ui, frac as f32));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        if let Some((done, total)) = self.speech.fetching {
            ui.add_space(6.0);
            views::quiet(ui, format!("Downloading the speech model: {} of {}", gb(done), gb(total.max(done))));
            ui.allocate_ui(Vec2::new(ui.available_width().min(360.0), 10.0), |ui| views::progress_bar(ui, (done / total.max(1.0)) as f32));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        if let Some(error) = &self.speech.error {
            ui.label(RichText::new(error).font(theme::small()).color(ERROR));
        }
        ui.add_space(10.0);
        if let Some(mut text) = self.lyrics.editing.take() {
            let mut keep = true;
            // The box fills the sheet down to Save and Cancel at any window size, and scrolls inside: long lyrics no
            // longer push them out of the sheet (the owner: the box "is not layout responsive").
            let hand = state.timed.as_deref() == Some("hand");
            let h = (ui.available_height() - if hand { 78.0 } else { 46.0 }).max(80.0);
            egui::ScrollArea::vertical().id_salt(("lyrics-paste", song.as_str())).max_height(h).auto_shrink([false, true]).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, h))
                        .hint_text("The lyrics, one sung line a line"),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                // Nothing changed: nothing to save (Save on the way out took the timing with it).
                let unchanged = same_words(&text, state.written.as_deref().unwrap_or(""));
                if views::accent_button(ui, "Save", !unchanged).on_disabled_hover_text("Nothing changed").clicked() {
                    self.lyrics.editor.forget(&song); // new words: a timing of the old ones is no more
                    self.change_lyrics(json!({"text": text}));
                    keep = false;
                }
                if views::button(ui, "Cancel").clicked() {
                    keep = false;
                }
                if !hand {
                    views::quiet(ui, "Saved lyrics are timed again.");
                }
            });
            if hand {
                // Under the buttons, where it can wrap in a narrow window.
                ui.label(
                    RichText::new("Your timing stays for the lines you keep or correct. A new or rewritten line needs its time set again.")
                        .font(theme::small())
                        .color(CAUTION),
                );
            }
            if keep {
                self.lyrics.editing = Some(text);
            }
            return;
        }
        // The way into the timing editor, and the lines (read here; a click opens the editor on that line).
        let rows: Vec<(Option<f64>, String, bool)> = if !state.timed_lines.is_empty() {
            state.timed_lines.iter().map(|l| (l.t0, l.text.clone(), l.check.is_some())).collect()
        } else {
            state.written_lines.iter().map(|t| (None, t.clone(), false)).collect()
        };
        if rows.is_empty() {
            if let Some(text) = &state.written {
                egui::ScrollArea::vertical().id_salt(("lyrics-lines", song.as_str())).auto_shrink([false, false]).show(ui, |ui| {
                    ui.label(RichText::new(text).color(TEXT.gamma_multiply(0.75)));
                });
            }
            return;
        }
        let any_time = rows.iter().any(|r| r.0.is_some());
        let to_check = rows.iter().filter(|r| r.2).count();
        let mut open_at: Option<Option<usize>> = None;
        ui.horizontal(|ui| {
            let label = if any_time { "Check the timing…" } else { "Time them by hand…" };
            let free = timing_here.is_none();
            let response = ui.add_enabled_ui(free, |ui| views::bright_button(ui, label)).inner;
            let response = response
                .on_hover_text("Listen to the lines as they are sung, and set the ones that are off")
                .on_disabled_hover_text("While the song is being timed by listening");
            if response.clicked() {
                open_at = Some(None);
            }
            ui.add_space(6.0);
            views::quiet(ui, format!("{} lines", rows.len()));
            if to_check > 0 {
                ui.add_space(4.0);
                let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, CAUTION);
                ui.label(RichText::new(format!("{to_check} to check")).font(theme::semibold(12.0)).color(CAUTION));
            }
        });
        ui.add_space(6.0);
        let can_open = timing_here.is_none();
        egui::ScrollArea::vertical().id_salt(("lyrics-lines", song.as_str())).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width() - 12.0;
            for (i, (t0, text, check)) in rows.iter().enumerate() {
                let sense = if can_open { egui::Sense::click() } else { egui::Sense::hover() };
                let (row, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), sense);
                let painter = ui.painter();
                if can_open && response.is_pointer_button_down_on() {
                    painter.rect_filled(row, theme::R_CONTROL, theme::PRESSED);
                } else if can_open && response.hovered() {
                    painter.rect_filled(row, theme::R_CONTROL, theme::HOVER);
                }
                let y = row.center().y;
                if *check {
                    painter.circle_filled(egui::pos2(row.left() + 10.0, y), 4.0, CAUTION);
                }
                let time = t0.map_or("–".to_string(), super::drops::player_clock);
                painter.text(egui::pos2(row.left() + 68.0, y), egui::Align2::RIGHT_CENTER, time, theme::small(), theme::QUIET);
                let color = if response.hovered() { TEXT } else { TEXT.gamma_multiply(0.85) };
                painter.text(egui::pos2(row.left() + 84.0, y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(theme::BODY), color);
                if can_open && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open_at = Some(Some(i));
                }
            }
        });
        if let Some(at) = open_at {
            self.open_lyric_editor(at);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_same_lyrics_whatever_the_line_ends() {
        assert!(super::same_words("Above the clouds\r\nUp here  \n", "Above the clouds\nUp here"));
        assert!(!super::same_words("Above the clouds\nUp here", "Above the clouds\nUp there"));
        assert!(super::same_words("", "  \n"), "an empty box over no words: nothing to save");
    }

    #[test]
    fn text_from_another_program_keeps_its_letters() {
        assert_eq!(super::any_text(b"Caf\xe9 \x93line\x94"), "Café “line”", "Windows' ANSI");
        assert_eq!(super::any_text(&[0xEF, 0xBB, 0xBF, b'a']), "a", "UTF-8 with its mark");
        assert_eq!(super::any_text(&[0xFF, 0xFE, b'h', 0, 0xE9, 0]), "hé", "UTF-16 with its mark");
    }
}
