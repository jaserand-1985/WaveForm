//! Look: Fits each song / Default / Pick / Sets / Story, the gallery of visuals rendered on the first selected song,
//! and the chosen look large at three moments. A look picked can switch to a second one on every drop; a story has a look
//! for each part of the song, shown large one part at a time. Pictures come from the engine's still lane, one at
//! a time, and are kept on disk (cache.rs), so a second visit is instant.

use std::collections::HashSet;
use std::path::PathBuf;

use waveform_engine::footage::Piece;

use eframe::egui::{self, Rect, Vec2};
use serde_json::json;

use crate::engine::StillItem;
use crate::model::{Info, Song, Visual, is_footage};
use crate::sets::{self, Part, Set, part_label};
use crate::theme::{self, QUIET, R_PANEL};
use crate::views::{
    self,
    drops::exact_clock,
    live::{self, Look, Wanted},
    run::parse_clock,
};
use crate::{App, LookMode, Moment};

/// All that the engine's answer about a song's footage depends on.
#[derive(PartialEq)]
struct Question {
    song: String,
    /// Its file, and which one that is now (`cache::stamp`).
    file: (String, (u64, u64)),
    pieces: Vec<Piece>,
    /// Which files these are now.
    stamps: Vec<(u64, u64)>,
    /// What is on screen when.
    look: String,
}

fn stamps(pieces: &[Piece]) -> Vec<(u64, u64)> {
    pieces.iter().map(|piece| crate::cache::stamp(&piece.file)).collect()
}

/// What the Look column knows of the footage of the song shown.
#[derive(Default)]
pub struct FootageRow {
    /// What the engine was asked last.
    asked: Option<Question>,
    /// Counts the questions: an answer to an older one is late.
    turn: u64,
    /// What each piece is, in words, or why it cannot be read.
    about: Vec<Result<String, String>>,
    missing: Vec<(f64, f64)>,
    /// The engine has answered the last question, so `missing` is what is missing.
    known: bool,
    problem: Option<String>,
    /// Why the last question has no answer. It is asked again when somebody says so.
    unread: Option<String>,
    /// Why a song's footage was not saved, of this one or of one that was shown before.
    failed: Option<String>,
    /// Where the next piece shall begin, once somebody has set it.
    at: Option<f64>,
    /// The footage that was sent to be saved last, and which files these were then.
    sent: (Vec<Piece>, Vec<(u64, u64)>),
}

impl FootageRow {
    /// What a song without footage is told: that it has none, and where a look that has it in some parts only needs it.
    fn needed(&self, seconds: f64) -> String {
        let span = |&(from, to): &(f64, f64)| format!("from {} to {}", exact_clock(from), exact_clock(to));
        match &self.missing[..] {
            [] => "none picked yet".into(),
            // The engine leaves out a silent end of the song.
            [(from, to)] if *from == 0.0 && *to > seconds - 10.0 => "none picked yet".into(),
            all => format!("none picked yet, needed {}", all.iter().map(span).collect::<Vec<_>>().join(" and ")),
        }
    }

    /// The next frame that shows this song asks the engine the same once more.
    fn ask_again(&mut self) {
        if let Some(question) = &mut self.asked {
            question.look.clear();
        }
    }

    #[cfg(test)]
    pub fn turn(&self) -> u64 {
        self.turn
    }

    /// As when somebody sets where the next file begins.
    #[cfg(test)]
    pub fn begin_at(&mut self, at: f64) {
        self.at = Some(at);
    }

    /// Where the next file begins, unless it was set: where the first one is missing. If none is, it is another one for the
    /// first that there is. Not known until the engine has said what is missing.
    fn next(&self, pieces: &[Piece]) -> Option<f64> {
        let first = || self.missing.first().map(|gap| gap.0).or(pieces.first().map(|piece| piece.at)).unwrap_or(0.0);
        self.at.or_else(|| self.known.then(first))
    }
}

/// Whether a look, a set or a story shows the song's footage somewhere.
fn shows_footage(set: &Set) -> bool {
    is_footage(&set.look) || set.drop.as_deref().is_some_and(is_footage) || set.parts.values().any(|look| is_footage(look))
}

/// The piece that begins at this moment.
fn beginning(pieces: &[Piece], at: f64) -> Option<&Piece> {
    pieces.iter().find(|piece| (piece.at * 1000.0).round() == (at * 1000.0).round())
}

/// A song's footage with one piece more, in place of one that begins at the same moment.
fn with_piece(pieces: &[Piece], new: Piece) -> Vec<Piece> {
    let same = beginning(pieces, new.at);
    let mut all: Vec<Piece> = pieces.iter().filter(|piece| Some(*piece) != same).cloned().collect();
    all.push(new);
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    all
}

