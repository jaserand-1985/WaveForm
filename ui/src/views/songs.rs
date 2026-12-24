//! Songs: one row per song (cover, title, a quiet line), search, selection, All / Not made / None. Songs and
//! folders dropped on the window join the list.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{Value, json};

use crate::App;
use crate::theme::{self, HAIRLINE, HOVER, PRESSED, QUIET, R_CONTROL, RAISED, TEXT, VIOLET};
use crate::views;

const ROW: f32 = 56.0;

impl App {
    /// `window`: the parent of the folder and file dialogs.
    pub fn songs(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let Some(info) = self.info.as_ref() else { return };
        let (mut add, mut new_folder, mut clear) = (None, None, false);
        let rendering = self.rendering();
        // Clear asks first, in a row of its own under the header.
        let asked_id = egui::Id::unique("clear-list-asked");
        let asked = ui.ctx().data(|d| d.get_temp::<bool>(asked_id)).unwrap_or(false) && !rendering;
        ui.horizontal(|ui| {
            theme::column_label(ui, "SONGS");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pick = views::button(ui, "Add songs…").on_hover_text("Pick song files from any folder; dropping them on the window does the same");
                if pick.clicked()
                    && let Some(files) = views::dialog(window).set_title("Songs to add").add_filter("Songs", &SONG_TYPES).pick_files()
                {
                    add = Some(files);
                }
                let can_clear = !rendering && !info.songs.is_empty();
                let response = ui
                    .add_enabled_ui(can_clear, |ui| {
                        views::button(ui, "Clear…")
                            .on_hover_text("Empty the list: no folder, no added songs. The files stay where they are")
                            .on_disabled_hover_text(if rendering { "After the render" } else { "The list is empty" })
                    })
                    .inner;
                if response.clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, !asked));
                }
                views::quiet(ui, info.songs.len().to_string());
            });
        });
        if asked {
            let queued = if self.queue.is_empty() { "" } else { " The queue is emptied too." };
            ui.label(egui::RichText::new(format!("Empty the list? Your files stay where they are.{queued}")).font(theme::small()).color(TEXT));
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Clear the list").color(theme::ERROR))).clicked() {
                    clear = true;
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, false));
                }
                if views::button(ui, "Keep it").clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, false));
                }
            });
            ui.add_space(4.0);
        }
        // Where the songs come from: shown here, changed here (also in Settings). Not during a render: songs waiting
        // in the queue would no longer be found.
        views::quiet(ui, "Songs come from");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let change = ui
                    .add_enabled_ui(!rendering, |ui| {
                        views::button(ui, "Change…")
                            .on_hover_text("Pick the folder songs are listed from (only read)")
                            .on_disabled_hover_text("After the render")
                    })
                    .inner;
                if change.clicked()
                    && let Some(folder) =
                        views::dialog(window).set_title("The folder with the songs").set_directory(&info.songs_dir).pick_folder()
                {
                    new_folder = Some(folder);
                }
                // The rest of the row, from the left: a short path starts at the edge, a long one is cut.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if info.songs_dir.is_empty() {
                        views::quiet(ui, "No folder: only the songs added");
                    } else {
                        ui.add(egui::Label::new(egui::RichText::new(&info.songs_dir).color(TEXT)).truncate()).on_hover_text(&info.songs_dir);
                    }
                });
            });
        });
        ui.add_space(4.0);
        if let Some(folder) = new_folder {
            self.set_setting(&["songs_dir"], json!(folder.display().to_string()));
        }
        if let Some(files) = add {
            self.add_dropped(files);
        }
        if clear {
            self.clear_list();
        }
        let Some(info) = self.info.as_ref() else { return };
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(egui::Id::unique("song-search"))
                .hint_text("Search (Ctrl+F)")
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(10, 7)),
        );

        let needle = self.search.to_lowercase();
        let rows: Vec<usize> = info.songs.iter().enumerate().filter(|(_, s)| s.title.to_lowercase().contains(&needle)).map(|(i, _)| i).collect();
        let footer = 76.0;
        let mut clicked: Option<(usize, bool)> = None;
        let mut take_off: Option<String> = None;
        if rows.is_empty() {
            ui.add_space(12.0);
            let empty = "No songs yet: drop songs or a folder on this window, or use Add songs.";
            views::quiet(ui, if info.songs.is_empty() { empty.to_string() } else { format!("No song matches \"{}\".", self.search) });
        }
        // What is left above the footer (All / Not made / None), measured after the words above, if any.
        let list_height = (ui.available_height() - footer).max(ROW);
        // show_rows adds the outer item spacing (8) to the height it is given: a row drawn ROW - 4 high plus that gap.
        egui::ScrollArea::vertical().max_height(list_height).auto_shrink([false, false]).show_rows(ui, ROW - 4.0, rows.len(), |ui, range| {
            for &i in &rows[range] {
                let song = &info.songs[i];
                let selected = self.selected.contains(&song.title);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW - 4.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, selected, &song.title));
                let what = if selected { "Click to leave it out" } else { "Click to pick it" };
                let right = match (song.video.is_some(), song.added) {
                    (true, true) => ". Right-click: play its video, or take it off the list",
                    (true, false) => ". Right-click: play its video",
                    (false, true) => ". Right-click: take it off the list",
                    (false, false) => "",
                };
                let from = if song.added { format!("\nAdded from {}", song.file) } else { String::new() };
                // The full title first: the row cuts a long one.
                let response = response.on_hover_text(format!("{}{from}\n{what} (Shift+click for a range){right}", song.title));
                if song.video.is_some() || song.added {
                    response.context_menu(|ui| {
                        if let Some(video) = &song.video {
                            if ui.button("Play").clicked() {
                                crate::win::open(video);
                            }
                            if ui.button("Show in folder").clicked() {
                                crate::win::show_in_folder(video);
                            }
                        }
                        if song.added && ui.button("Take it off the list").on_hover_text("The file stays where it is").clicked() {
                            take_off = Some(song.file.clone());
                        }
                    });
                }
                let painter = ui.painter();
                let fill = if response.is_pointer_button_down_on() {
                    PRESSED
                } else if response.hovered() {
                    HOVER
                } else if selected {
                    RAISED
                } else {
                    egui::Color32::TRANSPARENT
                };
                painter.rect_filled(rect, R_CONTROL, fill);
                if response.has_focus() {
                    painter.rect_stroke(rect, R_CONTROL, Stroke::new(1.5, VIOLET), StrokeKind::Inside);
                } else if response.hovered() {
                    painter.rect_stroke(rect, R_CONTROL, Stroke::new(1.0, theme::HAIRLINE_HOVER), StrokeKind::Inside);
                }
                // The tick box.
                let tick = Rect::from_center_size(Pos2::new(rect.left() + 16.0, rect.center().y), Vec2::splat(16.0));
                if selected {
                    painter.rect_filled(tick, 4, TEXT);
                    let (a, b, c) =
                        (tick.left_center() + Vec2::new(3.5, 0.5), tick.center_bottom() + Vec2::new(-1.5, -4.0), tick.right_top() + Vec2::new(-3.5, 4.0));
                    painter.line(vec![a, b, c], Stroke::new(2.0, theme::BG));
                } else {
                    painter.rect_stroke(tick, 4, Stroke::new(1.5, if response.hovered() { QUIET } else { HAIRLINE.gamma_multiply(1.6) }), StrokeKind::Inside);
                }
                // The cover.
                let cover = Rect::from_min_size(Pos2::new(rect.left() + 34.0, rect.center().y - 20.0), Vec2::splat(40.0));
                let waiting = !self.no_cover.contains(&song.title);
                views::picture(ui, cover, self.covers.get(&song.title).map(|p| p.as_path()), "", 6, 0.0, waiting);
                // Title and the quiet line.
                let text_left = cover.right() + 12.0;
                let max_w = rect.right() - text_left - 6.0;
                let painter = ui.painter().with_clip_rect(Rect::from_min_max(Pos2::new(text_left, rect.top()), rect.max).intersect(ui.clip_rect()));
                let body = egui::FontId::proportional(theme::BODY);
                let title = elide_in(ui, &song.title, max_w, body.clone());
                painter.text(Pos2::new(text_left, rect.center().y - 9.0), Align2::LEFT_CENTER, title, body, TEXT);
                let line = match (&song.done, &song.look) {
                    (true, Some(look)) => format!("done · {}", look.words(info)),
                    (true, None) => "done".to_string(),
                    (false, Some(look)) => format!("not made yet · keeps {}", info.look_title(&look.main)),
                    (false, None) => "not made yet".to_string(),
                };
                // Being made, or waiting in the queue with its own choices: said first, in the accent colour.
                // A song can wait more than once, a video in another style each time.
                let making = self.in_progress.as_ref().filter(|q| q.title == song.title && self.rendering());
                let waiting: Vec<&crate::model::Queued> = self.queue.iter().filter(|q| q.title == song.title).collect();
                let (line, color) = match (making, waiting.as_slice()) {
                    (Some(q), []) => (format!("being made · {}", q.look_words), theme::CYAN),
                    (Some(q), more) => (format!("being made · {} · {} more in the queue", q.look_words, more.len()), theme::CYAN),
                    (None, [q]) => (format!("in the queue · {}", q.words()), theme::CYAN),
                    (None, [_, ..]) => {
                        let looks: Vec<&str> = waiting.iter().map(|q| q.look_words.as_str()).collect();
                        (format!("in the queue {}× · {}", waiting.len(), looks.join(", ")), theme::CYAN)
                    }
                    _ => (line, QUIET),
                };
                let line = elide(ui, &line, max_w);
                painter.text(Pos2::new(text_left, rect.center().y + 10.0), Align2::LEFT_CENTER, line, theme::small(), color);
                if response.clicked() {
                    clicked = Some((i, ui.input(|inp| inp.modifiers.shift)));
                }
            }
        });
        if let Some((i, shift)) = clicked {
            self.click_song(i, shift, &rows);
        }
        if let Some(file) = take_off {
            self.take_off_list(&[file]);
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if views::button(ui, "All").on_hover_text("Pick every song shown (Ctrl+A)").clicked() {
                let info = self.info.as_ref();
                self.selected.extend(rows.iter().filter_map(|&i| info.map(|info| info.songs[i].title.clone())));
            }
            if views::button(ui, "Not made").on_hover_text("Pick the songs that have no video yet").clicked()
                && let Some(info) = &self.info
            {
                self.selected = info.songs.iter().filter(|s| !s.done).map(|s| s.title.clone()).collect();
            }
            if views::button(ui, "None").on_hover_text("Leave every song out").clicked() {
                self.selected.clear();
            }
        });
        let n = self.selected.len();
        views::quiet(ui, if n == 1 { "1 selected".to_string() } else { format!("{n} selected") });
    }

    fn click_song(&mut self, index: usize, shift: bool, shown: &[usize]) {
        let Some(info) = &self.info else { return };
        let title = info.songs[index].title.clone();
        let anchor = self.anchor.as_ref().and_then(|a| shown.iter().position(|&i| &info.songs[i].title == a));
        match (shift, anchor, shown.iter().position(|&i| i == index)) {
            (true, Some(a), Some(b)) => {
                let (lo, hi) = (a.min(b), a.max(b));
                // The range takes the state the anchor row was left in.
                let pick = self.selected.contains(&info.songs[shown[a]].title);
                for &i in &shown[lo..=hi] {
                    if pick {
                        self.selected.insert(info.songs[i].title.clone());
                    } else {
                        self.selected.remove(&info.songs[i].title);
                    }
                }
            }
            _ => {
                if !self.selected.remove(&title) {
                    self.selected.insert(title.clone());
                }
            }
        }
        self.anchor = Some(title);
    }
}

