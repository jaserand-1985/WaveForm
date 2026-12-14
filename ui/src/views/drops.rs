//! Drops: one song on a timeline, its main drops (the ring and the flash) and soft drops (the flash
//! only) placed by hand. The list is saved at once through the engine (`stviz.api drops`, user.json),
//! and wins over config.toml's list and the drop finder for that song. Listen round a drop to place
//! it by ear.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2};
use serde_json::{Value, json};

use crate::model::Timeline;
use crate::theme::{self, CYAN, HAIRLINE, QUIET, TEXT, VIOLET};
use crate::views;
use crate::{App, win};

/// How close to a hard hit a drop snaps while placed or dragged (Alt: no snapping).
const SNAP_S: f64 = 0.12;
/// What Play plays: from this long before the drop, for this long.
const LEAD_S: f64 = 3.0;
const PLAY_S: f64 = 8.0;
/// What an amber mark means, on hover.
const DOUBT_TIP: &str = "The finder is not sure of this drop: listen to it before you keep it. Change it, or press They're right, and the mark goes.";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub t: f64,
    pub main: bool,
}

impl Mark {
    /// As the settings write it: `64.05` (main), `"113.00 soft"`; to the millisecond, as placed or typed
    /// (`64.123`, `"61.735 soft"`). The engine uses a saved time as it is.
    fn entry(self) -> Value {
        let t = (self.t * 1000.0).round() / 1000.0;
        if self.main {
            json!(t)
        } else {
            let s = format!("{t:.3}");
            json!(format!("{} soft", s.strip_suffix('0').unwrap_or(&s)))
        }
    }
}

/// The list in the settings' form (`73.4`, `"113.0 soft"`) as marks.
pub fn parse(list: &[Value]) -> Vec<Mark> {
    let mut marks: Vec<Mark> = list
        .iter()
        .filter_map(|v| match v {
            Value::Number(n) => n.as_f64().map(|t| Mark { t, main: true }),
            Value::String(s) => s.to_lowercase().replace("soft", "").trim().parse::<f64>().ok().map(|t| Mark { t, main: !s.to_lowercase().contains("soft") }),
            _ => None,
        })
        .collect();
    marks.sort_by(|a, b| a.t.total_cmp(&b.t));
    marks
}

/// The latest moment a drop can start on this song (the engine's `last`; else the end), at least 0.05 s.
fn latest(tl: &Timeline) -> f64 {
    tl.last.unwrap_or(tl.seconds).min(tl.seconds - 0.05).max(0.05)
}

/// "1:05.9": minutes, seconds and tenths, cut like a player's clock (1:05.9 is 65.90 to 66.00).
pub fn player_clock(t: f64) -> String {
    let tenths = (t.max(0.0) * 10.0 + 1e-6).floor() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub song: Option<String>,
    pub timeline: Option<Timeline>,
    pub loading: bool,
    pub error: Option<String>,
    pub marks: Vec<Mark>,
    /// The marks are the finder's, not saved by anyone.
    pub unsaved_found: bool,
    /// The marks came from the finder (shown as found, or put back by Use what the finder found) and nobody has said
    /// they are right: one of them still at a time and kind the finder had shows the finder's doubt about it. A mark
    /// placed, moved or changed by hand, or a list saved before and opened again, is the owner's: never doubted.
    pub finder: bool,
    pub selected: Option<usize>,
    /// Where a click on the timeline put the listening point: Listen and Space play from here when no drop is selected,
    /// and Add drop places one here. A click only chooses where to listen; placing a drop is its own step.
    pub cursor: Option<f64>,
    pub dirty: Option<Instant>,
    view: Option<(f64, f64)>,
    dragging: Option<usize>,
    pub playing: Option<(f64, Instant)>,
    pub fetching_audio: bool,
    /// The clip Listen waits for.
    awaiting: Option<PathBuf>,
    /// The lists saved before, for Ctrl+Z; `saved` is the last one sent.
    history: Vec<Vec<Mark>>,
    saved: Vec<Mark>,
    undoing: bool,
    /// The list "Forget my list" let go, put on the history once the engine has answered.
    forgotten: Option<Vec<Mark>>,
    /// "Forget my list" was clicked once: the second click forgets.
    forget_asked: bool,
    /// Drops were switched off here while a list placed in the app was in force: switching on brings it back.
    off_restores: bool,
    /// A list was open when this frame began: the click that closes it is not a click on the timeline.
    popup_was_open: bool,
}

impl Editor {
    fn set_timeline(&mut self, timeline: Timeline) {
        // A list by ear, from here or config.toml, is used as it is; an empty one means "no drops" (the engine
        // reads it so too).
        let pinned = timeline.pinned.as_deref().map(parse);
        self.unsaved_found = pinned.is_none();
        self.finder = pinned.is_none();
        self.marks = pinned.unwrap_or_else(|| timeline.found.iter().map(|f| Mark { t: f.t, main: f.main }).collect());
        self.saved = self.marks.clone();
        self.history.clear();
        self.forget_asked = false;
        self.off_restores = false;
        self.selected = None;
        self.cursor = None;
        self.view = Some((0.0, timeline.seconds.max(1.0)));
        self.timeline = Some(timeline);
    }

    /// Where a drop placed or dragged to `t` goes: the nearest hard hit within SNAP_S, or `t` itself when `free` (Alt),
    /// never after the latest moment a drop can start. Typed times and nudges do not snap; a saved time is used as it is.
    fn snap(&self, t: f64, free: bool) -> f64 {
        let Some(tl) = &self.timeline else { return t };
        let latest = latest(tl);
        let t = t.min(latest).max(0.05);
        if free {
            return t;
        }
        tl.hits
            .iter()
            .map(|h| h[0])
            .filter(|h| (h - t).abs() <= SNAP_S && *h <= latest)
            .min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
            .unwrap_or(t)
    }

    /// Why the finder is not sure of mark `m`, when it is the finder's own (still at the time and of the kind it found).
    pub fn doubt_of(&self, m: &Mark) -> Option<String> {
        if !self.finder {
            return None;
        }
        let tl = self.timeline.as_ref()?;
        tl.found.iter().find(|f| (f.t - m.t).abs() < 5e-4 && f.main == m.main).and_then(|f| f.doubt()).map(str::to_string)
    }

    /// Selects the drop before (-1) or after (+1) the selected one (Up, Down): the first or last when none is.
    fn select_step(&mut self, by: i32) {
        let n = self.marks.len();
        if n == 0 {
            return;
        }
        self.selected = Some(match self.selected.filter(|&i| i < n) {
            Some(i) => (i as i64 + by as i64).clamp(0, n as i64 - 1) as usize,
            None if by > 0 => 0,
            None => n - 1,
        });
        self.cursor = None;
    }

    fn sort(&mut self) {
        let chosen = self.selected.map(|i| self.marks[i]);
        self.marks.sort_by(|a, b| a.t.total_cmp(&b.t));
        self.selected = chosen.and_then(|c| self.marks.iter().position(|m| *m == c));
    }