impl App {
    pub fn looks(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let Some(info) = self.info.clone() else { return };
        theme::column_label(ui, "LOOK");
        let options = [
            (LookMode::Fits, "Fits each song", "The engine picks the world that suits each song's mood"),
            (LookMode::Default, "Default", "The channel look, in the version set in Settings"),
            (LookMode::Pick, "Pick", "One look for every song selected, and another on its drops if you like"),
            (LookMode::Sets, "Sets", "Looks that go together, with everything chosen: one click"),
            (LookMode::Story, "Story", "The look changes with the song: opening, verse, build, drop, break, last drop and ending"),
        ];
        views::segmented(ui, &mut self.mode, &options, true);
        ui.add_space(4.0);

        // While the Colours sheet is open, its song (it can go to another one there).
        let song = self.shown_song().cloned();
        if let Some(song) = &song {
            self.still_song = Some(song.title.clone());
        }
        let no_selection = self.selected.is_empty();
        let default = self.default_look(&info);
        let stories = if self.mode == LookMode::Story { self.sets_shown(&info, true) } else { Vec::new() };
        if self.mode == LookMode::Story && !(self.story.is_story() && self.story.is_known(&info)) {
            self.story = stories.first().map(|(story, _)| story.clone()).unwrap_or_default();
        }
        // A story's part whose look the gallery picks. It starts with "none of its own", which has no id.
        let casting = self.mode == LookMode::Story && self.casting && self.story.is_story();
        let plain = Visual { title: same_as(self.part), ..Default::default() };
        let mut without = self.story.clone();
        without.cast(self.part, None);
        let fallback = without.look_in(self.part).to_string();
        let look_of = |v: &Visual| if v.id.is_empty() { fallback.clone() } else { v.id.clone() };
        let shown: Vec<&Visual> = match self.mode {
            LookMode::Default => channel_looks(&info),
            // What "Fits each song" can choose from: not the retired ones, nor new ones not approved yet ("pick").
            LookMode::Fits => info.visuals.iter().filter(|v| v.kind != "legacy" && v.kind != "pick").collect(),
            LookMode::Pick => info.visuals.iter().collect(),
            LookMode::Story if casting => Some(&plain).filter(|_| self.part != Part::Verse).into_iter().chain(&info.visuals).collect(),
            LookMode::Sets | LookMode::Story => Vec::new(),
        };
        if self.mode == LookMode::Pick && !info.visuals.iter().any(|v| v.id == self.picked) {
            self.picked = info.visuals.first().map(|v| v.id.clone()).unwrap_or_default();
        }
        if self.drop_look.as_ref().is_some_and(|d| *d == self.picked || !info.visuals.iter().any(|v| &v.id == d)) {
            self.drop_look = None;
        }
        let on_drops = self.mode == LookMode::Pick && self.on_drops;
        // The gallery that picks the look for the drops starts with "no other one".
        let shown: Vec<&Visual> = if on_drops {
            let (same, others): (Vec<&Visual>, Vec<&Visual>) = shown.into_iter().partition(|v| v.id == self.picked);
            same.into_iter().chain(others).collect()
        } else {
            shown
        };
        let sets = match self.mode {
            LookMode::Sets => self.sets_shown(&info, false),
            LookMode::Story if !casting => stories.clone(),
            _ => Vec::new(),
        };
        let set = self.set_shown(&info).filter(|_| self.mode == LookMode::Sets);
        let chosen: Option<Set> = match self.mode {
            LookMode::Pick => Some(self.pick_set()),
            LookMode::Default => Some(Set::of(&default)),
            LookMode::Fits => song.as_ref().and_then(|s| s.look.as_ref()).map(|l| l.pictured()).filter(|s| s.is_known(&info)),
            LookMode::Sets => set.as_ref().map(|(set, _)| set.clone()),
            LookMode::Story => Some(self.story.clone()).filter(Set::is_story),
        };
        let telling = self.mode == LookMode::Story && chosen.is_some();
        // The large picture: a story shows the part chosen in its strip.
        let large = |app: &App, set: &Set| if telling { part_picture(set, app.part) } else { (set.clone(), app.moment) };
        if self.mode == LookMode::Pick {
            self.pair_row(ui, &info, song.as_ref());
            ui.add_space(4.0);
        }
        if telling {
            self.story_row(ui, song.as_ref());
            ui.add_space(4.0);
        }

        // Ask for what is missing: the large picture first, then the tiles, then the other moments. Also while a render
        // runs (the next song of the queue is set up meanwhile; a picture takes the GPU for a second or two), but not
        // while a settings change is on its way to user.json (the engine would draw the old one under the new one's
        // name); the ones on disk show anyway.
        let ask = self.settings_settled();
        if let Some(song) = &song {
            let mut wanted: Vec<(Set, Moment)> = Vec::new();
            if self.colors.open {
                // Only the picture the Colours sheet shows: each change of colour is a new set of pictures.
                wanted.push((Set::of(&self.colors_look(&info, song)), self.moment));
            } else {
                if let Some(set) = &chosen {
                    wanted.push(large(self, set));
                }
                wanted.extend(shown.iter().map(|v| (Set::of(&look_of(v)), Moment::Drop)));
                wanted.extend(sets.iter().flat_map(|(set, _)| tile_pictures(set)));
                if let Some(set) = chosen.as_ref().filter(|_| telling) {
                    wanted.extend(Part::ALL.map(|part| part_picture(set, part)));
                } else if let Some(set) = &chosen {
                    wanted.extend([Moment::Calm, Moment::Groove, Moment::Drop].map(|m| (set.clone(), m)));
                }
            }
            self.want_stills(ui.ctx(), song, &wanted, ask);
        }

        let drops_off = song.as_ref().is_some_and(|s| s.drops.as_ref().and_then(serde_json::Value::as_array).is_some_and(Vec::is_empty))
            || self.settings.pointer("/timing/drops") == Some(&serde_json::Value::Bool(false));
        let story_saved = stories.iter().find(|(s, _)| *s == self.story);
        let hint = match (self.mode, no_selection) {
            (_, true) => "No song selected: the pictures are of the last one shown.".to_string(),
            (LookMode::Story, _) if drops_off => "Drops are off for this song: it plays the opening, the verse and the ending only.".to_string(),
            (LookMode::Story, _) if casting => format!("Pick the look of this part. {}.", part_label(self.part).1),
            (LookMode::Story, _) if story_saved.is_none() => "You changed this story. Save as… keeps it for any song.".to_string(),
            (LookMode::Story, _) => format!("{} Click a part to change its look.", self.story.note).trim_start().to_string(),
            (LookMode::Pick | LookMode::Sets, _) if drops_off && chosen.as_ref().is_some_and(|s| s.drop.is_some()) => {
                "Drops are off for this song: it keeps the first look all the way.".to_string()
            }
            (LookMode::Fits, _) => "Each song gets the world that suits its mood. Songs with a saved look keep it.".to_string(),
            (LookMode::Default, _) => "The channel look. Click a version to make it the default.".to_string(),
            (LookMode::Pick, _) if on_drops => "Every drop switches to the look picked here, and back after it.".to_string(),
            (LookMode::Pick, _) => "Every song selected gets the look picked here.".to_string(),
            (LookMode::Sets, _) => set.as_ref().map_or(String::new(), |(set, _)| format!("{}. {}", set.words(&info), set.note)),
        };
        if let Some((mine, true)) = set.as_ref().or(story_saved.filter(|_| !casting)) {
            self.own_set_row(ui, &hint, &mine.name);
        } else {
            views::quiet(ui, hint);
        }
        // Default puts a logo in the middle: say whose, and where to change it.
        if self.mode == LookMode::Default {
            let badge = self.get_str(&["look", "badge"], "");
            let name = std::path::Path::new(&badge).file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
            ui.horizontal(|ui| {
                views::quiet(ui, "Logo in the middle:");
                ui.label(egui::RichText::new(if badge.is_empty() { "WaveForm's badge".to_string() } else { name }).font(theme::small()).color(theme::TEXT));
                if views::button(ui, "Change in Settings…").on_hover_text("Use your own logo, such as your channel's").clicked() {
                    self.close_drops(); // its clip stops, and its list is saved now
                    self.close_lyrics();
                    self.close_colors();
                    self.settings_open = true;
                }
            });
        }
        if let (Some(song), Some(set)) = (&song, chosen.as_ref().filter(|set| shows_footage(set))) {
            self.footage_row(ui, song, set, window);
        }
        self.song_switches(ui);
        ui.add_space(4.0);

        // The ring round the cover, for a look picked here that has a choice of them (its scene's "rings").
        let ringed: Option<String> = chosen
            .as_ref()
            .filter(|_| (matches!(self.mode, LookMode::Pick | LookMode::Default) || casting) && self.rings_on())
            .map(|set| if casting { set.look_in(self.part).to_string() } else { set.drop.clone().filter(|_| on_drops).unwrap_or(set.look.clone()) });
        let rings: Vec<String> =
            ringed.as_ref().and_then(|id| info.visuals.iter().find(|v| &v.id == id)).map(|v| v.rings.clone()).filter(|r| r.len() > 1).unwrap_or_default();

        // The large picture takes what is left under the gallery, at 16:9, at most the width. While the song plays in it, it
        // is larger, and the gallery keeps a row.
        let width = ui.available_width();
        let ring_h = if rings.is_empty() { 0.0 } else { RING_ROW_H } + if telling { PARTS_ROW_H } else { 0.0 };
        let room = ui.available_height() - 52.0 - ring_h;
        let still_h = (width * 9.0 / 16.0).min(ui.available_height() * 0.46).max(120.0);
        let live_h = (width * 9.0 / 16.0).min(room - GALLERY_ROW_H).max(still_h);
        let grown = ui.ctx().animate_bool_with_time_and_easing(ui.scope_id().with("live-size"), self.live.on(), 0.3, egui::emath::easing::cubic_in_out);
        let gallery_h = (room - egui::lerp(still_h..=live_h, grown)).max(GALLERY_ROW_H);
        let dim = if self.mode == LookMode::Fits || no_selection { 0.55 } else { 0.0 };
        // Keep Default's versions in one row even in the smallest window.
        let cell_width = match self.mode {
            LookMode::Default => 118.0,
            LookMode::Sets | LookMode::Story if !casting => 168.0, // two pictures in one, or four
            _ => 128.0,
        };
        let columns = ((width + 8.0) / cell_width).floor().max(2.0) as usize;
        let tile_w = ((width - 8.0 * (columns as f32 - 1.0) - 14.0) / columns as f32).floor();
        let mut picked_now: Option<String> = None;
        let picture = |set: &Set, moment: Moment| song.as_ref().map(|s| self.set_still(s, set, moment));
        let is_failed = |path: &Option<PathBuf>| path.as_ref().is_some_and(|p| self.failed.contains(p));
        egui::ScrollArea::vertical().id_salt("gallery").max_height(gallery_h).auto_shrink([false, true]).show(ui, |ui| {
            let heading = |ui: &mut egui::Ui, text: &str| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    views::quiet(ui, text);
                    let rect = ui.available_rect_before_wrap();
                    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, theme::HAIRLINE));
                });
            };
            for group in sets.chunk_by(|a, b| a.1 == b.1) {
                if sets[0].1 {
                    heading(ui, if group[0].1 { "Yours" } else { "Ready-made" });
                }
                for row in group.chunks(columns) {
                    ui.horizontal(|ui| {
                        for (one, _) in row {
                            let paths: Vec<Option<PathBuf>> = tile_pictures(one).iter().map(|(set, m)| picture(set, *m)).collect();
                            let ready: Vec<_> = paths.iter().map(|p| p.as_deref().filter(|p| self.ready.contains(*p))).collect();
                            let failed = paths.iter().any(is_failed);
                            let selected = if telling { self.story.name == one.name } else { set.as_ref().is_some_and(|(s, _)| s.name == one.name) };
                            let response = views::tile(ui, tile_w, &ready, &one.name, selected, dim, true, song.is_some() && !failed);
                            let tip = if failed { "A picture of this set could not be made".to_string() } else { one.words(&info) };
                            if response.on_hover_text(tip).clicked() {
                                picked_now = Some(one.name.clone());
                            }
                        }
                    });
                }
            }
            let mut legacy_heading = false;
            let groups: Vec<Vec<&Visual>> = {
                let (main, legacy): (Vec<&Visual>, Vec<&Visual>) = shown.iter().partition(|v| v.kind != "legacy");
                vec![main, legacy]
            };
            for group in groups.iter().filter(|g| !g.is_empty()) {
                if group[0].kind == "legacy" && !legacy_heading {
                    legacy_heading = true;
                    heading(ui, "Legacy");
                }
                for row in group.chunks(columns) {
                    ui.horizontal(|ui| {
                        for visual in row {
                            let path = picture(&Set::of(&look_of(visual)), Moment::Drop);
                            let ready = path.as_ref().filter(|p| self.ready.contains(*p));
                            let selected = match self.mode {
                                LookMode::Pick if on_drops => &visual.id == self.drop_look.as_ref().unwrap_or(&self.picked),
                                LookMode::Pick => visual.id == self.picked,
                                LookMode::Default => visual.id == default,
                                LookMode::Story => visual.id == self.story.own_look(self.part).unwrap_or_default(),
                                LookMode::Fits | LookMode::Sets => false,
                            };
                            let enabled = self.mode != LookMode::Fits;
                            let name = if on_drops && visual.id == self.picked {
                                "Same look".to_string()
                            } else if visual.id == default {
                                format!("{} (default)", visual.title)
                            } else if visual.kind == "pick" {
                                format!("{} (new)", visual.title)
                            } else {
                                visual.title.clone()
                            };
                            let failed = is_failed(&path);
                            let waiting = song.is_some() && !failed; // no song: no picture is coming
                            let response = views::tile(ui, tile_w, &[ready.map(|p| p.as_path())], &name, selected, dim, enabled, waiting);
                            let response =
                                if failed { response.on_hover_text("This picture could not be made") } else { response.on_hover_text(&visual.title) };
                            if response.clicked() {
                                picked_now = Some(visual.id.clone());
                            }
                        }
                    });
                }
            }
        });
        if let Some(id) = picked_now {
            match self.mode {
                LookMode::Pick if on_drops => self.drop_look = Some(id).filter(|id| *id != self.picked),
                LookMode::Pick => self.picked = id,
                LookMode::Sets => (self.set, self.deleting_set) = (id, None),
                LookMode::Story if casting => self.story.cast(self.part, Some(id).filter(|id| !id.is_empty())),
                LookMode::Story => {
                    self.story = stories.iter().find(|(s, _)| s.name == id).map(|(s, _)| s.clone()).unwrap_or_default();
                    self.deleting_set = None;
                }
                LookMode::Default if id != default => self.set_setting(&["look", "default"], json!(id)),
                _ => {}
            }
        }

        // The large picture and its moment.
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let changed = if telling && story_saved.is_none() { ", changed" } else { "" };
            let title = match &chosen {
                // The picture of one part. Played, a story is all of them.
                Some(set) if telling && !self.live.on() => {
                    let look = info.look_title(set.look_in(self.part));
                    format!("{}{changed}: {look} in the {}", set.name, part_label(self.part).0.to_lowercase())
                }
                Some(set) => {
                    format!("{}{changed}{}", called(set, &info), song.as_ref().map_or(String::new(), |s| format!(" on {}", s.title)))
                }
                None => "Picked for each song when it is made".to_string(),
            };
            // A long song title is cut here, not the moments beside it.
            let moments = chosen.is_some() && !telling;
            let room = ui.available_width() - if moments { 220.0 } else { 0.0 };
            ui.allocate_ui_with_layout(egui::Vec2::new(room.max(60.0), 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&title).color(theme::TEXT)).truncate()).on_hover_text(&title);
            });
            // The moments only mean something when there is a picture to show them in.
            if moments {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_max_width(210.0);
                    // While the song plays each of them is a place to jump to, and none is where it is.
                    let mut moment = if self.live.on() { Moment::Part(Part::Open) } else { self.moment };
                    let options = [
                        (Moment::Calm, "calm", "A quiet part"),
                        (Moment::Groove, "groove", "A busy part"),
                        (Moment::Drop, "drop", "A few seconds into a drop"),
                    ];
                    if views::segmented(ui, &mut moment, &options, true) {
                        self.moment = moment;
                        self.live.go_to(moment);
                    }
                });
            }
        });
        if telling {
            self.parts_row(ui, &info);
        }
        if let Some(id) = ringed.as_ref().filter(|_| !rings.is_empty()) {
            self.ring_row(ui, id, &rings);
        }
        let rect = ui.available_rect_before_wrap();
        let h = rect.height().min(rect.width() * 9.0 / 16.0);
        let pic = Rect::from_min_size(rect.min + Vec2::new((rect.width() - h * 16.0 / 9.0) / 2.0, 0.0), Vec2::new(h * 16.0 / 9.0, h));
        ui.allocate_rect(pic, egui::Sense::hover());
        match (&song, &chosen) {
            (Some(s), Some(set)) => {
                let (set, moment) = large(self, set);
                let path = self.set_still(s, &set, moment);
                let ready = self.ready.contains(&path).then_some(path.as_path());
                let failed = self.failed.contains(&path);
                views::picture(ui, pic, ready, "", R_PANEL, if no_selection { 0.4 } else { 0.0 }, !failed);
                if ready.is_none() && !self.live.on() {
                    // Play is in the middle.
                    let label = if failed { "This picture could not be made" } else { "Making the picture" };
                    ui.painter().text(pic.center_bottom() - Vec2::new(0.0, 14.0), egui::Align2::CENTER_BOTTOM, label, theme::small(), QUIET);
                }
                // Played, a story is all of its parts.
                let whole = chosen.as_ref().unwrap_or(&set);
                let item = self.still_item(s, whole, Moment::Drop);
                let look = Look { key: item.out.clone(), width: live::width_for(live_h * 16.0 / 9.0 * ui.pixels_per_point()) };
                let wanted = Wanted { title: s.title.clone(), file: s.file.clone(), item: item.asked(), name: called(whole, &info), look };
                self.live_view(ui, pic, &wanted, moment);
            }
            _ => {
                self.live.off();
                ui.painter().rect_filled(pic, R_PANEL, theme::RAISED);
                let text = if song.is_none() { "Pick a song to see the looks on it" } else { "The engine picks the world for each song when it is made" };
                ui.painter().text(pic.center(), egui::Align2::CENTER_CENTER, text, theme::small(), QUIET);
            }
        }
    }

    /// The look picked, and the one its drops switch to: which of the two the gallery picks. And the way to keep both as
    /// a set.
    fn pair_row(&mut self, ui: &mut egui::Ui, info: &Info, song: Option<&Song>) {
        let own = song.and_then(|s| self.colors_for(s));
        let ring_of = |id: &str| self.settings.pointer(&format!("/look/rings/{id}")).and_then(serde_json::Value::as_str).map(str::to_string);
        let picked = Set { ring: ring_of(&self.picked), drop_ring: self.drop_look.as_deref().and_then(ring_of), ..self.pick_set() };
        if self.naming_row(ui, picked, own.as_ref()) {
            return;
        }
        let first = info.look_title(&self.picked);
        let second = self.drop_look.as_ref().map(|d| info.look_title(d));
        ui.horizontal(|ui| {
            ui.scope(|ui| {
                ui.set_width(ui.available_width() - 118.0);
                let labels = (format!("Look: {first}"), format!("On drops: {}", second.as_deref().unwrap_or("same look")));
                let options = [
                    (false, labels.0.as_str(), "The gallery picks the look"),
                    (true, labels.1.as_str(), "The gallery picks another look for the drops: every drop switches to it, and back after it"),
                ];
                views::segmented(ui, &mut self.on_drops, &options, true);
            });
            if views::button(ui, "Save as set…").on_hover_text("Keep these looks, their rings and this song's appearance under a name, for any song").clicked()
            {
                self.naming_set = Some((second.map_or(first.clone(), |second| format!("{first} + {second}")), own.is_some()));
            }
        });
    }

    /// Over a story: whether the gallery shows the stories or the looks for the part chosen. And the way to keep it.
    fn story_row(&mut self, ui: &mut egui::Ui, song: Option<&Song>) {
        let own = song.and_then(|s| self.colors_for(s));
        if self.naming_row(ui, Set { note: String::new(), ..self.story.clone() }, own.as_ref()) {
            return;
        }
        ui.horizontal(|ui| {
            ui.scope(|ui| {
                ui.set_width(ui.available_width() - 92.0);
                let part = format!("Look: {}", part_label(self.part).0);
                let options = [
                    (false, "Stories", "The gallery picks the story"),
                    (true, part.as_str(), "The gallery picks the look for this part of the song. The strip under it picks the part"),
                ];
                views::segmented(ui, &mut self.casting, &options, true);
            });
            if views::button(ui, "Save as…").on_hover_text("Keep this story under a name of your own, for any song").clicked() {
                let name =
                    if sets::ready_made().iter().any(|s| s.name == self.story.name) { format!("My {}", self.story.name) } else { self.story.name.clone() };
                self.naming_set = Some((name, false));
            }
        });
    }

    /// The parts of the song in order, each with its look. A click shows that part large, and the gallery picks its look.
    fn parts_row(&mut self, ui: &mut egui::Ui, info: &Info) {
        let holds = |part: Part| self.story.own_look(part).map_or("same".to_string(), |look| info.look_title(look));
        let cells: Vec<(&str, String, bool)> = Part::ALL.iter().map(|&part| (part_label(part).0, holds(part), self.story.own_look(part).is_some())).collect();
        let tips: Vec<String> = Part::ALL
            .iter()
            .zip(&cells)
            .map(|(&part, (_, holds, own))| format!("{}: {}", part_label(part).1, if *own { holds.clone() } else { same_as(part).to_lowercase() }))
            .collect();
        let mut at = Part::ALL.iter().position(|p| *p == self.part).unwrap_or_default();
        ui.add_space(4.0);
        if views::cells(ui, &mut at, &cells, &tips) {
            (self.part, self.casting) = (Part::ALL[at], true);
            self.live.go_to(Moment::of(self.part));
        }
    }

    /// While a set is being named: the row that keeps `set` under the name typed. False: none is.
    fn naming_row(&mut self, ui: &mut egui::Ui, set: Set, own: Option<&serde_json::Value>) -> bool {
        if let Some((name, with_colors)) = &mut self.naming_set {
            let (mut save, mut cancel) = (false, false);
            let taken = sets::ready_made().iter().any(|s| s.name.eq_ignore_ascii_case(name.trim()));
            ui.horizontal(|ui| {
                let room = ui.available_width() - if own.is_some() { 330.0 } else { 150.0 };
                let edit = ui.add(egui::TextEdit::singleline(name).id(egui::Id::unique("set-name")).hint_text("The set's name").desired_width(room.max(120.0)));
                if ui.memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
                save |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                cancel |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
                if own.is_some() {
                    ui.checkbox(with_colors, "This song's appearance")
                        .on_hover_text("Its colors, cover size, vignette and reactions go with the set, to every song");
                }
                let tip = if taken {
                    "A set WaveForm comes with has this name"
                } else {
                    "Keep these looks under this name. One of yours with the same name is replaced"
                };
                let ok = !name.trim().is_empty() && !taken;
                save |= ui.add_enabled_ui(ok, |ui| views::button(ui, "Save")).inner.on_hover_text(tip).on_disabled_hover_text(tip).clicked();
                save &= ok;
                cancel |= views::button(ui, "Cancel").clicked();
            });
            if save {
                let colors = if *with_colors { set.colors_over(own) } else { set.colors.clone() };
                let set = Set { name: name.trim().to_string(), colors, ..set };
                if set.is_story() {
                    (self.story, self.casting) = (set.clone(), false);
                } else {
                    (self.mode, self.set) = (LookMode::Sets, set.name.clone());
                }
                match self.sets.iter_mut().find(|s| s.name.eq_ignore_ascii_case(&set.name)) {
                    Some(old) => *old = set,
                    None => self.sets.push(set),
                }
            }
            if save || cancel {
                self.naming_set = None;
            }
            return true;
        }
        false
    }

    /// Under a set saved here: what is in it, and Delete, which asks once more.
    fn own_set_row(&mut self, ui: &mut egui::Ui, hint: &str, name: &str) {
        ui.horizontal(|ui| {
            let asked = self.deleting_set.as_deref() == Some(name);
            let room = ui.available_width() - if asked { 170.0 } else { 70.0 };
            ui.allocate_ui_with_layout(Vec2::new(room.max(60.0), 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(hint).font(theme::small()).color(QUIET)).truncate()).on_hover_text(hint);
            });
            if !asked {
                if views::button(ui, "Delete…").on_hover_text("Take this set off the list. Videos made with it stay as they are").clicked() {
                    self.deleting_set = Some(name.to_string());
                }
            } else if views::button(ui, "Delete this set").clicked() {
                self.sets.retain(|s| s.name != name);
                if self.story.name == name {
                    self.story = Set::default(); // the first one there is, in the next frame
                }
                self.deleting_set = None;
            } else if views::button(ui, "Keep it").clicked() {
                self.deleting_set = None;
            }
        });
    }

    /// What Pick has now.
    pub fn pick_set(&self) -> Set {
        Set { drop: self.drop_look.clone().filter(|d| *d != self.picked), ..Set::of(&self.picked) }
    }

    /// The sets, or the stories, this version can make, the ones saved here (true) first.
    fn sets_shown(&self, info: &Info, stories: bool) -> Vec<(Set, bool)> {
        let own = self.sets.iter().map(|s| (s.clone(), true));
        own.chain(sets::ready_made().iter().map(|s| (s.clone(), false))).filter(|(s, _)| s.is_story() == stories && s.is_known(info)).collect()
    }

    /// The set chosen, or the first one there is; true: saved here.
    pub fn set_shown(&self, info: &Info) -> Option<(Set, bool)> {
        let sets = self.sets_shown(info, false);
        sets.iter().find(|(s, _)| s.name == self.set).or(sets.first()).cloned()
    }

    /// Settings have the rings on.
    fn rings_on(&self) -> bool {
        self.settings.pointer("/look/circle") != Some(&serde_json::Value::Bool(false))
    }

    /// The ring round the cover for look `id`, which can have any of `rings`: Auto (the one that suits each song's
    /// energy, picked when its video is made, as before there was a choice) or one of them, for every video and picture
    /// of that look (Settings' look.rings; a song in the queue keeps the choice it was added with).
    fn ring_row(&mut self, ui: &mut egui::Ui, id: &str, rings: &[String]) {
        let set = self.settings.pointer(&format!("/look/rings/{id}")).and_then(serde_json::Value::as_str);
        let mut value = set.and_then(|s| rings.iter().position(|r| r == s)).map_or(0, |i| i + 1);
        let labels: Vec<String> = rings.iter().map(|r| ring_label(r)).collect();
        let mut options: Vec<(usize, &str, &str)> = vec![(0, "Auto", "The ring that suits each song's energy, picked when its video is made")];
        options.extend(labels.iter().enumerate().map(|(i, label)| (i + 1, label.as_str(), "This ring in every video of this look")));
        let mut changed = false;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Ring").color(theme::TEXT)).on_hover_text("The ring round the cover in this look");
            changed = views::segmented(ui, &mut value, &options, true);
        });
        if changed {
            let mut table = self.settings.pointer("/look/rings").and_then(serde_json::Value::as_object).cloned().unwrap_or_default();
            match value.checked_sub(1).and_then(|i| rings.get(i)) {
                Some(style) => table.insert(id.to_string(), json!(style)),
                None => table.remove(id),
            };
            self.set_setting(&["look", "rings"], serde_json::Value::Object(table));
        }
    }

    /// The version "Default" means: the one just chosen here, before the engine has answered.
    pub fn default_look(&self, info: &crate::model::Info) -> String {
        self.settings.pointer("/look/default").and_then(|v| v.as_str()).unwrap_or(&info.default).to_string()
    }

    /// The song shown: its drops and its lyrics, each on or off at a click, and the way to their editors. Both are the
    /// song's own (user.json), whatever the look.
    fn song_switches(&mut self, ui: &mut egui::Ui) {
        let Some(song) = self.picture_song().cloned() else { return };
        // "Drops in this song" is off when its list is empty (the engine reads [] as "no drops").
        let drops_on = self.switch_shown(&song.title, "drops", song.drops.as_ref().and_then(serde_json::Value::as_array).is_none_or(|list| !list.is_empty()));
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(150.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&song.title).font(theme::small()).color(QUIET)).truncate())
                    .on_hover_text(format!("{}: its drops and lyrics", song.title));
            });
            let mut on = drops_on;
            if views::toggle(ui, &mut on, "Drops").on_hover_text("The ring and the flash on its drops. Off: none in this song").changed() {
                self.song_switch.insert((song.title.clone(), "drops"), (on, std::time::Instant::now()));
                self.quick_drops(&song.title, song.drops.as_ref(), on);
            }
            ui.label(egui::RichText::new("Drops").color(theme::TEXT));
            // The finder's drops, never checked by ear: it gets about one in ten wrong (tools/drop_score.py).
            let unchecked = drops_on && song.drops.is_none() && self.settings.pointer("/timing/drops") != Some(&serde_json::Value::Bool(false));
            let edit = views::button(ui, "Edit…");
            if unchecked {
                views::alert_mark(ui, edit.rect);
            }
            let tip = if unchecked {
                "Not checked by ear: these are the drop finder's, and it gets about one drop in ten wrong. Listen to them here, and keep them or move them"
            } else {
                "Place this song's drops on its timeline"
            };
            if edit.on_hover_text(tip).clicked() {
                self.close_lyrics();
                self.open_drops();
            }
            ui.add_space(14.0);
            let has = song.lyrics.is_some();
            let mut lyrics_on = has && self.switch_shown(&song.title, "lyrics", song.lyrics_on);
            let toggle = ui.add_enabled_ui(has, |ui| views::toggle(ui, &mut lyrics_on, "Lyrics")).inner;
            let toggle = toggle
                .on_hover_text(if song.lyrics.as_deref() == Some("timed") {
                    "Its lyrics, timed to the singing, at the bottom of the video"
                } else {
                    "Its lyrics at the bottom of the video: they are timed to the singing when it is made"
                })
                .on_disabled_hover_text("No lyrics in this song's file: add them with Edit…");
            if toggle.changed()
                && let Some(engine) = &self.engine
            {
                self.song_switch.insert((song.title.clone(), "lyrics"), (lyrics_on, std::time::Instant::now()));
                engine.lyrics(&song.title, serde_json::json!({"on": lyrics_on}));
            }
            ui.label(egui::RichText::new("Lyrics").color(if has { theme::TEXT } else { QUIET }));
            // Lines whose timing the listening doubts (unheard, odd, moved): the timing editor marks them.
            let doubted = lyrics_on && (song.lyrics_checks > 0 || song.lyrics_unmarked);
            let edit = views::button(ui, "Edit…");
            if doubted {
                views::alert_mark(ui, edit.rect);
            }
            let tip = match song.lyrics_checks {
                _ if !doubted => "This song's lyrics: from its file, pasted, or an LRC file".to_string(),
                0 => "Timed by listening before doubtful lines were marked: Time them again to see which lines need a look (making the video does it too), or listen through them in Check the timing… and press They're right".to_string(),
                1 => "1 line's timing is doubtful: Check the timing… marks it".to_string(),
                n => format!("{n} lines' timing is doubtful: Check the timing… marks them"),
            };
            if edit.on_hover_text(tip).clicked() {
                self.open_lyrics();
            }
            ui.add_space(14.0);
            // No switch: a song always has colours, its own or each look's, and reacts as Settings say or its own way.
            // "Colors…" until it also held the cover's size and the vignette (2026-12-15).
            let own = crate::colors::Own::from_value(song.colors.as_ref());
            let (recolored, reacts, frames) = (own.recolors(), own.react.iter().any(Option::is_some), own.frames());
            let label = egui::RichText::new("Appearance…").color(if recolored || reacts || frames { theme::CYAN } else { theme::TEXT });
            let tip = if recolored || reacts || frames {
                let mine: Vec<&str> = [(recolored, "colors"), (frames, "cover size, cover brightness or vignette"), (reacts, "way of reacting")]
                    .into_iter()
                    .filter_map(|(on, what)| on.then_some(what))
                    .collect();
                format!("This song has its own {}, in every look it is made with: change them", mine.join(", "))
            } else {
                "This song's colors, what is in its middle, how much of its cover shows and how bright, its vignette and how its picture reacts".to_string()
            };
            if ui.add(egui::Button::new(label)).on_hover_text(tip).clicked() {
                self.open_colors();
            }
        });
    }

    /// Which videos a song shows in the look "Footage", a line for each, and the way to add one: where it begins and its file.
    fn footage_row(&mut self, ui: &mut egui::Ui, song: &Song, set: &Set, window: Option<&eframe::Frame>) {
        // What is on screen when, in a video of the quality chosen, and which files they are now.
        let (quality, fps) = self.info.as_ref().map_or_else(Default::default, |info| {
            let quality = self.get_str(&["video", "quality"], &info.quality);
            let fps = info.qualities.get(&quality).map_or(0, |q| q.fps);
            (quality, fps)
        });
        let timing = ["/timing/drops", "/timing/trim_silence", "/timing/real_drums"].map(|path| self.settings.pointer(path));
        let look = json!([set.look, set.drop, set.parts, song.drops, song.kept, timing, fps]).to_string();
        let file = (song.file.clone(), crate::cache::stamp(song.file.as_ref()));
        let asked = Question { song: song.title.clone(), file, pieces: song.footage.clone(), stamps: stamps(&song.footage), look };
        let before = self.footage.asked.as_ref();
        let saving = self.footage_saving.contains(&song.title);
        if saving {
            // It is not asked about now: what is read may be old before it is told. What was told of another song is not this one's.
            if before.is_some_and(|q| q.song != asked.song) {
                self.footage = FootageRow { turn: self.footage.turn, ..Default::default() };
            }
        } else if before != Some(&asked) {
            let turn = self.footage.turn + 1;
            // Of the same song what was told stays in sight till the answer comes.
            let same = before.is_none_or(|q| (&q.song, &q.pieces) == (&asked.song, &asked.pieces));
            let told = if same { std::mem::take(&mut self.footage) } else { FootageRow::default() };
            self.footage = FootageRow { asked: Some(asked), turn, known: false, unread: None, ..told };
            if let Some(engine) = &self.engine {
                engine.footage(&song.title, set, &quality, None, turn);
            }
        }

        let mut change: Option<Vec<Piece>> = None;
        for (k, piece) in song.footage.iter().enumerate() {
            ui.horizontal(|ui| {
                views::quiet(ui, if k == 0 { "Its video:" } else { "then:" });
                let name = piece.file.file_name().map_or_else(|| piece.file.to_string_lossy(), |n| n.to_string_lossy());
                let from = if song.footage.len() == 1 && piece.at == 0.0 { String::new() } else { format!("  ·  from {}", exact_clock(piece.at)) };
                let (about, color) = match self.footage.about.get(k) {
                    Some(Ok(words)) => (format!("  ·  {words}"), theme::TEXT),
                    Some(Err(_)) => ("  ·  cannot be read".to_string(), theme::CAUTION),
                    None => (String::new(), theme::TEXT),
                };
                let room = egui::Vec2::new((ui.available_width() - 74.0).max(60.0), 20.0);
                ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let line = egui::RichText::new(format!("{name}{from}{about}")).font(theme::small()).color(color);
                    let why = self.footage.about.get(k).and_then(|about| about.as_ref().err()).map_or(String::new(), |why| format!("\n{why}"));
                    ui.add(egui::Label::new(line).truncate()).on_hover_text(format!("{}{why}", piece.file.display()));
                });
                let remove = ui.add_enabled_ui(!saving, |ui| views::button(ui, "Remove")).inner;
                if remove.on_hover_text("This song does not show this video any more. The file itself stays where it is").clicked() {
                    change = Some(song.footage.iter().filter(|other| *other != piece).cloned().collect());
                }
            });
        }
        ui.horizontal(|ui| {
            if song.footage.is_empty() {
                views::quiet(ui, "Its video:");
                views::quiet(ui, self.footage.needed(song.seconds));
            }
            views::quiet(ui, if song.footage.is_empty() { "·  begins at" } else { "Another begins at" });
            let next = self.footage.next(&song.footage);
            let mut at = next.unwrap_or(0.0);
            let time = egui::DragValue::new(&mut at)
                .speed(0.1)
                .range(0.0..=(song.seconds - 0.1).max(0.0))
                .update_while_editing(false) // typing 1:25 does not go to 1 and 12 first
                .custom_formatter(|t, _| if next.is_some() { exact_clock(t) } else { "\u{2026}".into() })
                .custom_parser(parse_clock);
            let response = ui.add(time);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Begins at"));
            if response
                .on_hover_text(
                    "The second of the song that the next video starts with: drag, or click and type. It is where the first one is missing until you change it",
                )
                .changed()
            {
                self.footage.at = Some(at);
            }
            let ready = !saving && (next.is_some() || self.footage.at.is_some());
            let there = beginning(&song.footage, at).filter(|_| ready).map(|piece| piece.file.file_name().unwrap_or_default().to_string_lossy());
            let word = match (ready, &there) {
                (false, _) if saving => "Saving…",
                (false, _) if self.footage.unread.is_none() => "Reading…",
                (_, None) => "Choose…",
                (_, Some(_)) => "Replace…",
            };
            let tip = match &there {
                None => "A video this song shows from there on, full frame, until it ends or the next one begins. Its own sound is not used".to_string(),
                Some(name) => format!("Another video in place of \"{name}\", which begins at this moment. For one more set another beginning"),
            };
            if ui.add_enabled(ready, egui::Button::new(word)).on_hover_text(tip).clicked()
                && let Some(file) =
                    views::dialog(window).set_title("The video this song shows").add_filter("Videos", &["mp4", "mov", "mkv", "webm", "avi", "m4v"]).pick_file()
            {
                change = Some(with_piece(&song.footage, Piece { file, at }));
            }
        });
        for why in [&self.footage.problem, &self.footage.failed, &self.footage.unread].into_iter().flatten() {
            ui.label(egui::RichText::new(why).font(theme::small()).color(theme::CAUTION));
        }
        if self.footage.unread.is_some()
            && !saving
            && views::button(ui, "Try again").on_hover_text("Ask once more what this song's footage is and where some is missing").clicked()
        {
            self.footage.ask_again();
        }
        if let Some(pieces) = change {
            let turn = self.footage_saves(&song.title, &pieces);
            if let Some(engine) = &self.engine {
                engine.footage(&song.title, set, &quality, Some(&pieces), turn);
            }
        }
    }

    /// The footage of the song shown is about to be saved. Until the engine has answered nobody can change it again, whatever song is
    /// shown meanwhile: the list here is still the one from before, and a change made of that would undo this one.
    pub fn footage_saves(&mut self, song: &str, pieces: &[Piece]) -> u64 {
        self.footage_saving.insert(song.to_string());
        self.footage_failed.remove(song);
        // Should this one fail as well, that is news.
        if let Some(run) = self.run.as_mut().filter(|run| run.refused.as_deref() == Some(song)) {
            run.refused = None;
        }
        let row = &mut self.footage;
        row.sent = (pieces.to_vec(), stamps(pieces));
        (row.turn, row.problem, row.unread, row.failed) = (row.turn + 1, None, None, None);
        row.turn
    }

    /// The engine told what a song's footage is, or could not take the file picked. Saves are written one after the other, so what
    /// one of them tells is what is kept, whatever song is shown by now. An answer to a question is that only while it is the
    /// last one asked: a save may have been written since it was read.
    pub fn footage_told(&mut self, song: String, turn: u64, saved: bool, result: Result<Box<crate::model::Footage>, String>) {
        let asked = self.footage.turn == turn && self.footage.asked.as_ref().is_some_and(|q| q.song == song);
        if !saved && !asked {
            return;
        }
        let mut changed = false;
        if let Ok(told) = &result
            && let Some(listed) = self.info.as_mut().and_then(|info| info.songs.iter_mut().find(|s| s.title == song))
            && listed.footage != told.footage
        {
            // It is part of the key of the song's pictures.
            listed.footage.clone_from(&told.footage);
            changed = true;
        }
        if saved {
            self.footage_saving.remove(&song);
            self.saves_sent += 1; // a list of songs that was asked for before this is older
        }
        if saved || changed {
            self.refresh();
        }
        if let (true, Err(message)) = (saved, &result) {
            self.footage_failed.insert(song.clone(), message.clone());
            if std::mem::take(&mut self.close_when_saved) {
                self.notice = Some((format!("Still open: the footage of \"{song}\" was not saved."), std::time::Instant::now()));
            }
        }
        let row = &mut self.footage;
        let shown = row.asked.as_ref().is_some_and(|q| q.song == song);
        match result {
            Ok(told) if asked => {
                // The answer is about the files as they were when it was asked for. Where one of them, or the list, is another one by now,
                // the next frame asks again.
                if saved && let Some(question) = &mut row.asked {
                    (question.pieces, question.stamps) = std::mem::take(&mut row.sent);
                    row.at = None;
                }
                let words = |piece: crate::model::FootagePiece| piece.about.map(|about| about.words()).ok_or(piece.problem.unwrap_or_default());
                row.about = told.pieces.into_iter().map(words).collect();
                (row.missing, row.problem, row.known) = (told.missing, told.problem, true);
            }
            // Shown again since: what was asked then may have been read before this was saved.
            Ok(_) if shown => *row = FootageRow { turn: row.turn, at: row.at, ..Default::default() },
            Ok(_) => {}
            // It has the footage that it had, and is asked about again.
            Err(message) if saved => {
                row.failed = Some(if asked { message } else { format!("{song}: not saved. {message}") });
                if shown {
                    row.ask_again();
                }
            }
            // Nothing is known of this question, and what was told for another one does not count for it.
            Err(message) => (row.unread, row.problem, row.missing) = (Some(message), None, vec![]),
        }
    }

    /// A switch as just flipped, until the song list says the same (or 6 s have passed: the save failed, and the list
    /// is the truth). It flipped back for a second or two before, and a second click then undid the first.
    fn switch_shown(&self, title: &str, which: &'static str, listed: bool) -> bool {
        match self.song_switch.get(&(title.to_string(), which)) {
            Some((on, at)) if *on != listed && at.elapsed() < std::time::Duration::from_secs(6) => *on,
            _ => listed,
        }
    }

    /// A new song list came: the switches it agrees with are no longer held.
    pub fn switches_listed(&mut self) {
        let Some(info) = &self.info else { return };
        self.song_switch.retain(|(title, which), (on, _)| {
            info.songs.iter().find(|s| &s.title == title).is_some_and(|s| {
                let listed =
                    if *which == "drops" { s.drops.as_ref().and_then(serde_json::Value::as_array).is_none_or(|list| !list.is_empty()) } else { s.lyrics_on };
                listed != *on
            })
        });
    }

    /// Drops on or off for one song from the Look column. Off saves an empty list; on brings back the list it had when
    /// it was switched off here, or lets config.toml's or the finder's apply again.
    fn quick_drops(&mut self, title: &str, list: Option<&serde_json::Value>, on: bool) {
        let Some(engine) = &self.engine else { return };
        if on {
            // The list, and the snapshot of the finder's drops it kept (so the picture comes back as it was).
            let back = self.drops_kept.remove(title);
            let list = back.as_ref().and_then(|v| v.get("list")).and_then(|v| v.as_array().cloned());
            let kept = back.as_ref().and_then(|v| v.get("kept")).and_then(|v| v.as_array().cloned()).unwrap_or_default();
            engine.save_drops(title, list, kept, None);
        } else {
            if let Some(list) = list.filter(|v| v.as_array().is_some_and(|a| !a.is_empty())) {
                let kept = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == title)).and_then(|s| s.kept.clone());
                self.drops_kept.insert(title.to_string(), serde_json::json!({"list": list, "kept": kept}));
            }
            engine.save_drops(title, Some(Vec::new()), Vec::new(), None);
        }
        if self.drops.song.as_deref() == Some(title) {
            // The Drops sheet reads the song again when it opens.
            self.drops.song = None;
            self.drops.timeline = None;
        }
    }

    /// Where the picture of one look on its own is kept.
    pub fn still(&self, song: &Song, visual: &str, moment: Moment) -> PathBuf {
        self.set_still(song, &Set::of(visual), moment)
    }

    /// Where the picture of a look, or of a set, on this song is kept: its name changes with everything it shows.
    pub fn set_still(&self, song: &Song, set: &Set, moment: Moment) -> PathBuf {
        let root = self.engine.as_ref().map(|e| e.location.root.clone()).unwrap_or_default();
        let setting = |path: &str| self.settings.pointer(path).map_or(String::new(), |v| v.to_string());
        let ring_of = |look: &str, own: Option<&String>| {
            own.filter(|_| self.rings_on()).map_or_else(|| setting(&format!("/look/rings/{look}")), |r| json!(r).to_string())
        };
        let mark = self.settings.pointer("/logo/picture").and_then(serde_json::Value::as_str).filter(|p| !p.is_empty());
        let mut look = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            setting("/look/emblem_colors"),
            setting("/look/badge"),         // the Default looks' badge
            setting("/look/badge_recolor"), // a badge in each look's colours, or its own
            setting("/look/cover_recolor"), // the cover in the middle in each look's colours, or as it is
            setting("/logo"),               // the glass logo in the middle of the looks with a circle, and its file
            mark.map_or(String::new(), |p| format!("{:?}", crate::cache::stamp(&waveform_engine::logo::place(&root, p)))),
            setting("/look/circle"),
            ring_of(&set.look, set.ring.as_ref()), // the ring chosen for this look: its pictures only
            setting("/timing/drops") + &setting("/timing/trim_silence") + &setting("/timing/real_drums"),
            setting("/react"), // camera, kick brightness and drop flash change the picture too
            song.drops.as_ref().map_or(String::new(), |d| d.to_string()),
            song.kept.as_ref().map_or(String::new(), |d| d.to_string()), // the finder's drops it keeps as found
            // The song's own colours: the Colours sheet's while they are set there.
            crate::colors::Own::key(set.colors_over(self.colors_for(song).as_ref()).as_ref()),
            // The Default looks show the song's timed lyrics: their timing, the style, and the switches.
            if song.lyrics_stamp > 0.0 && song.lyrics_on {
                format!(
                    "{}|{}|{}|{}|{}",
                    song.lyrics_stamp,
                    setting("/look/lyrics"),
                    setting("/look/lyrics_style"),
                    setting("/look/lyrics_room"),
                    song.lyrics_style.as_deref().unwrap_or("")
                )
            } else {
                String::new()
            }
        );
        if let Some(drop) = &set.drop {
            look += &format!("|{drop}|{}", ring_of(drop, set.drop_ring.as_ref()));
        }
        for piece in song.footage.iter().filter(|_| shows_footage(set)) {
            look += &format!("|{}|{:?}", piece.file.display(), crate::cache::stamp(&piece.file));
            if piece.at > 0.0 {
                look += &format!("|{}", piece.at);
            }
        }
        for (part, id) in &set.parts {
            look += &format!("|{}={id}|{}", part.word(), ring_of(id, None));
        }
        crate::cache::still_path(&root, &song.title, &song.file, &set.look, moment.word(), &look)
    }

    /// The picture of a look, or of a set, on this song, as the engine is asked for it.
    fn still_item(&self, song: &Song, set: &Set, moment: Moment) -> StillItem {
        let ring = |ring: &Option<String>| ring.clone().filter(|_| self.rings_on());
        let (ring, drop_ring) = (ring(&set.ring), ring(&set.drop_ring));
        StillItem {
            at: moment.word().to_string(),
            out: self.set_still(song, set, moment),
            colors: set.colors_over(self.colors_for(song).as_ref()),
            set: Set { ring, drop_ring, ..set.clone() },
        }
    }

    /// The pictures wanted now: the ones on disk are shown, the others are queued (when `ask`: not
    /// while a settings change is unsaved). Pictures no longer wanted, of another song or under a key a setting or
    /// the song's drops changed, leave memory and the queue: each is about 2 MB of RAM and of video memory.
    fn want_stills(&mut self, ctx: &egui::Context, song: &crate::model::Song, wanted: &[(Set, Moment)], ask: bool) {
        let wanted: Vec<StillItem> = wanted.iter().map(|(set, m)| self.still_item(song, set, *m)).collect();
        let keep: HashSet<PathBuf> = wanted.iter().map(|w| w.out.clone()).collect();
        if self.lane_song.as_deref() != Some(song.title.as_str()) {
            // Pictures queued for another song will not come; they may be asked for again later.
            self.pending.clear();
            self.failed.clear();
            self.absent.clear();
            self.lane_song = Some(song.title.clone());
            if let Some(engine) = &self.engine {
                engine.stills(&song.file, Vec::new());
            }
        }
        for path in self.ready.iter().filter(|p| !keep.contains(*p)) {
            ctx.forget_image(&views::file_uri(path));
        }
        self.ready.retain(|p| keep.contains(p));
        self.pending.retain(|p| keep.contains(p));
        let mut items: Vec<StillItem> = Vec::new();
        for item in wanted {
            let out = &item.out;
            let known = self.ready.contains(out) || self.pending.contains(out) || self.failed.contains(out) || self.absent.contains(out);
            if known || items.iter().any(|i| i.out == *out) {
                continue;
            }
            if out.is_file() {
                self.ready.insert(item.out);
            } else if ask {
                items.push(item);
            } else {
                self.absent.insert(item.out); // looked for once; asked for when asking is possible again
            }
        }
        let Some(engine) = &self.engine else { return };
        if !ask {
            return;
        }
        engine.keep_stills(&keep);
        for item in &items {
            self.pending.insert(item.out.clone());
        }
        if !items.is_empty() {
            engine.stills(&song.file, items);
        }
    }
}