/// Cuts `text` with an ellipsis to fit `width` at the small size.
pub fn elide(ui: &egui::Ui, text: &str, width: f32) -> String {
    elide_in(ui, text, width, theme::small())
}

/// Cuts `text` with an ellipsis to fit `width` in `font`.
pub fn elide_in(ui: &egui::Ui, text: &str, width: f32, font: egui::FontId) -> String {
    let fits = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), font.clone(), TEXT).size().x) <= width;
    if fits(text) {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate: String = chars.iter().collect::<String>() + "…";
        if fits(&candidate) {
            return candidate;
        }
    }
    String::new()
}

/// The kinds of song file the engine reads (stviz/__main__.py EXTS).
const SONG_TYPES: [&str; 5] = ["flac", "m4a", "mp3", "mp4", "wav"];

impl App {
    /// Files and folders dropped on the window (on any view).
    pub fn take_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() {
            self.add_dropped(dropped);
        }
    }

    /// Songs dropped on the window, and the songs in dropped folders (not in their subfolders), join the list: the
    /// setting "added_songs", read where they are and never written to. They become the selection, ready to be set
    /// up and queued. A song in the list already is selected too; the status line says what happened.
    pub fn add_dropped(&mut self, paths: Vec<PathBuf>) {
        let Some(info) = self.info.as_ref() else {
            self.notice = Some(("Wait for the engine, then drop them again.".into(), Instant::now()));
            return;
        };
        let mut files = Vec::new();
        for path in paths {
            if path.is_dir() {
                let mut inside: Vec<PathBuf> = std::fs::read_dir(&path).map_or(Vec::new(), |d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect());
                inside.sort();
                files.extend(inside);
            } else {
                files.push(path);
            }
        }
        let is_song = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| SONG_TYPES.contains(&e.to_lowercase().as_str()));
        let lower = |p: &Path| p.to_string_lossy().to_lowercase();
        let videos = lower(Path::new(&info.output_dir));
        let mut list: Vec<String> = self
            .settings
            .get("added_songs")
            .and_then(Value::as_array)
            .map_or(Vec::new(), |a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
        let (mut added, mut listed, mut not_songs, mut in_videos) = (0, 0, 0, 0);
        let mut select = Vec::new();
        for file in files {
            let title = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if !is_song(&file) {
                not_songs += 1;
            } else if lower(&file).starts_with(&videos) {
                in_videos += 1; // its video would be written over it
            } else if let Some(song) = info.songs.iter().find(|s| s.title.to_lowercase() == title.to_lowercase()) {
                listed += 1;
                select.push(song.title.clone());
            } else {
                added += 1;
                list.push(file.display().to_string());
                select.push(title);
            }
        }
        let mut words = Vec::new();
        match added {
            0 => {}
            1 => words.push("1 song added".to_string()),
            n => words.push(format!("{n} songs added")),
        }
        if listed > 0 {
            words.push(format!("{listed} in the list already"));
        }
        if not_songs > 0 {
            words.push(format!("{not_songs} not a song ({})", SONG_TYPES.map(|t| format!(".{t}")).join(" ")));
        }
        if in_videos > 0 {
            words.push(format!("{in_videos} left out: in the videos folder"));
        }
        if words.is_empty() {
            words.push("No songs in what was dropped".into());
        }
        self.notice = Some((words.join(" · "), Instant::now()));
        if added > 0 {
            self.set_setting(&["added_songs"], json!(list));
            self.save_settings_now();
            self.select_when_listed = select; // once the engine lists them
        } else if !select.is_empty() {
            self.still_song = select.first().cloned();
            self.selected = select.into_iter().collect();
        }
    }

    /// Clear: an empty list (no songs folder, no added songs) and an empty queue. Only settings change; no file does,
    /// but what a stopped render left goes with the song it was of.
    pub fn clear_list(&mut self) {
        self.set_setting(&["songs_dir"], json!(""));
        self.set_setting(&["added_songs"], json!([]));
        self.save_settings_now();
        self.queue.drain(..).for_each(|song| song.forget());
        self.selected.clear();
        self.notice = Some(("The list is empty: drop songs or a folder on the window, or click Add songs…".into(), Instant::now()));
    }

    /// Takes added songs off the list (the files stay) and out of the queue.
    pub fn take_off_list(&mut self, files: &[String]) {
        let mut list: Vec<String> = self
            .settings
            .get("added_songs")
            .and_then(Value::as_array)
            .map_or(Vec::new(), |a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b) || Path::new(a) == Path::new(b);
        list.retain(|kept| !files.iter().any(|f| same(kept, f)));
        if let Some(info) = &self.info {
            let titles: Vec<String> = info.songs.iter().filter(|s| files.iter().any(|f| same(&s.file, f))).map(|s| s.title.clone()).collect();
            self.queue.extract_if(.., |q| titles.contains(&q.title)).for_each(|song| song.forget());
            self.selected.retain(|t| !titles.contains(t));
        }
        self.set_setting(&["added_songs"], json!(list));
        self.save_settings_now();
    }
}

/// While files are dragged over the window: a veil and what a drop does.
pub fn drop_overlay(ctx: &egui::Context) {
    if ctx.input(|i| i.raw.hovered_files.is_empty()) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop-veil")));
    let screen = ctx.content_rect();
    painter.rect_filled(screen, 0, theme::BG.gamma_multiply(0.85));
    let card = Rect::from_center_size(screen.center(), Vec2::new(520.0, 150.0));
    painter.rect(card, theme::R_PANEL, theme::PANEL, Stroke::new(2.0, theme::CYAN), StrokeKind::Inside);
    painter.text(card.center() - Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Drop songs or a folder to add them", theme::semibold(20.0), TEXT);
    painter.text(
        card.center() + Vec2::new(0.0, 20.0),
        Align2::CENTER_CENTER,
        "They join the Songs list and are only read where they are.",
        theme::small(),
        QUIET,
    );
}