    /// A main drop at `t` (settled on the nearest hard hit unless `free`), selected.
    fn add_at(&mut self, t: f64, free: bool) {
        let t = self.snap(t, free);
        if let Some(i) = self.marks.iter().position(|m| (m.t - t).abs() < 0.05) {
            self.selected = Some(i); // one there already
            return;
        }
        self.marks.push(Mark { t, main: true });
        self.selected = Some(self.marks.len() - 1);
        self.changed();
    }

    /// Where a new drop goes: where the song is while it plays, else the listening point.
    fn add_point(&self) -> Option<f64> {
        self.playing.map(|(start, since)| start + since.elapsed().as_secs_f64().min(PLAY_S)).or(self.cursor)
    }

    fn changed(&mut self) {
        self.sort();
        self.unsaved_found = false;
        self.dirty = Some(Instant::now());
    }

    /// Ctrl+Z: back to the list saved before the last change (and saved again).
    fn undo(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.marks = previous;
            self.selected = None;
            self.undoing = true;
            self.changed();
        }
    }
}

impl App {
    /// Opens the timeline for the song shown in the Look column (or the first one).
    pub fn open_drops(&mut self) {
        self.settings_open = false;
        self.close_colors();
        self.drops.open = true;
        let song = self.picture_song().map(|s| s.title.clone()).or_else(|| self.info.as_ref().and_then(|i| i.songs.first()).map(|s| s.title.clone()));
        if let Some(song) = song {
            self.load_timeline(&song);
        }
    }

    pub fn load_timeline(&mut self, song: &str) {
        self.save_drops_now();
        self.stop_playing();
        if self.drops.song.as_deref() == Some(song) && (self.drops.timeline.is_some() || self.drops.loading) {
            return;
        }
        self.drops.song = Some(song.to_string());
        self.drops.timeline = None;
        self.drops.error = None;
        self.drops.marks.clear();
        if let Some(engine) = &self.engine {
            self.drops.loading = true;
            engine.timeline(song);
        }
    }

    pub fn timeline_arrived(&mut self, song: String, result: Result<Box<Timeline>, String>) {
        // Another song's, or a second answer for this one (asked again on the way back): editing has begun.
        if self.drops.song.as_deref() != Some(song.as_str()) || !self.drops.loading {
            return;
        }
        self.drops.loading = false;
        match result {
            Ok(timeline) => {
                self.drops.set_timeline(*timeline);
                // A development aid for screenshots: WAVEFORM_DROP=n selects the song's n-th drop (from 0).
                if let Some(i) = std::env::var("WAVEFORM_DROP").ok().and_then(|v| v.parse::<usize>().ok()) {
                    self.drops.selected = Some(i).filter(|&i| i < self.drops.marks.len());
                }
            }
            Err(message) => self.drops.error = Some(message),
        }
    }

    pub fn drops_saved(&mut self, song: String, result: Result<Value, String>) {
        if result.is_ok() {
            self.refresh(); // the song's list is part of its pictures' key: the "drop" moment follows it
        }
        if self.drops.song.as_deref() != Some(song.as_str()) {
            if let Err(message) = result {
                self.drops.error = Some(format!("{song}: not saved. {message}")); // the song just left
            }
            return;
        }
        match result {
            Ok(answer) => {
                self.drops.error = None;
                if let Some(tl) = self.drops.timeline.as_mut() {
                    tl.pinned = answer.get("pinned").and_then(Value::as_array).cloned();
                    tl.source = answer.get("source").and_then(Value::as_str).map(str::to_string);
                    // "Forget my list": show what is in force now, and keep the forgotten list one Ctrl+Z away.
                    if tl.source.as_deref() != Some("app") && self.drops.dirty.is_none() {
                        let tl = tl.clone();
                        let view = self.drops.view;
                        self.drops.set_timeline(tl);
                        self.drops.view = view;
                        if let Some(list) = self.drops.forgotten.take() {
                            self.drops.history.push(list);
                        }
                    }
                }
            }
            Err(message) => self.drops.error = Some(message),
        }
    }

    pub fn audio_arrived(&mut self, asked: PathBuf, result: Result<(PathBuf, f64), String>) {
        // Only the clip still waited for plays: not one asked for before Stop, another drop or song, or a closed sheet.
        if self.drops.awaiting.as_ref() != Some(&asked) {
            return;
        }
        self.drops.awaiting = None;
        self.drops.fetching_audio = false;
        match result {
            Ok((path, start)) if self.drops.open => {
                win::play_wav(&path);
                self.drops.playing = Some((start, Instant::now()));
            }
            Ok(_) => {}
            Err(message) => self.drops.error = Some(message),
        }
    }

    /// Sends the list now. An empty list is saved as such: this song has no drops.
    pub fn save_drops_now(&mut self) {
        if self.drops.dirty.take().is_none() {
            return;
        }
        let d = &mut self.drops;
        if !std::mem::take(&mut d.undoing) && d.saved != d.marks {
            d.history.push(std::mem::replace(&mut d.saved, d.marks.clone()));
            if d.history.len() > 30 {
                d.history.remove(0);
            }
        }
        d.saved = d.marks.clone();
        if let (Some(engine), Some(song)) = (&self.engine, &self.drops.song) {
            engine.save_drops(song, Some(self.drops.marks.iter().map(|m| m.entry()).collect()));
        }
    }

    /// Saves a moment after the last change, once nothing is being dragged.
    pub fn save_drops_when_settled(&mut self, ctx: &egui::Context) {
        let Some(since) = self.drops.dirty else { return };
        if ctx.input(|i| i.pointer.any_down()) || since.elapsed() < Duration::from_millis(300) {
            ctx.request_repaint_after(Duration::from_millis(300));
            return;
        }
        self.save_drops_now();
    }

    /// Plays round a drop: from a little before it.
    fn play_from(&mut self, t: f64) {
        self.play_clip((t - LEAD_S).max(0.0));
    }

