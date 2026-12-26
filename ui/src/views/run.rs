//! Render: the quality and the videos folder, a summary in words, what to do with songs already made, Add to the
//! queue and Render; the queue, each song with what was chosen for it; while it runs, the song in progress and the
//! finished ones, newest first.

use eframe::egui::{self, Color32, RichText};
use serde_json::json;

use crate::model::{Run, clock, duration_words, part_seconds, size_words};
use crate::theme::{self, CAUTION, ERROR, TEXT};
use crate::views::{self, drops::player_clock};
use crate::{App, LookMode, Redo, win};

/// Seconds: a part of a song that is made again is at least this long.
const SHORTEST: f64 = 0.5;

/// "1:10.0 to 1:20.0 again".
fn part_words([from, to]: [f64; 2]) -> String {
    format!("{} to {} again", player_clock(from), player_clock(to))
}

/// "1:25.5", "85.5" or "1:01:25" in seconds.
pub fn parse_clock(text: &str) -> Option<f64> {
    let parts = text.trim().split(':').map(|part| part.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0));
    parts.collect::<Option<Vec<f64>>>().filter(|parts| parts.len() <= 3).map(|parts| parts.iter().fold(0.0, |sum, x| sum * 60.0 + x))
}

impl App {
    /// The column keeps the same rows whether a render runs or not (the settings, two lines of summary, the "already
    /// made" choice, the buttons), so nothing jumps when one starts or ends. Songs can be added to the queue while it
    /// runs: each keeps what was chosen for it when it was added. `window`: the parent of the folder dialog.
    pub fn render_panel(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let Some(info) = self.info.clone() else { return };
        theme::column_label(ui, "RENDER");
        let rendering = self.rendering();
        self.render_settings(ui, &info, window, !self.installing, !rendering && !self.installing);
        ui.add_space(14.0);

        // The quality just picked, before the engine has answered with it.
        let quality = self.get_str(&["video", "quality"], &info.quality);
        let chosen: Vec<&crate::model::Song> = info.songs.iter().filter(|s| self.selected.contains(&s.title)).collect();
        let made = chosen.iter().filter(|s| s.done).count();
        let redo = self.redo_in_force();
        let to_make: Vec<String> = chosen.iter().filter(|s| !s.done || redo != Redo::Skip).map(|s| s.title.clone()).collect();
        let part = (redo == Redo::Part).then_some(self.again);
        let n = to_make.len();
        let songs = |n: usize| if n == 1 { "1 song".to_string() } else { format!("{n} songs") };
        let title = |text: String| RichText::new(text).font(theme::semibold(16.0)).color(TEXT);
        // What a list of songs takes, each at its own quality.
        let length = |song: &str| info.songs.iter().find(|s| s.title == song).map_or(180.0, |s| s.seconds);
        // Each song, its quality and the seconds of it that are to be drawn.
        let estimate = |list: &[(&str, &str, f64)]| {
            let (mut time, mut need) = (0.0, 0.0);
            for (song, quality, drawn) in list {
                let est = info.estimate.get(*quality).copied().unwrap_or_default();
                time += drawn * est.render_x + 15.0;
                need += length(song) * est.mb_per_s;
            }
            (time, need)
        };
        match self.run.as_ref().filter(|_| rendering) {
            Some(run) => {
                let (at, of) = self.place_in_run(run);
                ui.label(title(format!("Making {at} of {of}")));
                views::quiet(
                    ui,
                    if self.queue.is_empty() { "Add songs as you go: they are made after this one." } else { "Add more as you go: they are made in turn." },
                );
            }
            None => {
                let list: Vec<(&str, &str, f64)> = if self.queue.is_empty() {
                    to_make.iter().map(|t| (t.as_str(), quality.as_str(), part.map_or(length(t), part_seconds))).collect()
                } else {
                    self.queue.iter().map(|q| (q.title.as_str(), q.quality.as_str(), q.seconds(length(&q.title)))).collect()
                };
                if list.is_empty() {
                    ui.label(title("Nothing to make".into()));
                    views::quiet(ui, if chosen.is_empty() { "Pick songs on the left." } else { "Every song selected is made already." });
                } else {
                    let words = match part {
                        _ if !self.queue.is_empty() => format!("Queue: {}", songs(list.len())),
                        Some(part) => part_words(part),
                        None => format!("{}, {quality} quality", songs(n)),
                    };
                    ui.label(title(words));
                    let (time, need) = estimate(&list);
                    views::quiet(ui, format!("about {}, {}", size_words(need), duration_words(time)));
                    if info.free_bytes > 0.0 && need * 1_048_576.0 > info.free_bytes {
                        ui.label(
                            RichText::new(format!("Only {} free on that drive: not all of them will fit.", size_words(info.free_bytes / 1_048_576.0)))
                                .font(theme::small())
                                .color(CAUTION),
                        );
                    }
                }
            }
        }

        ui.add_space(8.0);
        self.redo_row(ui, made, redo, true);
        if redo == Redo::Part {
            self.part_row(ui, chosen[0].seconds);
        }
        ui.add_space(8.0);
        let can_add = n > 0 && self.engine.is_some() && !self.installing;
        // A song in the queue already can take the choices made now in place of its own, or wait in it a second time
        // with them: another video of it, in another style.
        let queued = to_make.iter().filter(|t| self.queue.iter().any(|q| &q.title == *t)).count();
        let wide = |label: &str, width: f32| egui::Button::new(RichText::new(label).color(TEXT)).min_size(egui::Vec2::new(width, 32.0));
        if queued == 0 {
            let label = if n > 1 { format!("Add {n} songs to the queue") } else { "Add to the queue".to_string() };
            let add = ui.add_enabled(can_add, wide(&label, ui.available_width()));
            if add
                .on_hover_text("Each song keeps the look, quality and settings chosen now (its drops are its own) and leaves the selection: pick the next song, change what it needs and add it.")
                .on_disabled_hover_text("Pick songs that need a video first")
                .clicked()
                && can_add
            {
                self.add_to_queue(&info, &to_make, false);
            }
        } else {
            let (update_tip, again_tip) = if n == 1 {
                (
                    "The song waiting in the queue takes the look, quality and settings chosen now".to_string(),
                    "It waits in the queue a second time, with the look chosen now: another video of it, beside the first, its look in its name (\"Song (Opal).mp4\")".to_string(),
                )
            } else {
                let others = if queued < n { format!("; the other {} are added", n - queued) } else { String::new() };
                (
                    format!("The {queued} waiting in the queue take the look, quality and settings chosen now{others}"),
                    format!(
                        "All {n} go in the queue with the look chosen now; the {queued} waiting in it already are made a second time, beside the first video, the look in its name"
                    ),
                )
            };
            ui.horizontal(|ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                if ui.add_enabled(can_add, wide("Update in queue", half)).on_hover_text(update_tip).clicked() && can_add {
                    self.add_to_queue(&info, &to_make, true);
                }
                if ui.add_enabled(can_add, wide("Add another", half)).on_hover_text(again_tip).clicked() && can_add {
                    self.add_to_queue(&info, &to_make, false);
                }
            });
        }
        ui.add_space(8.0);
        if !rendering {
            let can = (n > 0 || !self.queue.is_empty()) && self.engine.is_some() && !self.installing;
            let words = if self.queue.is_empty() { "Render" } else { "Render the queue" };
            let response = views::primary_button(ui, words, can, false);
            let response = if can {
                response.on_hover_text(if self.queue.is_empty() { "Make the songs selected now" } else { "Make the songs in the queue, in turn" })
            } else if self.installing {
                response.on_hover_text("An update is being installed")
            } else {
                response.on_hover_text("Pick songs that need a video first")
            };
            if response.clicked() && can {
                if self.queue.is_empty() {
                    self.add_to_queue(&info, &to_make, false);
                }
                self.start_render(&info);
            }
        } else {
            let label = if self.stop_asked { "Stop the render?" } else { "Stop" };
            if views::primary_button(ui, label, true, true)
                .on_hover_text("Stop after asking once; the song in progress waits at the front of the queue, and goes on from there")
                .clicked()
            {
                // The second click of a double-click is not the answer to the question it raised.
                let considered = self.stop_asked_at.is_some_and(|at| at.elapsed() > std::time::Duration::from_millis(500));
                if self.stop_asked && !considered {
                } else if self.stop_asked {
                    self.stop_run();
                    self.stop_asked = false;
                } else {
                    self.stop_asked = true;
                    self.stop_asked_at = Some(std::time::Instant::now());
                }
            }
            if self.stop_asked && views::button(ui, "Keep going").clicked() {
                self.stop_asked = false;
            }
        }