/// The gallery is never lower than this: one row of tiles.
const GALLERY_ROW_H: f32 = 110.0;

/// The Ring row's height with the space above it, taken from the gallery so the large picture keeps its size.
const RING_ROW_H: f32 = 36.0;

/// The height of a story's strip of parts with the space above it, taken from the gallery like the Ring row's.
const PARTS_ROW_H: f32 = 50.0;

/// A look or a set in words: a set's name, else its looks'.
fn called(set: &Set, info: &Info) -> String {
    let looks: Vec<String> = set.looks().map(|(id, _)| info.look_title(id)).collect();
    if set.name.is_empty() { looks.join(" + ") } else { set.name.clone() }
}

/// What a part of the song without a look of its own plays with.
fn same_as(part: Part) -> String {
    match part {
        Part::Build => "No change".to_string(),
        Part::Last => "Same as Drop".to_string(),
        _ => "Same as Verse".to_string(),
    }
}

/// The picture of one part of a story: its look on its own, so every story that has it there shares the picture.
fn part_picture(story: &Set, part: Part) -> (Set, Moment) {
    let look = story.look_in(part);
    let ring = if look == story.look { &story.ring } else { &story.drop_ring };
    let ring = ring.clone().filter(|_| part == Part::Verse || part == Part::Drop);
    (Set { ring, colors: story.colors.clone(), ..Set::of(look) }, Moment::of(part))
}