    /// Plays from `start`, exactly (the listening point).
    fn play_clip(&mut self, start: f64) {
        let (Some(engine), Some(song)) = (&self.engine, &self.drops.song) else { return };
        win::stop_sound();
        let start = start.max(0.0);
        // The song file's age is in the name: a replaced master is not heard through an old clip.
        let age = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| &s.title == song)).map_or(0, |s| crate::cache::file_age(&s.file));
        // The title's hash too: two titles that differ only in marks ("A B", "A/B") give two names.
        let key = format!("{song}-{:08x}-{age}-{:.2}", crate::cache::fnv(song) as u32, start).replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '.', "_");
        let out = crate::cache::data_dir().join("audio").join(format!("{key}.wav"));
        if out.is_file() {
            win::play_wav(&out);
            self.drops.playing = Some((start, Instant::now()));
        } else {
            self.drops.fetching_audio = true;
            self.drops.awaiting = Some(out.clone());
            engine.audio(song, start, PLAY_S, &out);
        }
    }

    /// Listen or Space: round the selected drop, else from the listening point, else the middle of what is shown.
    fn listen(&mut self) {
        match (self.drops.selected.and_then(|i| self.drops.marks.get(i)), self.drops.cursor) {
            (Some(m), _) => self.play_from(m.t),
            (None, Some(t)) => self.play_clip(t),
            (None, None) => {
                let at = self.drops.view.map_or(0.0, |(a, b)| (a + b) / 2.0);
                self.play_from(at);
            }
        }
    }

    fn stop_playing(&mut self) {
        win::stop_sound();
        self.drops.playing = None;
        self.drops.fetching_audio = false;
        self.drops.awaiting = None;
    }

    pub fn drops_sheet(&mut self, ui: &mut egui::Ui, area: Rect) {
        let t = ui.ctx().animate_bool_with_time(egui::Id::unique("drops-sheet"), self.drops.open, 0.18);
        if t <= 0.0 {
            return;
        }
        let rect = Rect::from_min_max(egui::pos2(area.left() + area.width() * (1.0 - t), area.top()), area.max);
        egui::Area::new(egui::Id::unique("drops-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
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
                self.drops_body(ui);
            });
        });
    }

    fn drops_body(&mut self, ui: &mut egui::Ui) {
        self.drops.popup_was_open = egui::Popup::is_any_open(ui.ctx());
        let titles: Vec<String> = self.info.as_ref().map_or(Vec::new(), |i| i.songs.iter().map(|s| s.title.clone()).collect());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Drops").font(theme::semibold(theme::HEADING)).color(TEXT));
            ui.add_space(12.0);
            let current = self.drops.song.clone().unwrap_or_default();
            let index = titles.iter().position(|t| *t == current);
            if ui.add_enabled(index.is_some_and(|i| i > 0), egui::Button::new("‹")).on_hover_text("The song before").clicked()
                && let Some(i) = index
            {
                let song = titles[i - 1].clone();
                self.load_timeline(&song);
            }
            let mut pick = current.clone();
            egui::ComboBox::from_id_salt("drops-song").selected_text(&current).width(260.0).height(420.0).show_ui(ui, |ui| {
                for title in &titles {
                    ui.selectable_value(&mut pick, title.clone(), title);
                }
            });
            if pick != current {
                self.load_timeline(&pick);
            }
            if ui.add_enabled(index.is_some_and(|i| i + 1 < titles.len()), egui::Button::new("›")).on_hover_text("The song after").clicked()
                && let Some(i) = index
            {
                let song = titles[i + 1].clone();
                self.load_timeline(&song);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if views::button(ui, "Close").on_hover_text("Esc").clicked() {
                    self.close_drops();
                }
            });
        });
        ui.add_space(2.0);
        let source = match (&self.drops.timeline, self.drops.unsaved_found) {
            (None, _) => String::new(),
            (Some(_), true) => "What the drop finder found, not checked by ear. Listen; change anything, or press They're right: it is saved as yours.".into(),
            (Some(tl), false) => match tl.source.as_deref() {
                Some("app") => "Your list, placed here. Saved as you change it; it wins over config.toml and the finder.".into(),
                Some("config") => "Your list from config.toml. Change anything and it is saved here instead.".into(),
                _ => "Saved as you change it.".into(),
            },
        };
        ui.horizontal_wrapped(|ui| {
            views::quiet(ui, source);
            if self.drops.timeline.is_some()
                && self.drops.unsaved_found
                && views::bright_button(ui, "They're right").on_hover_text("Keep the finder's drops as they are, as checked by ear").clicked()
            {
                self.drops.finder = false; // checked by ear: no doubt is shown on them any more
                self.drops.changed(); // as if placed here: saved as this song's list
                self.save_drops_now();
            }
        });
        // The switch for every song that Settings had: drops are set per song here now, so it is only shown when an
        // older copy left it off.
        if self.settings.pointer("/timing/drops") == Some(&Value::Bool(false)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Drops are off for every song (a setting of an earlier WaveForm).").font(theme::small()).color(theme::CAUTION));
                if views::button(ui, "Turn them on").on_hover_text("Each song then has the drops shown here").clicked() {
                    self.set_setting(&["timing", "drops"], json!(true));
                }
            });
        }
        if self.drops.timeline.is_some() {
            ui.add_space(6.0);
            self.song_drops_switch(ui);
        }
        if let Some(error) = &self.drops.error {
            ui.label(RichText::new(error).font(theme::small()).color(theme::ERROR));
        }
        ui.add_space(6.0);

        if self.drops.timeline.is_none() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 220.0), Sense::hover());
            let text = if self.drops.loading { "Listening to the song" } else { "Could not read the song" };
            // Only shimmer while an answer is coming.
            views::picture(ui, rect, None, text, theme::R_PANEL, 0.0, self.drops.loading);
            if !self.drops.loading
                && let Some(song) = self.drops.song.clone()
                && views::button(ui, "Try again").clicked()
            {
                self.drops.song = None;
                self.load_timeline(&song);
            }
            return;
        }
        self.timeline_canvas(ui);
        ui.add_space(8.0);
        // Below the timeline it scrolls: on a short window (or at 125 % and up) nothing runs off the sheet.
        egui::ScrollArea::vertical().id_salt("drops-below").auto_shrink([false, true]).show(ui, |ui| {
            self.drop_controls(ui);
            ui.add_space(10.0);
            views::quiet(
                ui,
                "Click the timeline to choose where to listen from; Space or Listen plays from there. Double-click, D or Add drop places a main drop there; while the song plays, D places it where the song is. Drag a drop to move it (it settles on the nearest hard hit; hold Alt to place it freely). Right-click a drop to make it main or soft. Wheel: zoom. Shift+wheel or drag the strip below: move. Up and Down: the drop before or after. Space with a drop selected: listen round it. Delete: remove it. Ctrl+Z: undo. An amber mark: the finder is not sure of that drop.",
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                legend(ui, VIOLET, "Main drop: the ring and the flash");
                ui.add_space(16.0);
                legend(ui, CYAN, "Soft drop: the flash only");
                ui.add_space(16.0);
                legend(ui, QUIET, "Found by the finder");
                ui.add_space(16.0);
                legend(ui, theme::CAUTION, "The finder is not sure: listen");
            });
        });
    }

    /// Drops on or off for this one song. Off saves an empty list (no drop ring, flash or build-up; kicks still show).
    /// On brings back the list it had before it was switched off here, else config.toml's list or the finder's.
    fn song_drops_switch(&mut self, ui: &mut egui::Ui) {
        let mut on = !self.drops.marks.is_empty();
        let off_text = if self.drops.unsaved_found {
            "The finder found no drop in this song. Double-click the timeline to place one."
        } else {
            "None: no drop ring, flash or build-up in this song; kicks still show. Double-click the timeline to place one."
        };
        let count = self.drops.marks.len();
        let on_text = if count == 1 { "1 drop, shown below.".to_string() } else { format!("{count} drops, shown below.") };
        ui.horizontal(|ui| {
            if views::toggle(ui, &mut on, "Drops in this song").on_hover_text("Off: this song has no drops. On: its list comes back").changed() {
                self.set_song_drops(on);
            }
            ui.label(RichText::new("Drops in this song").color(TEXT));
            ui.add_space(8.0);
            views::quiet(ui, if on { on_text.as_str() } else { off_text });
        });
    }

    fn set_song_drops(&mut self, on: bool) {
        self.drops.forget_asked = false;
        if !on {
            let mine = !self.drops.unsaved_found && self.drops.timeline.as_ref().is_some_and(|tl| tl.source.as_deref() == Some("app"));
            self.drops.off_restores = mine;
            self.drops.marks.clear();
            self.drops.selected = None;
            self.drops.changed();
            self.save_drops_now(); // the list it had goes on the history: Ctrl+Z, or the switch, brings it back
            return;
        }
        self.save_drops_now();
        if std::mem::take(&mut self.drops.off_restores) && self.drops.history.last().is_some_and(|list| !list.is_empty()) {
            self.drops.undo();
            self.save_drops_now();
        } else if let (Some(engine), Some(song)) = (&self.engine, &self.drops.song) {
            // Let go of the empty list, as "Forget my list" does: config.toml's list or the finder's is used again.
            self.drops.dirty = None;
            self.drops.forgotten = None;
            engine.save_drops(song, None);
        }
    }

    pub fn close_drops(&mut self) {
        self.save_drops_now();
        self.stop_playing();
        self.drops.open = false;
    }

    fn drop_controls(&mut self, ui: &mut egui::Ui) {
        let sel = self.drops.selected.filter(|&i| i < self.drops.marks.len());
        ui.horizontal(|ui| {
            let playing = self.drops.playing.is_some() || self.drops.fetching_audio;
            let label = if playing { "Stop" } else { "Listen" };
            let tip = if sel.is_some() {
                "Plays from 3 s before the selected drop (Space)"
            } else if self.drops.cursor.is_some() {
                "Plays from the point you clicked on the timeline (Space)"
            } else {
                "Plays the middle of what is shown. Click the timeline to choose where (Space)"
            };
            if ui.add(egui::Button::new(label).min_size(Vec2::new(84.0, 30.0))).on_hover_text(tip).clicked() {
                if playing { self.stop_playing() } else { self.listen() }
            }
            let point = self.drops.add_point();
            let add = ui.add_enabled(point.is_some(), egui::Button::new("Add drop  D").min_size(Vec2::new(0.0, 30.0)));
            if add
                .on_hover_text("A main drop where the song is playing, or at the point you clicked (it settles on the nearest hard hit; Alt: exactly there)")
                .on_disabled_hover_text("Click the timeline first, or listen: then it goes where the song is")
                .clicked()
                && let Some(t) = point
            {
                let free = ui.input(|i| i.modifiers.alt);
                self.drops.add_at(t, free);
            }
            ui.separator();
            ui.add_enabled_ui(sel.is_some(), |ui| {
                let main = sel.is_some_and(|i| self.drops.marks[i].main);
                if ui.selectable_label(sel.is_some() && main, "Main").on_hover_text("The ring and the flash").clicked()
                    && let Some(i) = sel
                {
                    self.drops.marks[i].main = true;
                    self.drops.changed();
                }
                if ui.selectable_label(sel.is_some() && !main, "Soft").on_hover_text("The flash only (a pre-drop, a return after a break)").clicked()
                    && let Some(i) = sel
                {
                    self.drops.marks[i].main = false;
                    self.drops.changed();
                }
                if ui.button("Remove").on_hover_text("Delete").clicked()
                    && let Some(i) = sel
                {
                    self.drops.marks.remove(i);
                    self.drops.selected = None;
                    self.drops.changed();
                }
                // Not after Remove just took it: the index may now be past the end.
                if let Some(i) = sel.filter(|&i| i < self.drops.marks.len()) {
                    let mut t = self.drops.marks[i].t;
                    let response = ui.add(
                        egui::DragValue::new(&mut t)
                            .speed(0.01)
                            .fixed_decimals(3) // a time typed to the millisecond is shown and kept so
                            .suffix(" s")
                            .update_while_editing(false) // typing 125.5 does not move the drop to 1, 12 and 125 first
                            .range(0.05..=self.drops.timeline.as_ref().map_or(1.0, latest)),
                    );
                    if response
                        .on_hover_text("Exact time, used as it is (drag or type; ← → nudge by 0.01 s, Shift by 0.1 s). A drop cannot start in the 2 s after the music ends.")
                        .changed()
                    {
                        self.drops.marks[i].t = t;
                        self.drops.changed();
                    }
                    views::quiet(ui, player_clock(t));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mine = self.drops.timeline.as_ref().is_some_and(|tl| tl.source.as_deref() == Some("app"));
                // Two steps, and Ctrl+Z brings the list back: it is the only copy of drops placed by ear.
                let label = if self.drops.forget_asked { "Forget it?" } else { "Forget my list…" };
                if ui
                    .add_enabled(mine, egui::Button::new(label))
                    .on_hover_text("Let go of the list placed here: back to config.toml's list, or to what the finder finds")
                    .clicked()
                {
                    if self.drops.forget_asked {
                        self.drops.forget_asked = false;
                        self.drops.dirty = None;
                        self.drops.forgotten = Some(self.drops.marks.clone());
                        if let (Some(engine), Some(song)) = (&self.engine, &self.drops.song) {
                            engine.save_drops(song, None);
                        }
                    } else {
                        self.drops.forget_asked = true;
                    }
                }
                if !mine {
                    self.drops.forget_asked = false;
                }
                if ui.button("Use what the finder found").on_hover_text("Replace the list with the finder's drops").clicked()
                    && let Some(tl) = &self.drops.timeline
                {
                    self.drops.marks = tl.found.iter().map(|f| Mark { t: f.t, main: f.main }).collect();
                    self.drops.finder = true; // the finder's again: its doubts show until each is changed or kept
                    self.drops.selected = None;
                    self.drops.changed();
                }
            });
        });
        // The selected drop's doubt, on a line of its own under the row (beside the time it ran under the buttons).
        if let Some(why) = sel.and_then(|i| self.drops.marks.get(i)).and_then(|m| self.drops.doubt_of(m)) {
            ui.label(RichText::new(format!("Check: {}. {DOUBT_TIP}", why.to_lowercase())).font(theme::small()).color(theme::CAUTION));
        }
    }

    fn timeline_canvas(&mut self, ui: &mut egui::Ui) {
        let Some(tl) = self.drops.timeline.clone() else { return };
        let total = tl.seconds.max(1.0);
        let (mut v0, mut v1) = self.drops.view.unwrap_or((0.0, total));
        let width = ui.available_width();
        let height = (ui.available_height() - 190.0).clamp(200.0, 440.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Drop timeline"));
        let ruler = Rect::from_min_size(rect.min, Vec2::new(width, 22.0));
        let lane = Rect::from_min_max(Pos2::new(rect.left(), ruler.bottom() + 4.0), rect.max);
        let x_of = |t: f64, v0: f64, v1: f64| lane.left() + ((t - v0) / (v1 - v0)) as f32 * lane.width();
        let t_of = |x: f32, v0: f64, v1: f64| v0 + ((x - lane.left()) / lane.width()) as f64 * (v1 - v0);

        // Zoom (wheel, round the pointer) and move (Shift+wheel).
        if response.hovered() {
            let (scroll, zoom, shift, pointer) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift, i.pointer.hover_pos()));
            let wheel = if shift { 0.0 } else { scroll.y };
            // Wheel up zooms in, as Ctrl+wheel and a pinch do.
            let factor = (zoom as f64) * (1.0 + wheel as f64 * 0.003).clamp(0.5, 2.0);
            if let Some(p) = pointer.filter(|_| (factor - 1.0).abs() > 1e-4) {
                let at = t_of(p.x, v0, v1);
                let span = ((v1 - v0) / factor).max(4.0).min(total); // a song under 4 s: its whole length
                let left = ((at - v0) / (v1 - v0)) * span;
                v0 = (at - left).clamp(0.0, total - span);
                v1 = v0 + span;
            }
            let pan = if shift { scroll.y + scroll.x } else { scroll.x };
            if pan != 0.0 {
                let shift_s = -(pan as f64) / lane.width() as f64 * (v1 - v0);
                let span = v1 - v0;
                v0 = (v0 + shift_s).clamp(0.0, total - span);
                v1 = v0 + span;
            }
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(lane, theme::R_CONTROL, theme::BG);
        painter.rect_stroke(lane, theme::R_CONTROL, Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);

        // The ruler: a tick every 1, 5, 10, 15, 30 or 60 s, whichever leaves room for its label.
        let span = v1 - v0;
        let step = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0].into_iter().find(|s| span / s * 70.0 < width as f64).unwrap_or(60.0);
        let mut tick = (v0 / step).ceil() * step;
        while tick <= v1 {
            let x = x_of(tick, v0, v1);
            painter.vline(x, ruler.bottom() - 6.0..=ruler.bottom(), Stroke::new(1.0, QUIET));
            painter.vline(x, lane.top()..=lane.bottom(), Stroke::new(1.0, Color32::from_white_alpha(6)));
            let label = if step < 1.5 { player_clock(tick) } else { player_clock(tick).trim_end_matches(".0").to_string() };
            painter.text(Pos2::new(x + 3.0, ruler.top()), Align2::LEFT_TOP, label, theme::small(), QUIET);
            tick += step;
        }

        // The song's loudness, mirrored round the middle: violet when quiet, to cyan at full.
        let mid = lane.center().y;
        let half = lane.height() * 0.42;
        let n = tl.level.len().max(1);
        let columns = if tl.level.is_empty() { 0 } else { lane.width().max(1.0) as usize };
        for c in 0..columns {
            let a = v0 + (c as f64 / columns as f64) * span;
            let b = v0 + ((c + 1) as f64 / columns as f64) * span;
            let (i0, i1) = (((a / total) * n as f64) as usize, (((b / total) * n as f64).ceil() as usize).clamp(1, n));
            let v = tl.level[i0.min(n - 1)..i1.max(i0.min(n - 1) + 1)].iter().copied().fold(0.0f32, f32::max);
            let x = lane.left() + c as f32 + 0.5;
            let color = theme::accent_at(v * v).gamma_multiply(0.55);
            painter.vline(x, (mid - half * v)..=(mid + half * v).max(mid - half * v + 1.0), Stroke::new(1.0, color));
        }

        // Hard hits, where drops settle, when there is room to see them.
        let hits_in_view = tl.hits.iter().filter(|h| h[0] >= v0 && h[0] <= v1).count();
        if hits_in_view > 0 && (lane.width() as usize) / hits_in_view >= 4 {
            for h in tl.hits.iter().filter(|h| h[0] >= v0 && h[0] <= v1) {
                let x = x_of(h[0], v0, v1);
                let len = 4.0 + 6.0 * (h[1] as f32 - 0.6).clamp(0.0, 0.9);
                painter.vline(x, (lane.bottom() - len)..=lane.bottom(), Stroke::new(1.0, QUIET.gamma_multiply(0.6)));
            }
        }

        // The finder's drops that are not in the list: faint dashed lines; an amber mark on one it is not sure of.
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut tip: Option<String> = None;
        for f in &tl.found {
            if f.t < v0 || f.t > v1 || self.drops.marks.iter().any(|m| (m.t - f.t).abs() < 0.3) {
                continue;
            }
            let x = x_of(f.t, v0, v1);
            painter.add(Shape::dashed_line(
                &[Pos2::new(x, lane.top() + 4.0), Pos2::new(x, lane.bottom() - 4.0)],
                Stroke::new(1.0, QUIET.gamma_multiply(0.7)),
                4.0,
                4.0,
            ));
            let label = painter.text(
                Pos2::new(x + 4.0, lane.bottom() - 18.0),
                Align2::LEFT_TOP,
                if f.main { "found" } else { "found, soft" },
                theme::small(),
                QUIET.gamma_multiply(0.8),
            );
            if let Some(why) = f.doubt() {
                doubt_mark(&painter, Pos2::new(label.right() + 9.0, label.center().y));
                if pointer.is_some_and(|p| lane.contains(p) && (p.x - x).abs() <= 8.0) {
                    tip = Some(format!("Found by the finder; it is not sure: {}.", why.to_lowercase()));
                }
            }
        }

        // The drops.
        let near = |p: Pos2, marks: &[Mark]| {
            marks
                .iter()
                .enumerate()
                .filter(|(_, m)| m.t >= v0 && m.t <= v1)
                .map(|(i, m)| (i, (x_of(m.t, v0, v1) - p.x).abs()))
                .filter(|(_, d)| *d <= 8.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        let hovered_mark = pointer.filter(|p| lane.contains(*p)).and_then(|p| near(p, &self.drops.marks));
        let doubts: Vec<Option<String>> = self.drops.marks.iter().map(|m| self.drops.doubt_of(m)).collect();
        for (i, m) in self.drops.marks.iter().enumerate() {
            if m.t < v0 || m.t > v1 {
                continue;
            }
            let x = x_of(m.t, v0, v1);
            let color = if m.main { VIOLET } else { CYAN };
            let selected = self.drops.selected == Some(i);
            let hot = selected || hovered_mark == Some(i) || self.drops.dragging == Some(i);
            let top = if m.main { lane.top() + 10.0 } else { lane.top() + 34.0 };
            if hot {
                painter.vline(x, top..=lane.bottom(), Stroke::new(6.0, color.gamma_multiply(0.18)));
            }
            painter.vline(x, top..=lane.bottom(), Stroke::new(if hot { 2.5 } else { 2.0 }, color));
            let head = Pos2::new(x, top);
            if m.main {
                painter.circle_filled(head, if hot { 7.0 } else { 6.0 }, color);
            } else {
                painter.circle(head, if hot { 6.5 } else { 5.5 }, theme::BG, Stroke::new(2.0, color));
            }
            if selected {
                painter.circle_stroke(head, 10.0, Stroke::new(1.5, TEXT));
            }
            let label = format!("{} {}", if m.main { "main" } else { "soft" }, player_clock(m.t));
            let align = if x > lane.right() - 90.0 { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            let dx = if align == Align2::RIGHT_CENTER { -12.0 } else { 12.0 };
            painter.text(Pos2::new(x + dx, top), align, label, theme::small(), if hot { TEXT } else { color });
            if let Some(why) = &doubts[i] {
                // On the other side of the head from its label, so neither covers the other.
                doubt_mark(&painter, Pos2::new(x - dx * 1.25, top));
                if hovered_mark == Some(i) && self.drops.dragging.is_none() {
                    tip = Some(format!("Check: {}. {DOUBT_TIP}", why.to_lowercase()));
                }
            }
        }
        if let Some(text) = tip {
            response.clone().on_hover_text(text);
        }

        // The listening point: where a click put it.
        if let Some(t) = self.drops.cursor.filter(|t| *t >= v0 && *t <= v1) {
            let x = x_of(t, v0, v1);
            painter.add(Shape::dashed_line(&[Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())], Stroke::new(1.5, TEXT.gamma_multiply(0.85)), 5.0, 3.0));
            let tip = Pos2::new(x, lane.top());
            painter.add(Shape::convex_polygon(vec![tip + Vec2::new(-6.0, -7.0), tip + Vec2::new(6.0, -7.0), tip + Vec2::new(0.0, 1.0)], TEXT, Stroke::NONE));
        }

        // The playhead, and the time under the pointer.
        if let Some((start, since)) = self.drops.playing {
            let t = start + since.elapsed().as_secs_f64();
            if t > start + PLAY_S {
                self.drops.playing = None;
            } else {
                if t >= v0 && t <= v1 {
                    painter.vline(x_of(t, v0, v1), lane.top()..=lane.bottom(), Stroke::new(1.5, Color32::WHITE));
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some(p) = pointer.filter(|p| lane.contains(*p)) {
            if self.drops.dragging.is_none() && hovered_mark.is_none() {
                painter.vline(p.x, lane.top()..=lane.bottom(), Stroke::new(1.0, Color32::from_white_alpha(40)));
            }
            let t = t_of(p.x, v0, v1);
            painter.text(Pos2::new(p.x + 6.0, lane.top() + 4.0), Align2::LEFT_TOP, player_clock(t), theme::small(), TEXT);
        }

        // Clicks and drags.
        let free = ui.input(|i| i.modifiers.alt);
        if response.drag_started()
            && let Some(i) = response.interact_pointer_pos().and_then(|p| near(p, &self.drops.marks))
        {
            self.drops.dragging = Some(i);
            self.drops.selected = Some(i);
        }
        if let (Some(i), Some(p)) = (self.drops.dragging, response.interact_pointer_pos())
            && response.dragged()
            && i < self.drops.marks.len()
        {
            self.drops.marks[i].t = self.drops.snap(t_of(p.x.clamp(lane.left(), lane.right()), v0, v1), free);
        }
        if response.drag_stopped() && self.drops.dragging.take().is_some() {
            self.drops.changed();
        }
        // Not the click that closed the song list above: that one only closes it. A click on a drop selects it; anywhere
        // else it chooses where to listen from (and the sound goes there if it plays). A double-click places a drop.
        if response.clicked()
            && !self.drops.popup_was_open
            && let Some(p) = response.interact_pointer_pos()
        {
            match near(p, &self.drops.marks) {
                Some(i) => {
                    self.drops.selected = Some(i);
                    self.drops.cursor = None;
                }
                None if lane.contains(p) || ruler.contains(p) => {
                    let t = t_of(p.x, v0, v1).clamp(0.0, total);
                    self.drops.cursor = Some(t);
                    self.drops.selected = None;
                    if self.drops.playing.is_some() || self.drops.fetching_audio {
                        self.play_clip(t);
                    }
                }
                None => {}
            }
        }
        if response.double_clicked()
            && !self.drops.popup_was_open
            && let Some(p) = response.interact_pointer_pos().filter(|p| lane.contains(*p) && near(*p, &self.drops.marks).is_none())
        {
            self.drops.add_at(t_of(p.x, v0, v1), free);
            self.drops.cursor = None;
        }
        if response.secondary_clicked()
            && let Some(i) = response.interact_pointer_pos().and_then(|p| near(p, &self.drops.marks))
        {
            self.drops.marks[i].main = !self.drops.marks[i].main;
            self.drops.selected = Some(i);
            self.drops.changed();
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(if self.drops.dragging.is_some() {
                egui::CursorIcon::Grabbing
            } else if hovered_mark.is_some() {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::PointingHand
            });
        }

        // The strip under the timeline: the whole song, the part shown, drag to move it.
        let (strip, strip_response) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click_and_drag());
        let sp = ui.painter_at(strip);
        sp.rect_filled(strip, 4, theme::BG);
        for m in &self.drops.marks {
            let x = strip.left() + (m.t / total) as f32 * strip.width();
            sp.vline(x, strip.y_range(), Stroke::new(1.5, if m.main { VIOLET } else { CYAN }));
        }
        let shown = Rect::from_min_max(
            Pos2::new(strip.left() + (v0 / total) as f32 * strip.width(), strip.top()),
            Pos2::new(strip.left() + (v1 / total) as f32 * strip.width(), strip.bottom()),
        );
        sp.rect(shown, 4, Color32::from_white_alpha(14), Stroke::new(1.0, if strip_response.hovered() { TEXT } else { QUIET }), StrokeKind::Inside);
        if let Some(p) = strip_response.interact_pointer_pos().filter(|_| strip_response.dragged() || strip_response.clicked()) {
            let span = v1 - v0;
            let centre = ((p.x - strip.left()) / strip.width()) as f64 * total;
            v0 = (centre - span / 2.0).clamp(0.0, total - span);
            v1 = v0 + span;
        }
        strip_response.on_hover_text("The whole song; the light box is the part shown. Drag it to move.");
        self.drops.view = Some((v0, v1));

        // Keys, while the sheet is open, no text is being typed and no button or list has the keyboard (Space would
        // press it and play as well).
        let focus_elsewhere = ui.ctx().memory(|m| m.focused()).is_some_and(|id| id != response.id);
        if !ui.ctx().text_edit_focused() && !focus_elsewhere {
            let (space, delete, left, right, shift, undo, add, up, down) = ui.input(|i| {
                let first = |key: egui::Key| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers, .. } if *k == key && !modifiers.command));
                (
                    // Its first press only: held down, Windows repeats it, and the clip started and stopped over and over.
                    first(egui::Key::Space),
                    i.key_pressed(egui::Key::Delete),
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.modifiers.shift,
                    i.modifiers.command && i.key_pressed(egui::Key::Z),
                    first(egui::Key::D),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                )
            });
            if up || down {
                self.drops.select_step(if up { -1 } else { 1 });
            }
            if add && let Some(t) = self.drops.add_point() {
                let free = ui.input(|i| i.modifiers.alt);
                self.drops.add_at(t, free);
            }
            if undo {
                self.save_drops_now(); // the change in hand becomes one step to undo
                self.drops.undo();
            }
            if space {
                if self.drops.playing.is_some() || self.drops.fetching_audio {
                    self.stop_playing();
                } else {
                    self.listen();
                }
            }
            if let Some(i) = self.drops.selected.filter(|&i| i < self.drops.marks.len()) {
                if delete {
                    self.drops.marks.remove(i);
                    self.drops.selected = None;
                    self.drops.changed();
                } else if left || right {
                    let step = if shift { 0.1 } else { 0.01 } * if left { -1.0 } else { 1.0 };
                    self.drops.marks[i].t = (self.drops.marks[i].t + step).min(latest(&tl)).max(0.05);
                    self.drops.changed();
                }
            }
        }
    }
}