        ui.add_space(12.0);
        // The song being made first, then what is next, then how the run ended and the songs finished: they scroll
        // together in what is left of the column, so a long queue never runs out of the card.
        egui::ScrollArea::vertical().id_salt("render-lower").auto_shrink([false, false]).show(ui, |ui| self.render_lower(ui));
    }

    fn render_lower(&mut self, ui: &mut egui::Ui) {
        if let Some(run) = self.run.as_ref().filter(|r| !r.ended) {
            self.current_song(ui, run);
        }
        self.queue_list(ui);
        let mut troubled = false;
        // How it ended goes above the list of finished songs, which takes the rest of the column.
        if let Some(run) = self.run.as_ref().filter(|r| r.ended) {
            let words = match (run.stopped, run.error.is_some(), run.rendered, run.failed) {
                (true, _, r, _) => format!("Stopped. {r} made."),
                (false, true, r, _) => format!("Ended with an error. {r} made."),
                (false, false, 1, 0) => format!("Done. 1 video in {}", run.output_dir),
                (false, false, r, 0) => format!("Done. {r} videos in {}", run.output_dir),
                (false, false, r, f) => format!("Done. {r} made, {f} failed."),
            };
            ui.horizontal_wrapped(|ui| {
                views::quiet(ui, words);
            });
            // Every video's flashes are counted, not limited: over 3 a second is worth a line under a video that others watch.
            let flashy = run.finished.iter().filter(|f| f.path.is_some() && f.flash_over_s > 0.0).count();
            if flashy > 0 {
                let words = if flashy == 1 { "1 video flashes".to_string() } else { format!("{flashy} videos flash") };
                let words =
                    format!("{words} more than 3 times a second. That can set off seizures in some viewers, so you may want to say so in the description.");
                ui.add(egui::Label::new(RichText::new(words).font(theme::small()).color(theme::QUIET)).wrap());
            }
            if let Some(error) = &run.error {
                ui.label(RichText::new(error).font(theme::small()).color(ERROR));
            }
            // Open folder is at the top of the column, beside where the videos go.
            troubled = run.error.is_some() || run.failed > 0;
            if !troubled {
                ui.add_space(8.0);
            }
        }
        // Something went wrong: the log, and the report to send.
        if troubled {
            ui.horizontal(|ui| {
                if views::button(ui, "Open log").on_hover_text("The engine's own account of what went wrong").clicked() {
                    win::open(&crate::cache::data_dir().join("engine.log").to_string_lossy());
                }
                self.report_button(ui);
            });
            ui.add_space(8.0);
        }
        if let Some(run) = self.run.as_ref() {
            self.finished_list(ui, run);
        }
    }

    /// The songs waiting, in the order they are made, each with what was chosen for it. × takes one out.
    fn queue_list(&mut self, ui: &mut egui::Ui) {
        if self.queue.is_empty() {
            return;
        }
        let mut clear = false;
        ui.horizontal(|ui| {
            views::quiet(ui, if self.rendering() { "Next" } else { "In the queue" });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Two steps: each song's choices go with it.
                let asked_id = egui::Id::unique("clear-queue-asked");
                let asked = ui.ctx().data(|d| d.get_temp::<bool>(asked_id)).unwrap_or(false);
                let label = if asked { "Clear the queue?" } else { "Clear…" };
                let response = views::button(ui, label).on_hover_text("Take every song out of the queue");
                if response.clicked() {
                    clear = asked;
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, !asked));
                } else if asked && response.clicked_elsewhere() {
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, false));
                }
            });
        });
        if clear {
            self.queue.drain(..).for_each(|item| item.forget());
            return;
        }
        let mut remove = None;
        for (i, item) in self.queue.iter().enumerate() {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(&item.title).color(TEXT)).truncate()).on_hover_text(&item.title);
                        let made = self.info.as_ref().is_some_and(|i| i.songs.iter().any(|s| s.title == item.title && s.done));
                        let again = if (made || self.second_video(&item.title, i)) && item.redo != Redo::Skip { " · a new video beside its own" } else { "" };
                        let detail = format!("{}{again}", item.words());
                        ui.add(egui::Label::new(RichText::new(&detail).font(theme::small()).color(theme::QUIET)).truncate()).on_hover_text(&detail);
                        if let Some(why) = self.footage_failed.get(&item.title).filter(|_| item.may_show_footage()) {
                            let line = RichText::new("Its footage was not saved").font(theme::small()).color(theme::CAUTION);
                            ui.add(egui::Label::new(line).truncate()).on_hover_text(why);
                        }
                    });
                },
                |ui| {
                    let tip = if item.left.is_some() { "Take it out of the queue. What was made of it so far goes" } else { "Take it out of the queue" };
                    if views::button(ui, "×").on_hover_text(tip).clicked() {
                        remove = Some(i);
                    }
                },
            );
            ui.add_space(2.0);
        }
        if let Some(i) = remove {
            self.queue.remove(i).forget();
        }
        ui.add_space(10.0);
    }

    /// Puts songs in the queue with the look, "already made" choice, quality and settings chosen now. `update`: a song
    /// in it already takes the new choices in place of its own (the last one added, when it waits more than once);
    /// else it waits in it once more, for another video of it.
    pub fn add_to_queue(&mut self, info: &crate::model::Info, titles: &[String], update: bool) {
        let redo = self.redo_in_force();
        let part = (redo == Redo::Part).then_some(self.again);
        let set = match self.mode {
            _ if part.is_some() => None, // its video's own look
            LookMode::Fits | LookMode::Default => None,
            LookMode::Pick => Some(self.pick_set()),
            LookMode::Sets => match self.set_shown(info) {
                Some((set, _)) => Some(set),
                None => return,
            },
            LookMode::Story if self.story.is_known(info) => Some(self.story.clone()),
            LookMode::Story => return,
        };
        let look = match &set {
            Some(set) => set.look.clone(),
            None if self.mode == LookMode::Fits => "random".to_string(),
            None => "default".to_string(),
        };
        let name = |id: &str| info.visuals.iter().find(|v| v.id == id).map_or(id.to_string(), |v| v.title.clone());
        let quality = self.get_str(&["video", "quality"], &info.quality);
        let mut settings = self.settings.clone();
        if let Some(map) = settings.as_object_mut() {
            // Where songs come from and videos go is the app's, not the song's.
            for key in ["songs_dir", "output_dir", "added_songs"] {
                map.remove(key);
            }
        }
        // A set's rings, for the songs made with it only.
        for (look, ring) in set.iter().flat_map(|s| s.looks()).filter_map(|(look, ring)| Some((look, ring?))) {
            settings["look"]["rings"][look] = json!(ring);
        }
        let default = self.default_look(info);
        for title in titles {
            let song = info.songs.iter().find(|s| &s.title == title);
            let at = if update { self.queue.iter().rposition(|q| &q.title == title) } else { None };
            // Another video of a song made before it in this queue: made beside that one, with its look picked again.
            // "Skip" would find the first one's video and make nothing, "same look" would make the first one again.
            // A part is of its newest video, whichever that is by then.
            let redo = if part.is_none() && self.second_video(title, at.unwrap_or(self.queue.len())) { Redo::New } else { redo };
            let look_words = match self.mode {
                _ if part.is_some() => part.map(part_words).unwrap_or_default(),
                // A saved look is kept unless a made song is made again with a new one.
                LookMode::Fits => match song.and_then(|s| s.look.as_ref().map(|l| (s.done, l))) {
                    Some((done, l)) if !(done && redo == Redo::New) => format!("keeps {}", l.words(info)),
                    _ => "fits its mood".to_string(),
                },
                LookMode::Default => format!("{} (default)", name(&default)),
                LookMode::Pick | LookMode::Sets | LookMode::Story => {
                    let set = set.clone().unwrap_or_default();
                    // The ring chosen for it in the Look column, if any (else the one that suits the song).
                    let ring = settings.pointer(&format!("/look/rings/{}", set.look)).and_then(serde_json::Value::as_str).map(str::to_string);
                    let words = crate::sets::Set { ring, ..set.clone() }.words(info);
                    if set.name.is_empty() { words } else { format!("{}: {words}", set.name) }
                }
            };
            let colors = set.as_ref().filter(|s| s.colors.is_some()).and_then(|s| s.colors_over(song.and_then(|s| s.colors.as_ref())));
            let item = crate::model::Queued {
                title: title.clone(),
                look: look.clone(),
                look_words,
                redo,
                quality: quality.clone(),
                settings: settings.clone(),
                drop_look: set.as_ref().and_then(|s| s.drop.clone()),
                parts: set.as_ref().map(|s| s.parts.clone()).unwrap_or_default(),
                colors,
                part,
                left: None,
            };
            match at {
                // Chosen as it was: it still goes on from where it was stopped.
                Some(i) if self.queue[i].job() == item.job() => {}
                Some(i) => std::mem::replace(&mut self.queue[i], item).forget(),
                None => self.queue.push(item),
            }
            // Out of the selection: a click on the next song picks only that one, and this one keeps its choices.
            self.selected.remove(title);
        }
    }

    /// The song is made before place `at` of the queue: being made now, or waiting ahead of it.
    fn second_video(&self, title: &str, at: usize) -> bool {
        self.in_progress.as_ref().is_some_and(|q| q.title == title) || self.queue[..at.min(self.queue.len())].iter().any(|q| q.title == title)
    }

    /// The settings a render is usually started with: the quality and where the videos go. The rest is in Settings.
    /// The quality can be changed during a render (it goes with the songs added after); the folder cannot.
    fn render_settings(&mut self, ui: &mut egui::Ui, info: &crate::model::Info, window: Option<&eframe::Frame>, quality_on: bool, folder_on: bool) {
        let mut qualities: Vec<(&String, &crate::model::Quality)> = info.qualities.iter().collect();
        qualities.sort_by_key(|(_, q)| (q.width as u64 * q.height as u64 * q.fps as u64, q.samples));
        let labels: Vec<(String, String)> = qualities
            .iter()
            .map(|(name, q)| {
                let mut chars = name.chars();
                // "4k" reads as people write it: 4K.
                let label = if name.starts_with(|c: char| c.is_ascii_digit()) {
                    name.to_uppercase()
                } else {
                    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
                };
                let smooth = if q.samples > 1 { format!(", {}× smoothing", q.samples) } else { String::new() };
                (label, format!("{} × {}, {} fps{smooth}", q.width, q.height, q.fps))
            })
            .collect();
        let current = self.get_str(&["video", "quality"], &info.quality);
        let mut index = qualities.iter().position(|(name, _)| **name == current).unwrap_or(usize::MAX);
        let options: Vec<(usize, &str, &str)> = labels.iter().enumerate().map(|(i, (label, tip))| (i, label.as_str(), tip.as_str())).collect();
        views::quiet(ui, "Quality");
        if views::segmented(ui, &mut index, &options, quality_on)
            && let Some((name, _)) = qualities.get(index)
        {
            self.set_setting(&["video", "quality"], json!(name));
        }
        ui.add_space(8.0);
        let folder = info.output_dir.clone();
        // Open folder is here, beside where the videos go, always (not only after a render).
        ui.horizontal(|ui| {
            views::quiet(ui, "Videos go to");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if views::bright_button(ui, "Open folder").on_hover_text("Open the folder the videos are in").clicked() {
                    let _ = std::fs::create_dir_all(&folder); // not made before the first video
                    win::open(&folder);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let change = ui
                    .add_enabled_ui(folder_on, |ui| {
                        views::button(ui, "Change…").on_hover_text("Pick the folder the videos are made in").on_disabled_hover_text("After the render")
                    })
                    .inner;
                if change.clicked()
                    && let Some(picked) = views::dialog(window).set_directory(&folder).pick_folder()
                {
                    self.set_setting(&["output_dir"], json!(picked.display().to_string()));
                }
                // The rest of the row, from the left: a short path starts at the edge, a long one is cut.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(&folder).color(TEXT)).truncate()).on_hover_text(&folder);
                });
            });
        });
    }

    /// What to do with songs that have a video already: one row that is always there (greyed when there are none).
    fn redo_row(&mut self, ui: &mut egui::Ui, made: usize, redo: Redo, enabled: bool) {
        let words = |r: Redo| match r {
            Redo::Skip => "Skip them",
            Redo::New => "Make again, new look",
            Redo::Keep => "Make again, same look",
            Redo::Part => "Make a part again",
        };
        let one = self.one_made();
        ui.horizontal(|ui| {
            ui.label(RichText::new(if made > 0 { format!("Already made: {made}") } else { "Already made: none".into() }).color(TEXT));
            ui.add_enabled_ui(enabled && made > 0, |ui| {
                // What is shown is what will be done; the choice itself is kept for "Fits each song".
                let mut shown = redo;
                // Cut to the room left: "Make again, same look" is wider than that, and a row wider than the column
                // pushed the Look column over it.
                let list = egui::ComboBox::from_id_salt("redo").selected_text(words(redo)).width(ui.available_width()).truncate().show_ui(ui, |ui| {
                    ui.selectable_value(&mut shown, Redo::Skip, words(Redo::Skip)).on_hover_text("Leave them as they are");
                    ui.selectable_value(&mut shown, Redo::New, words(Redo::New)).on_hover_text("Make each a new video with a look picked again. It goes beside its video, the look in its name: \"Song (Opal).mp4\"");
                    ui.add_enabled_ui(self.mode == LookMode::Fits, |ui| {
                        ui.selectable_value(&mut shown, Redo::Keep, words(Redo::Keep))
                            .on_hover_text("Make each a new video with the world, ring and seed it has, on today's engine. It goes beside its video, the look in its name")
                            .on_disabled_hover_text("Only with \"Fits each song\": another look was asked for");
                    });
                    ui.add_enabled_ui(one, |ui| {
                        ui.selectable_value(&mut shown, Redo::Part, words(Redo::Part))
                            .on_hover_text("Make some seconds of its newest video again, with the look that video has and the drops, lyrics and settings of now. The rest is not drawn again, so it takes a minute or two. It becomes a new video beside the first")
                            .on_disabled_hover_text("Select one song that has a video");
                    });
                });
                let named = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Already made");
                list.response.widget_info(|| egui::WidgetInfo { current_text_value: Some(words(redo).into()), ..named.clone() });
                if shown != redo {
                    self.redo = shown;
                }
            });
        });
    }

    /// Which part of the song is made again, from and to.
    fn part_row(&mut self, ui: &mut egui::Ui, seconds: f64) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut time = |label: &str, t: &mut f64, range: std::ops::RangeInclusive<f64>| {
                views::quiet(ui, label);
                let time = egui::DragValue::new(t)
                    .speed(0.1)
                    .range(range)
                    .update_while_editing(false) // typing 1:25 does not go to 1 and 12 first
                    .custom_formatter(|t, _| player_clock(t))
                    .custom_parser(parse_clock);
                let response = ui.add(time);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, label));
                response.on_hover_text("Minutes and seconds of the song, as the player's clock shows them: drag, or click and type");
            };
            let [from, to] = &mut self.again;
            let long = (*to - *from).max(SHORTEST);
            let last = (seconds - SHORTEST).max(0.0);
            time("From", from, 0.0..=last);
            // Moved past its end, it takes the end along.
            if *to < *from + SHORTEST {
                *to = *from + long;
            }
            time("to", to, *from + SHORTEST..=seconds.max(SHORTEST));
        });
    }

    /// One song is selected, and it has a video.
    fn one_made(&self) -> bool {
        let made = |title: &String| self.info.as_ref().is_some_and(|info| info.songs.iter().any(|s| &s.title == title && s.done));
        self.selected.len() == 1 && self.selected.iter().all(made)
    }

    /// "Same look" only goes with "Fits each song" (the engine refuses a look with keep), a part with one song.
    fn redo_in_force(&self) -> Redo {
        match self.redo {
            Redo::Keep if self.mode != LookMode::Fits => Redo::New,
            Redo::Part if !self.one_made() => Redo::Skip,
            redo => redo,
        }
    }

    /// Starts making the queue, a song at a time.
    pub fn start_render(&mut self, info: &crate::model::Info) {
        // Whoever presses Render after a run that stopped at a song wants that one all the same. Of the others nobody was told, so
        // they still stop it, each in its turn.
        let told = self.run.take().and_then(|run| run.refused);
        if let Some(song) = told.filter(|song| self.queue.first().is_some_and(|next| next.title == *song)) {
            self.footage_failed.remove(&song);
        }
        self.run = Some(Run {
            id: 0,
            quality: info.quality.clone(),
            output_dir: info.output_dir.clone(),
            current: None,
            finished: Vec::new(),
            rendered: 0,
            failed: 0,
            ended: false,
            waits: false,
            refused: None,
            job_done: false,
            stopped: false,
            error: None,
            lengths: info.songs.iter().map(|s| (s.title.clone(), s.seconds)).collect(),
            video_fps: 60.0,
        });
        // Nothing could start (every song in it is gone): the run ends at once and says why for each.
        if !self.start_next()
            && let Some(run) = self.run.as_mut()
        {
            run.ended = true;
        }
    }

    /// Stops the render at once. The run ends when its engine has, and one that only waits has none.
    pub fn stop_run(&mut self) {
        if let Some(run) = self.run.as_mut() {
            run.stopped = true;
        }
        if let Some(engine) = &self.engine {
            engine.stop();
        }
        if self.run.as_ref().is_some_and(|run| run.waits) {
            self.end_run();
        }
    }

    /// The run is over: the queue is empty, or it was stopped or broke.
    pub fn end_run(&mut self) {
        if let Some(run) = self.run.as_mut() {
            (run.ended, run.waits) = (true, false);
        }
        crate::report::note("open"); // no render now: a later end is not "rendering"
        self.noted.clear();
        self.stop_asked = false;
        // Pictures that failed or were not asked for meanwhile are asked for again.
        self.failed.clear();
        self.absent.clear();
        self.refresh();
    }

    /// A run that waits for a song's footage goes on once that is saved, or the song is out of the queue.
    pub fn go_on_when_saved(&mut self) {
        let waits = self.run.as_ref().is_some_and(|run| run.waits && !run.ended);
        if waits && !self.next_is_saving() && !self.start_next() {
            self.end_run();
        }
    }

    /// The footage of the song that is made next is being saved.
    fn next_is_saving(&self) -> bool {
        self.queue.first().is_some_and(|next| next.may_show_footage() && self.footage_saving.contains(&next.title))
    }

    /// The next song of the queue, as its own engine job with its own choices. False when the queue is empty. One whose footage is
    /// being saved starts when that is done (`go_on_when_saved`). One whose footage could not be saved does not, however long ago that
    /// was: a video of it would show what somebody has taken away. It stays first in the queue, and the run ends.
    pub fn start_next(&mut self) -> bool {
        if self.queue.is_empty() || self.engine.is_none() {
            return false;
        }
        // A change made a moment ago goes out first (the next song's drops too); the engine starts once it is written.
        self.send_saves();
        let waits = self.next_is_saving();
        if let Some(run) = self.run.as_mut() {
            run.waits = waits;
        }
        if waits {
            crate::report::note("open");
            self.noted.clear();
            return true;
        }
        let failed = self.queue.first().filter(|next| next.may_show_footage()).and_then(|next| self.footage_failed.get_key_value(&next.title));
        if let Some((song, why)) = failed {
            let error = format!(
                "\"{song}\" was not started, because its footage could not be saved: {why} Choose it again, or press Render to make it with the footage it had before."
            );
            if let Some(run) = self.run.as_mut() {
                (run.error, run.refused) = (Some(error), Some(song.clone()));
            }
            return false;
        }
        let mut item = self.queue.remove(0);
        // A song kept in the queue across a restart or an update may be gone, or its look: it is listed as not made
        // and the next one starts (one song must not stop the whole queue).
        let why = self.info.as_ref().and_then(|info| {
            if !info.songs.iter().any(|s| s.title == item.title) {
                Some("Not in the list any more: gone from its folder, or taken off the list.".to_string())
            } else if [Some(&item.look), item.drop_look.as_ref()]
                .into_iter()
                .flatten()
                .chain(item.parts.values())
                .any(|look| !matches!(look.as_str(), "random" | "default") && !info.visuals.iter().any(|v| &v.id == look))
            {
                Some(format!("Its look ({}) is not in this version of WaveForm: add it again with another.", item.look_words))
            } else {
                None
            }
        });
        if let Some(message) = why {
            if let Some(run) = self.run.as_mut() {
                run.finished.push(crate::model::Finished {
                    title: item.title,
                    path: None,
                    seconds: 0.0,
                    flash: 0.0,
                    flash_over_s: 0.0,
                    message: Some(message),
                    note: None,
                });
                run.failed += 1;
            }
            return self.start_next();
        }
        // Only the settings this version knows (one a later version let go would make the engine refuse the job).
        keep_known(&mut item.settings, &self.settings);
        self.runs += 1;
        if let Some(engine) = &self.engine {
            engine.render(self.runs, item.job());
        }
        let fps = self.info.as_ref().and_then(|i| i.qualities.get(&item.quality)).map_or(60.0, |q| q.fps as f64);
        if let Some(run) = self.run.as_mut() {
            (run.id, run.job_done, run.current, run.video_fps) = (self.runs, false, None, fps);
        }
        self.in_progress = Some(item);
        true
    }

    /// Which song of the run is being made, and of how many (the ones made, this one and the queue).
    pub fn place_in_run(&self, run: &Run) -> (usize, usize) {
        let at = run.finished.len() + 1;
        (at, (run.finished.len() + usize::from(self.in_progress.is_some()) + self.queue.len()).max(at))
    }

    /// The song being made: its look, how far it is, the time left.
    fn current_song(&self, ui: &mut egui::Ui, run: &Run) {
        if let Some(next) = self.queue.first().filter(|_| run.waits) {
            ui.add(egui::Label::new(RichText::new(&next.title).font(theme::semibold(15.0)).color(TEXT)).truncate());
            views::quiet(ui, "Its footage is being saved. It starts after that.");
            ui.add_space(10.0);
        }
        if let Some(current) = &run.current {
            ui.add(egui::Label::new(RichText::new(&current.title).font(theme::semibold(15.0)).color(TEXT)).truncate());
            match &current.look {
                None => {
                    views::quiet(ui, "Listening to the song");
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
                    views::placeholder(ui, rect, "", 4);
                }
                Some(_) if current.lyrics.is_some() => {
                    let frac = current.lyrics.unwrap_or(0.0) as f32;
                    views::quiet(ui, format!("Timing the lyrics to the singing · {:.0} %", frac * 100.0));
                    ui.allocate_ui(egui::Vec2::new(ui.available_width(), 12.0), |ui| views::progress_bar(ui, frac));
                }
                Some(text) => {
                    // "ocean + ring spikes | colors from the cover | seed ..." -> "Ocean, spikes ring".
                    let first = text.split(" | ").next().unwrap_or(text);
                    let (id, ring) = first.split_once(" + ring ").unwrap_or((first, "none"));
                    // "ocean -> voltage on drops"
                    let (id, drop) = id.split_once(" -> ").map_or((id, None), |(id, drop)| (id, drop.strip_suffix(" on drops")));
                    let look =
                        crate::model::SavedLook { main: id.to_string(), drop: drop.map(str::to_string), circle: Some(ring.to_string()), ..Default::default() };
                    let short = self.info.as_ref().map_or(id.to_string(), |i| look.words(i));
                    let part = self.in_progress.as_ref().filter(|item| item.part.is_some());
                    views::quiet(ui, part.map_or(short.clone(), |item| format!("{short} · {}", item.look_words))).on_hover_text(text);
                    let target = if current.frames > 0.0 { (current.frame / current.frames) as f32 } else { 0.0 };
                    let shown = ui.ctx().animate_value_with_time(egui::Id::unique(("bar", current.index)), target, 0.4);
                    ui.horizontal(|ui| {
                        ui.set_width(ui.available_width());
                        let pct = format!("{:>3.0} %", shown * 100.0);
                        let w = ui.available_width() - 48.0;
                        ui.allocate_ui(egui::Vec2::new(w, 12.0), |ui| views::progress_bar(ui, shown));
                        ui.label(RichText::new(pct).font(theme::small()).color(TEXT));
                    });
                    match run.time_left(&self.queue) {
                        Some((song, all)) if !self.queue.is_empty() => {
                            views::quiet(ui, format!("{:.0} fps · {} left · all: {}", current.fps, clock(song), clock(all)))
                        }
                        Some((song, _)) => views::quiet(ui, format!("{:.0} fps · {} left", current.fps, clock(song))),
                        None => views::quiet(ui, "Starting the picture"),
                    };
                }
            }
            let (at, of) = self.place_in_run(run);
            views::quiet(ui, format!("Song {at} of {of}"));
            // Nothing from the engine for minutes (a frame is seconds at most; listening to a song well under a minute):
            // it may hang in the graphics driver. Say so, rather than show a bar that never moves.
            let quiet_for = current.at.elapsed().as_secs();
            if quiet_for > 180 {
                ui.label(
                    RichText::new(format!(
                        "No word from the engine for {} min: it may have stopped. Stop the render, then Save a report in Settings.",
                        quiet_for / 60
                    ))
                    .font(theme::small())
                    .color(CAUTION),
                );
            }
            ui.add_space(10.0);
        }
    }

    /// The songs finished in this run, newest first.
    fn finished_list(&self, ui: &mut egui::Ui, run: &Run) {
        if run.finished.is_empty() {
            return;
        }
        for (i, done) in run.finished.iter().enumerate().rev() {
            self.finished_row(ui, (run.id, i), done);
        }
    }

    /// `key`: the render and the row, so a row of the next render does not open as this one was left.
    fn finished_row(&self, ui: &mut egui::Ui, key: (u64, usize), done: &crate::model::Finished) {
        let ok = done.path.is_some();
        // A dot: quiet when made, red when it failed.
        let color = if ok { theme::CYAN.gamma_multiply(0.8) } else { ERROR };
        let id = egui::Id::unique(("finished", key));
        let open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let response = ui
            .horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(egui::Vec2::new(10.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, color);
                // A long title is cut, not the time beside it.
                let room = ui.available_width() - if ok { 52.0 } else { 0.0 };
                ui.allocate_ui_with_layout(egui::Vec2::new(room.max(40.0), 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(&done.title).color(TEXT)).truncate()).on_hover_text(&done.title);
                });
                if ok {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        views::quiet(ui, clock(done.seconds)).on_hover_text("How long it took to make");
                    });
                }
            })
            .response
            .interact(egui::Sense::click());
        let response = if !ok {
            response
        } else if done.flash_over_s > 0.0 {
            response.on_hover_text(format!(
                "Click for Play and Show in folder. It flashes up to {:.1} times a second, over 3 for {:.1} s.",
                done.flash, done.flash_over_s
            ))
        } else {
            response.on_hover_text("Click for Play and Show in folder")
        };
        if response.hovered() {
            ui.painter().rect_filled(response.rect.expand(2.0), 4, Color32::from_white_alpha(6));
        }
        if response.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(id, !open));
        }
        if let Some(note) = &done.note {
            ui.label(RichText::new(note).font(theme::small()).color(CAUTION));
        }
        if let Some(message) = &done.message {
            ui.label(RichText::new(message).font(theme::small()).color(ERROR));
        }
        if open && let Some(path) = &done.path {
            ui.horizontal(|ui| {
                if views::button(ui, "Play").on_hover_text("Open in the system's player").clicked() {
                    win::open(path);
                }
                if views::button(ui, "Show in folder").clicked() {
                    win::show_in_folder(path);
                }
            });
        }
    }
}