/// The pictures of a tile: a set before a drop and in it, a story at four of its parts.
fn tile_pictures(set: &Set) -> Vec<(Set, Moment)> {
    if set.is_story() {
        [Part::Open, Part::Verse, Part::Drop, Part::Last].map(|part| part_picture(set, part)).into()
    } else {
        [Moment::Calm, Moment::Drop].map(|m| (set.clone(), m)).into()
    }
}

/// A ring style's name in the Ring row: "spikes" is Spikes.
fn ring_label(style: &str) -> String {
    let mut chars = style.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// The channel look's versions in a fixed order (the first version, "emblem", is v1): choosing
/// another default must not move the tiles under the pointer.
pub fn channel_looks(info: &crate::model::Info) -> Vec<&Visual> {
    let mut looks: Vec<&Visual> = info.visuals.iter().filter(|v| v.kind == "default" || v.kind == "channel").collect();
    looks.sort_by_key(|v| if v.id == "emblem" { String::new() } else { v.id.clone() });
    looks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_that_reads_footage_asks_for_it() {
        let scenes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shaders/scenes");
        let mut found = vec![];
        for file in std::fs::read_dir(scenes).unwrap().map(|file| file.unwrap().path()) {
            let look = file.file_stem().unwrap().to_string_lossy().into_owned();
            let reads = std::fs::read_to_string(&file).unwrap().contains("uniform sampler2D u_footage;");
            assert_eq!(shows_footage(&Set::of(&look)), reads, "{look}");
            found.extend(reads.then_some(look));
        }
        assert!(found.len() >= 2, "{found:?}");
        let story = Set { parts: [(Part::Open, "footage_sky".to_string())].into(), ..Set::of("ocean") };
        assert!(shows_footage(&story) && !shows_footage(&Set::of("ocean")));
    }

    #[test]
    fn a_new_piece_of_footage_takes_its_place() {
        let piece = |file: &str, at: f64| Piece { file: file.into(), at };
        let one = with_piece(&[], piece("whole.mp4", 0.0));
        assert_eq!(one, [piece("whole.mp4", 0.0)]);
        // The same beginning is another file for it, any other one more piece, in the order in which they begin.
        assert_eq!(with_piece(&one, piece("better.mp4", 0.0)), [piece("better.mp4", 0.0)]);
        let three = with_piece(&with_piece(&one, piece("last.mp4", 131.25)), piece("drop.mp4", 42.5));
        assert_eq!(three, [piece("whole.mp4", 0.0), piece("drop.mp4", 42.5), piece("last.mp4", 131.25)]);
        assert_eq!((beginning(&three, 42.5004).map(|p| &p.file), beginning(&three, 42.6)), (Some(&three[1].file), None));
        // It begins where somebody set it, or where the first one is missing, and nowhere before that is known.
        let mut row = FootageRow { missing: vec![(9.5, 12.0)], ..Default::default() };
        assert_eq!(row.next(&three), None);
        row.known = true;
        assert_eq!(row.next(&three), Some(9.5));
        row.missing.clear();
        assert_eq!((row.next(&three[1..]), row.next(&[])), (Some(42.5), Some(0.0)));
        (row.known, row.at) = (false, Some(77.0));
        assert_eq!(row.next(&three), Some(77.0));
        assert_eq!([0.0, 42.5, 96.233, 131.25, 59.9999].map(exact_clock), ["0:00.0", "0:42.5", "1:36.233", "2:11.250", "1:00.0"]);
        assert_eq!(["1:36.233", "2:11.25", "42.5"].map(parse_clock), [Some(96.233), Some(131.25), Some(42.5)]);
    }
}