/// The amber mark of a drop the finder is not sure of: the app's alert mark (views::alert_mark), at `c`.
fn doubt_mark(painter: &egui::Painter, c: Pos2) {
    painter.circle(c, 6.5, theme::CAUTION, Stroke::new(1.5, theme::BG));
    painter.text(c + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, "!", egui::FontId::proportional(10.0), theme::BG);
}

fn legend(ui: &mut egui::Ui, color: Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, color);
    views::quiet(ui, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_lists_round_trip() {
        let marks = parse(&[json!(73.4), json!("113.0 soft"), json!("50.03"), json!(true)]);
        assert_eq!(marks, vec![Mark { t: 50.03, main: true }, Mark { t: 73.4, main: true }, Mark { t: 113.0, main: false }]);
        assert_eq!(marks[2].entry(), json!("113.00 soft"));
        assert_eq!(marks[1].entry(), json!(73.4));
        // To the millisecond, as placed or typed; the lists saved before read and write back as they were.
        assert_eq!(Mark { t: 64.05, main: true }.entry(), json!(64.05));
        assert_eq!(Mark { t: 64.123_4, main: true }.entry(), json!(64.123));
        assert_eq!(Mark { t: 61.735, main: false }.entry(), json!("61.735 soft"));
        assert_eq!(Mark { t: 45.1, main: false }.entry(), json!("45.10 soft"));
        let old = [json!(64.08), json!("61.73 soft"), json!("130.30 soft"), json!(108.0)];
        assert_eq!(parse(&old).iter().map(|m| m.entry()).collect::<Vec<_>>(), [json!("61.73 soft"), json!(64.08), json!(108.0), json!("130.30 soft")]);
        assert_eq!(parse(&[json!("61.735 soft")]), vec![Mark { t: 61.735, main: false }]);
    }

    /// docs/AUDIO_TIMING_PLAN.md 2: an Alt mark at 64.050 s stays there (the engine used to move it to a hit at 64.000);
    /// ordinary snapping still takes the nearest hard hit; nothing can be placed after the music ends.
    #[test]
    fn a_placed_time_is_kept_to_the_millisecond() {
        let mut editor = Editor::default();
        editor.set_timeline(Timeline { seconds: 200.0, last: Some(197.98), hits: vec![[64.0, 1.0], [198.5, 1.0]], ..Default::default() });
        editor.add_at(64.05, true);
        assert_eq!(editor.marks, vec![Mark { t: 64.05, main: true }]);
        assert_eq!(editor.marks[0].entry(), json!(64.05));
        editor.add_at(64.08, false);
        assert_eq!(editor.marks.len(), 1, "a second drop on the same spot selects the one there");
        editor.marks.clear();
        editor.add_at(64.08, false);
        assert_eq!(editor.marks, vec![Mark { t: 64.0, main: true }], "snapped to the hard hit");
        assert_eq!(editor.snap(199.0, false), 197.98, "a hit after the last start is not snapped to");
        assert_eq!(editor.snap(199.0, true), 197.98);
        assert_eq!(latest(&Timeline { seconds: 50.0, ..Default::default() }), 49.95, "an older engine: the song's end");
    }

    /// Save, reopen, undo, switch off and on, They're right and Use what the finder found: every step keeps each time
    /// as it was (no rounding to a hundredth, no hit looked for).
    #[test]
    fn times_survive_every_step_of_the_editor() {
        let mut app = crate::App::for_test();
        app.drops.open = true;
        app.drops.song = Some("A".into());
        let found = vec![crate::model::Found { t: 61.733, main: false, ..Default::default() }, crate::model::Found { t: 64.0, main: true, ..Default::default() }];
        let tl = Timeline { seconds: 200.0, last: Some(197.98), hits: vec![[64.0, 1.0]], found, ..Default::default() };
        app.drops.set_timeline(tl.clone());
        assert!(app.drops.unsaved_found);
        let entries = |app: &crate::App| app.drops.marks.iter().map(|m| m.entry()).collect::<Vec<_>>();
        // They're right: the finder's list as it is.
        app.drops.changed();
        app.save_drops_now();
        assert_eq!(entries(&app), [json!("61.733 soft"), json!(64.0)]);
        // An Alt placement, saved; reopened from what was saved.
        app.drops.add_at(120.456, true);
        app.save_drops_now();
        let saved = entries(&app);
        assert_eq!(saved, [json!("61.733 soft"), json!(64.0), json!(120.456)]);
        app.drops.set_timeline(Timeline { pinned: Some(saved.clone()), source: Some("app".into()), ..tl.clone() });
        assert_eq!(entries(&app), saved, "reopened as saved");
        // Undo, after a nudge.
        app.drops.selected = Some(2);
        app.drops.marks[2].t += 0.01;
        app.drops.changed();
        app.save_drops_now();
        assert_eq!(entries(&app)[2], json!(120.466));
        app.drops.undo();
        app.save_drops_now();
        assert_eq!(entries(&app), saved, "undo brings the time back to the millisecond");
        // Off, then on: the list placed here comes back.
        app.set_song_drops(false);
        assert!(app.drops.marks.is_empty());
        app.set_song_drops(true);
        assert_eq!(entries(&app), saved, "switched on again: the same list");
        // Use what the finder found: its times, to the millisecond.
        app.drops.marks = tl.found.iter().map(|f| Mark { t: f.t, main: f.main }).collect();
        app.drops.changed();
        assert_eq!(entries(&app), [json!("61.733 soft"), json!(64.0)]);
    }

    /// The owner: "its not very intuitive the select a spot to play from, instead it immediately places a drop when
    /// clicking on the graph". A click chooses where to listen; a double-click (or D, or Add drop) places a drop.
    #[test]
    fn a_click_chooses_where_to_listen_and_a_double_click_places_a_drop() {
        use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
        let mut app = crate::App::for_test();
        app.drops.open = true;
        app.drops.song = Some("A".into());
        app.drops.set_timeline(Timeline { seconds: 100.0, level: vec![0.5; 100], hits: vec![[50.02, 0.9]], ..Default::default() });
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut frame = |app: &mut crate::App, events: Vec<Event>| {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))), events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| app.timeline_canvas(ui));
            out.textures_delta.clear();
        };
        let at = Pos2::new(500.0, 200.0); // the middle of the lane: 50 s
        let click = |app: &mut crate::App, frame: &mut dyn FnMut(&mut crate::App, Vec<Event>)| {
            frame(app, vec![Event::PointerMoved(at)]);
            frame(app, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
            frame(app, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        };
        frame(&mut app, vec![]);
        click(&mut app, &mut frame);
        assert!(app.drops.marks.is_empty(), "a click places no drop");
        let t = app.drops.cursor.expect("it chooses where to listen");
        assert!((49.0..51.0).contains(&t), "{t}");
        assert!(app.drops.dirty.is_none(), "nothing to save");
        click(&mut app, &mut frame); // the second click of a double-click
        assert_eq!(app.drops.marks, vec![Mark { t: 50.02, main: true }], "a double-click places one, on the hard hit");
        assert!(app.drops.dirty.is_some());
        // D places one where the song is while it plays.
        app.drops.playing = Some((70.0, Instant::now()));
        frame(&mut app, vec![Event::Key { key: egui::Key::D, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        assert_eq!(app.drops.marks.len(), 2);
        assert!((70.0..70.5).contains(&app.drops.marks[1].t), "{:?}", app.drops.marks);
    }

    /// A timeline from an engine before 0.1.0.60 has no `last` and no confidence: it reads, and nothing is doubted.
    #[test]
    fn old_engine_payloads_still_read() {
        let old: Timeline = serde_json::from_str(r#"{"title":"A","seconds":100.0,"level":[0.5],"hits":[[50.0,0.9]],"found":[{"t":50.0,"main":true}],"pinned":null,"source":null}"#).unwrap();
        assert_eq!(old.last, None);
        assert!(old.found[0].doubt().is_none());
        let new: Timeline = serde_json::from_str(
            r#"{"title":"A","seconds":100.0,"last":97.98,"found":[{"t":50.0,"main":true,"confidence":"check","reason":"Two possible starts"},{"t":80.0,"main":false,"confidence":"strong"}]}"#,
        )
        .unwrap();
        assert_eq!(new.last, Some(97.98));
        assert_eq!(new.found[0].doubt(), Some("Two possible starts"));
        assert_eq!(new.found[1].doubt(), None);
    }

    fn doubtful() -> Timeline {
        let found = |t: f64, main: bool, why: Option<&str>| crate::model::Found {
            t,
            main,
            confidence: Some(if why.is_some() { "check" } else { "strong" }.into()),
            reason: why.map(str::to_string),
        };
        Timeline {
            title: "A".into(),
            seconds: 200.0,
            last: Some(197.98),
            level: vec![0.5; 200],
            hits: vec![[64.0, 1.0], [64.5, 0.9], [120.0, 1.0]],
            found: vec![found(64.0, true, Some("Two possible starts")), found(64.5, false, Some("Right after another drop")), found(120.0, true, None)],
            ..Default::default()
        }
    }

    /// docs/AUDIO_TIMING_PLAN.md 6: the finder's doubt shows on its own marks, and goes when a mark is changed by hand,
    /// when its list is kept (They're right) and on a list saved before; Use what the finder found brings it back.
    #[test]
    fn the_finders_doubts_show_on_its_own_marks_only() {
        let mut app = crate::App::for_test();
        app.drops.open = true;
        app.drops.song = Some("A".into());
        app.drops.set_timeline(doubtful());
        let doubts = |app: &crate::App| app.drops.marks.iter().map(|m| app.drops.doubt_of(m)).collect::<Vec<_>>();
        assert_eq!(doubts(&app), [Some("Two possible starts".to_string()), Some("Right after another drop".to_string()), None]);
        // Moved by hand (a nudge): the owner's now.
        app.drops.marks[0].t += 0.01;
        app.drops.changed();
        assert_eq!(doubts(&app), [None, Some("Right after another drop".to_string()), None]);
        // Main/soft changed by hand: the owner's.
        app.drops.marks[1].main = true;
        assert_eq!(doubts(&app)[1], None);
        // Use what the finder found: its doubts again; They're right: gone.
        app.drops.marks = app.drops.timeline.as_ref().unwrap().found.iter().map(|f| Mark { t: f.t, main: f.main }).collect();
        app.drops.finder = true;
        assert_eq!(doubts(&app).iter().flatten().count(), 2);
        app.drops.finder = false;
        assert_eq!(doubts(&app).iter().flatten().count(), 0);
        // A list saved before and opened again is the owner's, even at the finder's times.
        app.drops.set_timeline(Timeline { pinned: Some(vec![json!(64.0), json!("64.50 soft")]), source: Some("app".into()), ..doubtful() });
        assert_eq!(doubts(&app).iter().flatten().count(), 0);
    }

    /// The sheet drawn whole, as the smallest window has it and larger, zoomed out and in, with two doubted drops half a
    /// second apart (their labels near each other): the amber marks are drawn, Up and Down select the drops, and the
    /// selected one says why it is doubted.
    #[test]
    fn doubted_drops_are_marked_and_say_why_when_selected() {
        use egui::{Event, Modifiers, RawInput, Rect};
        for (size, view) in [(Vec2::new(1116.0, 640.0), None), (Vec2::new(1400.0, 820.0), None), (Vec2::new(1116.0, 640.0), Some((62.0, 67.0)))] {
            let mut app = crate::App::for_test();
            app.drops.open = true;
            app.drops.song = Some("A".into());
            app.drops.set_timeline(doubtful());
            if view.is_some() {
                app.drops.view = view;
            }
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let frame = |app: &mut crate::App, events: Vec<Event>| {
                let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
                let mut out = ctx.run_ui(raw, |ui| app.drops_body(ui));
                out.textures_delta.clear();
                let mut texts = Vec::new();
                fn walk(shape: &Shape, out: &mut Vec<String>) {
                    match shape {
                        Shape::Text(t) => out.push(t.galley.text().to_string()),
                        Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                        _ => {}
                    }
                }
                out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
                texts
            };
            frame(&mut app, vec![]);
            let texts = frame(&mut app, vec![]);
            assert_eq!(texts.iter().filter(|t| *t == "!").count(), 2, "{size:?} {view:?}: one amber mark per doubted drop: {texts:?}");
            let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
            frame(&mut app, vec![key(egui::Key::ArrowDown)]);
            assert_eq!(app.drops.selected, Some(0), "Down selects the first drop");
            let texts = frame(&mut app, vec![]);
            assert!(texts.iter().any(|t| t.starts_with("Check: two possible starts. The finder is not sure")), "{texts:?}");
            frame(&mut app, vec![key(egui::Key::ArrowDown)]);
            frame(&mut app, vec![key(egui::Key::ArrowDown)]);
            assert_eq!(app.drops.selected, Some(2));
            let texts = frame(&mut app, vec![]);
            assert!(!texts.iter().any(|t| t.starts_with("Check:")), "a drop the finder is sure of says nothing: {texts:?}");
            frame(&mut app, vec![key(egui::Key::ArrowUp)]);
            assert_eq!(app.drops.selected, Some(1));
        }
    }

    #[test]
    fn the_clock_cuts_like_a_player() {
        assert_eq!(player_clock(65.99), "1:05.9");
        assert_eq!(player_clock(66.0), "1:06.0");
        assert_eq!(player_clock(0.0), "0:00.0");
        assert_eq!(player_clock(131.52), "2:11.5");
    }

    #[test]
    fn drops_settle_on_the_nearest_hard_hit() {
        let mut editor = Editor::default();
        editor.set_timeline(Timeline { seconds: 100.0, hits: vec![[10.0, 1.0], [10.2, 0.9]], ..Default::default() });
        assert_eq!(editor.snap(10.08, false), 10.0);
        assert_eq!(editor.snap(10.15, false), 10.2);
        assert_eq!(editor.snap(10.5, false), 10.5);
        assert_eq!(editor.snap(10.08, true), 10.08);
    }
}