/// Drops from `snapshot` what `known` (the settings object of this version) does not have.
fn keep_known(snapshot: &mut serde_json::Value, known: &serde_json::Value) {
    let (Some(map), Some(known)) = (snapshot.as_object_mut(), known.as_object()) else { return };
    map.retain(|key, _| known.contains_key(key));
    for (key, value) in map.iter_mut() {
        // The rings are by look: a set's are not among the ones chosen in the Look column.
        if value.is_object() && key != "rings" {
            keep_known(value, &known[key]);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{App, LookMode, Redo};

    /// The owner: "I should be able to queue multiple styles of the same song ... we need to have both options".
    #[test]
    fn a_song_waits_once_per_style_or_takes_the_new_choices() {
        let mut app = App::for_test();
        let info = crate::model::Info {
            songs: vec![crate::model::Song { title: "A".into(), ..Default::default() }],
            visuals: ["opal", "ferro", "crystal"]
                .iter()
                .map(|id| crate::model::Visual { id: id.to_string(), title: id.to_string(), ..Default::default() })
                .collect(),
            ..Default::default()
        };
        let a = ["A".to_string()];
        app.mode = LookMode::Pick;
        app.redo = Redo::Skip;
        app.picked = "opal".into();
        app.add_to_queue(&info, &a, false);
        app.picked = "ferro".into();
        app.add_to_queue(&info, &a, false);
        let looks = |app: &App| app.queue.iter().map(|q| (q.look.clone(), q.redo)).collect::<Vec<_>>();
        // The second is made after the first has its video: it is made beside it, not skipped.
        assert_eq!(looks(&app), [("opal".to_string(), Redo::Skip), ("ferro".to_string(), Redo::New)]);
        // Update changes the last one added and nothing else.
        app.picked = "crystal".into();
        app.add_to_queue(&info, &a, true);
        assert_eq!(looks(&app), [("opal".to_string(), Redo::Skip), ("crystal".to_string(), Redo::New)]);
        // The first one updated stays the first video.
        app.queue.pop();
        app.add_to_queue(&info, &a, true);
        assert_eq!(looks(&app), [("crystal".to_string(), Redo::Skip)]);
        // Made while the same song is being made: beside it.
        app.in_progress = app.queue.pop();
        app.add_to_queue(&info, &a, true);
        assert_eq!(looks(&app), [("crystal".to_string(), Redo::New)]);
    }

    #[test]
    fn a_part_is_made_again_of_one_song_that_has_a_video() {
        assert_eq!(
            ["1:25.5", " 85.5 ", "1:01:25", "", "1:x", "-3", "1:2:3:4"].map(super::parse_clock),
            [Some(85.5), Some(85.5), Some(3685.0), None, None, None, None]
        );
        let mut app = App::for_test();
        let song = |title: &str, done| crate::model::Song { title: title.into(), done, seconds: 200.0, ..Default::default() };
        let info = crate::model::Info { songs: vec![song("A", true), song("B", true), song("C", false)], ..Default::default() };
        app.info = Some(info.clone());
        (app.mode, app.redo, app.again) = (LookMode::Story, Redo::Part, [70.0, 80.0]);
        // A choice that is only for one made song never makes whole songs again.
        for (songs, redo) in [(vec![], Redo::Skip), (vec!["C"], Redo::Skip), (vec!["A", "B"], Redo::Skip), (vec!["A"], Redo::Part)] {
            app.selected = songs.iter().map(|s| s.to_string()).collect();
            assert_eq!(app.redo_in_force(), redo, "{songs:?}");
        }
        let a = ["A".to_string()];
        app.add_to_queue(&info, &a, false);
        assert_eq!((app.queue[0].part, app.queue[0].words().as_str()), (Some([70.0, 80.0]), "1:10.0 to 1:20.0 again"));
        // Another part of the video with the first one in it.
        app.selected = a.clone().into();
        app.again = [90.0, 95.0];
        app.add_to_queue(&info, &a, false);
        assert_eq!(app.queue.iter().map(|q| (q.redo, q.part)).collect::<Vec<_>>(), [(Redo::Part, Some([70.0, 80.0])), (Redo::Part, Some([90.0, 95.0]))]);
        // Stopped, it goes on where it was, unless it is to be another part now.
        let left = crate::model::Left { folder: std::env::temp_dir().join("no such folder.part"), percent: 30 };
        app.queue[1].left = Some(left.clone());
        app.selected = a.clone().into();
        app.add_to_queue(&info, &a, true);
        assert_eq!(app.queue[1].left, Some(left));
        app.selected = a.clone().into();
        app.again = [90.0, 96.0];
        app.add_to_queue(&info, &a, true);
        assert_eq!((app.queue[1].part, &app.queue[1].left, app.queue.len()), (Some([90.0, 96.0]), &None, 2));
    }

    #[test]
    fn a_queued_song_keeps_only_settings_this_version_knows() {
        let mut snapshot =
            serde_json::json!({"react": {"flash": 0.5, "gone": 1}, "old": true, "title": {"show": "off"}, "look": {"rings": {"clouds": "wave"}}});
        let known = serde_json::json!({"react": {"flash": 1.0, "camera": 1.0}, "title": {"show": "intro"}, "look": {"rings": {}}});
        super::keep_known(&mut snapshot, &known);
        assert_eq!(snapshot, serde_json::json!({"react": {"flash": 0.5}, "title": {"show": "off"}, "look": {"rings": {"clouds": "wave"}}}));
    }
}
