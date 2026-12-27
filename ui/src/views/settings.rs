//! Settings: a sheet that slides over the two right columns. Every change is saved at once through
//! the engine (`stviz.api settings`, user.json); there is no OK button. Also the app's version and
//! its updates.

use std::sync::Arc;

use eframe::egui::{self, Rect, RichText, Vec2};
use serde_json::{Value, json};

use crate::colors::REACTIONS;
use crate::theme::{self, HAIRLINE, QUIET, TEXT};
use crate::views;
use crate::{App, GpuCheck, VERSION, win};

/// How big the graphics card's videos are against the CPU's, at the same quality (config.toml's gpu_size, measured per
/// quality preset: 3.1 to 3.7 times).
const GPU_SIZE: &str = "about three times the size of";

/// Sets `path` in the settings object, creating tables on the way, and marks it to be saved.
pub fn set_in(settings: &mut Value, path: &[&str], value: Value) {
    if !settings.is_object() {
        *settings = json!({});
    }
    let mut node = settings;
    for key in &path[..path.len() - 1] {
        let map = node.as_object_mut().expect("an object");
        node = map.entry(key.to_string()).or_insert_with(|| json!({}));
        if !node.is_object() {
            *node = json!({});
        }
    }
    if let Some(map) = node.as_object_mut() {
        map.insert(path[path.len() - 1].to_string(), value);
    }
}

fn get<'a>(settings: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(settings, |node, key| node.get(key))
}

impl App {
    pub fn set_setting(&mut self, path: &[&str], value: Value) {
        set_in(&mut self.settings, path, value);
        self.settings_dirty = Some(std::time::Instant::now());
    }

    pub fn get_bool(&self, path: &[&str], default: bool) -> bool {
        get(&self.settings, path).and_then(Value::as_bool).unwrap_or(default)
    }

    pub fn get_f64(&self, path: &[&str], default: f64) -> f64 {
        get(&self.settings, path).and_then(Value::as_f64).unwrap_or(default)
    }

    pub fn get_str(&self, path: &[&str], default: &str) -> String {
        get(&self.settings, path).and_then(Value::as_str).unwrap_or(default).to_string()
    }

    /// `window`: the app's window, the folder dialogs' parent (so they stay in front of it).
    pub fn settings_sheet(&mut self, ui: &mut egui::Ui, area: Rect, window: Option<&eframe::Frame>) {
        let t = ui.ctx().animate_bool_with_time(egui::Id::unique("settings-sheet"), self.settings_open, 0.18);
        if t <= 0.0 {
            return;
        }
        // Which graphics card encoder this PC has (Encoding): asked once, the first time the sheet opens.
        if self.gpu == GpuCheck::NotAsked
            && let Some(engine) = &self.engine
        {
            engine.encoders();
            self.gpu = GpuCheck::Asking;
        }
        // Over the look and render columns, sliding in from the right.
        let left = area.left();
        let rect = Rect::from_min_max(egui::pos2(left + (area.right() - left) * (1.0 - t), area.top()), area.max);
        egui::Area::new(egui::Id::unique("settings-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
            let frame = egui::Frame::new()
                .fill(theme::PANEL)
                .stroke(egui::Stroke::new(1.0, HAIRLINE))
                .corner_radius(theme::R_PANEL)
                .inner_margin(egui::Margin::same(20))
                .outer_margin(egui::Margin { left: 8, right: 16, top: 8, bottom: 16 })
                .shadow(egui::Shadow { offset: [-6, 0], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(140) });
            frame.show(ui, |ui| {
                ui.set_min_size(rect.size() - Vec2::new(64.0, 64.0));
                ui.set_max_size(rect.size() - Vec2::new(64.0, 64.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Settings").font(theme::semibold(theme::HEADING)).color(TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if views::button(ui, "Close").on_hover_text("Esc").clicked() {
                            self.settings_open = false;
                        }
                        views::quiet(ui, "Saved as you change them");
                    });
                });
                if let Some(error) = &self.settings_error {
                    ui.label(RichText::new(error).font(theme::small()).color(theme::ERROR));
                }
                ui.add_space(4.0);
                let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
                // A development aid for screenshots (WAVEFORM_SCROLL=600): the sheet opens scrolled down that far.
                if let Some(down) = std::env::var("WAVEFORM_SCROLL").ok().and_then(|s| s.parse::<f32>().ok())
                    && ui.input(|i| i.time) < 10.0
                // held while the sheet's content arrives
                {
                    scroll = scroll.vertical_scroll_offset(down);
                }
                scroll.show(ui, |ui| {
                    ui.columns(2, |cols| {
                        self.settings_left(&mut cols[0], window);
                        self.settings_right(&mut cols[1], window);
                    });
                });
            });
        });
    }

    fn percent_slider(&mut self, ui: &mut egui::Ui, label: &str, help: &str, path: &[&str]) {
        let mut value = self.get_f64(path, 1.0);
        ui.label(RichText::new(label).color(TEXT)).on_hover_text(help);
        let width = (ui.available_width() - 96.0).clamp(120.0, 260.0);
        let (response, twice) = views::percent_slider(ui, label, &format!("{help} Double-click: back to 100 %."), &mut value, 1.0, width);
        if twice {
            value = 1.0;
        }
        if response.changed() || twice {
            self.set_setting(path, json!((value * 100.0).round() / 100.0));
        }
    }

    /// A section of the sheet: a card with its title, a line on what it is for, and its rows.
    fn section(ui: &mut egui::Ui, title: &str, about: &str, body: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::new()
            .fill(theme::RAISED.gamma_multiply(0.6))
            .stroke(egui::Stroke::new(1.0, HAIRLINE))
            .corner_radius(theme::R_PANEL)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(title).font(theme::semibold(15.0)).color(TEXT));
                if !about.is_empty() {
                    views::quiet(ui, about);
                }
                ui.add_space(10.0);
                body(ui);
            });
        ui.add_space(12.0);
    }

    /// One row of a section: its name in a column of its own, then what sets it.
    fn row(ui: &mut egui::Ui, label: &str, help: &str, control: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            // Its own automatic Id: one made from the label and the Ui's scope would be shared with a row of the same
            // label in another section (sibling Uis share a scope in egui; views::segmented).
            let (rect, response) = ui.allocate_exact_size(Vec2::new(112.0, 24.0), egui::Sense::hover());
            ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(theme::BODY), TEXT);
            if !help.is_empty() {
                response.on_hover_text(help);
            }
            control(ui);
        });
        ui.add_space(4.0);
    }

    // The quality and the videos folder are in the Render column (run.rs render_settings), drops per song in Drops.
    fn settings_left(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        Self::section(ui, "Logo and cover", "The picture in the middle of the Default looks: WaveForm's badge, or your own.", |ui| {
            self.badge_rows(ui, window);
            ui.add_space(6.0);
            self.middle_colors(ui);
        });

        Self::section(ui, "The Default look", "Which version \"Default\" means, and its colors.", |ui| {
            let current = self.get_str(&["look", "default"], "emblem");
            let channel: Vec<(String, String)> =
                self.info.as_ref().map_or(Vec::new(), |i| super::looks::channel_looks(i).into_iter().map(|v| (v.id.clone(), v.title.clone())).collect());
            // Fit the available versions in the left column, using the Look gallery's pictures.
            let song = self.picture_song().cloned();
            let count = channel.len().max(1) as f32;
            let width = ((ui.available_width() + theme::GRID) / count - theme::GRID).floor().clamp(60.0, 160.0);
            let mut picked = None;
            ui.horizontal_wrapped(|ui| {
                for (id, title) in &channel {
                    let path = song.as_ref().map(|s| self.still(s, id, crate::Moment::Drop));
                    let waiting = path.as_ref().is_some_and(|p| !self.failed.contains(p));
                    let path = path.filter(|p| self.ready.contains(p));
                    let response = views::tile(ui, width, &[path.as_deref()], title, *id == current, 0.0, true, waiting);
                    if response.on_hover_text("Make this what \"Default\" means").clicked() && *id != current {
                        picked = Some(id.clone());
                    }
                }
            });
            if let Some(id) = picked {
                self.set_setting(&["look", "default"], json!(id));
            }
            ui.add_space(6.0);
            let mut colors = self.get_str(&["look", "emblem_colors"], "cover");
            Self::row(ui, "Colors", "The logo and the spectrum in each cover's colors, or always in WaveForm's", |ui| {
                let a = ui.radio_value(&mut colors, "cover".to_string(), "From each cover");
                let b = ui.radio_value(&mut colors, "emblem".to_string(), "Cyan and violet");
                if a.changed() || b.changed() {
                    self.set_setting(&["look", "emblem_colors"], json!(colors));
                }
            });
        });

        Self::section(
            ui,
            "How the picture reacts",
            "100 % is as WaveForm makes it. Double-click a slider for 100 %. A song can have its own (Appearance… in the Look column).",
            |ui| {
                for (key, label, help) in REACTIONS {
                    self.percent_slider(ui, label, help, &["react", key]);
                }
            },
        );

        Self::section(ui, "Glass logo", "Your name or your logo, made of glass. It opens each video, before the music.", |ui| {
            self.logo_rows(ui, window);
        });
    }

    /// The badge: a round preview, its name, and the way to change it.
    fn badge_rows(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let badge = self.get_str(&["look", "badge"], "");
        let own = !badge.is_empty() && std::path::Path::new(&badge).is_file();
        let preview = if own {
            Some(std::path::PathBuf::from(&badge))
        } else {
            self.engine.as_ref().map(|e| e.location.root.join("assets").join("badge.png")).filter(|p| p.is_file())
        };
        ui.horizontal(|ui| {
            let size = Vec2::splat(64.0);
            match &preview {
                Some(path) => {
                    ui.add(egui::Image::new(views::file_uri(path)).texture_options(views::SMOOTH).fit_to_exact_size(size).corner_radius(32));
                }
                None => {
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 32.0, theme::RAISED);
                }
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let name = std::path::Path::new(&badge).file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
                let shown = if badge.is_empty() { "WaveForm's badge".to_string() } else { name };
                ui.label(RichText::new(shown).color(TEXT)).on_hover_text(if badge.is_empty() { "WaveForm's own badge" } else { badge.as_str() });
                ui.horizontal(|ui| {
                    let label = if badge.is_empty() { "Use my own logo…" } else { "Choose another…" };
                    let choose = views::button(ui, label).on_hover_text("A picture of your own, such as your channel's logo: a round one fits best (PNG, JPG)");
                    if choose.clicked()
                        && let Some(file) =
                            views::dialog(window).set_title("Your logo").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file()
                    {
                        self.set_setting(&["look", "badge"], json!(file.display().to_string()));
                    }
                    if !badge.is_empty() && views::button(ui, "Use WaveForm's").clicked() {
                        self.set_setting(&["look", "badge"], json!(""));
                    }
                });
            });
        });
        if !badge.is_empty() && !own {
            ui.label(RichText::new("That picture is not there any more: WaveForm's badge is used.").font(theme::small()).color(theme::CAUTION));
        }
    }

    /// Whether a badge and the song's cover take the colors of the look they are in (the engine's cover.dress): a badge
    /// does unless switched off, as the Default looks always had it; the cover only when switched on (the owner,
    /// 2026-12-20: "default on", "default off for cover art").
    fn middle_colors(&mut self, ui: &mut egui::Ui) {
        let help = "What is in the middle of a look takes that look's colors, as the Default looks have always done with the logo";
        Self::row(ui, "Match colors", help, |ui| {
            for (word, help, key, default) in [
                (
                    "Logo",
                    "Your logo or WaveForm's badge takes the colors of every look it is in. Off: it keeps its own colors in every look",
                    "badge_recolor",
                    true,
                ),
                ("Cover", "The song's cover, where it is in the middle of a look, takes that look's colors. Off: it is shown as it is", "cover_recolor", false),
            ] {
                let mut on = self.get_bool(&["look", key], default);
                if views::toggle(ui, &mut on, &format!("Match colors: {word}")).on_hover_text(help).changed() {
                    self.set_setting(&["look", key], json!(on));
                }
                ui.label(RichText::new(word).color(TEXT)).on_hover_text(help);
                ui.add_space(12.0);
            }
        });
    }

    /// The logo in glass (the engine's logo.rs): its picture, where a video shows it, and whose colors it has.
    fn logo_rows(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let named = self.get_str(&["logo", "picture"], "");
        let root = self.engine.as_ref().map(|e| e.location.root.clone()).unwrap_or_default();
        let file = waveform_engine::logo::place(&root, &named);
        if !named.is_empty() {
            // Read again when it is another file, also one written over the last.
            let (age, size) = crate::cache::stamp(&file);
            let key = format!("{named}|{age}:{size}");
            if self.logo.as_ref().is_none_or(|(of, _)| *of != key) {
                let shown = waveform_engine::logo::portrait(&file, 640).map(|p| {
                    let image = egui::ColorImage::from_rgba_premultiplied([p.width() as usize, p.height() as usize], p.as_raw());
                    ui.ctx().load_texture("glass-logo", image, egui::TextureOptions::LINEAR)
                });
                self.logo = Some((key, if age == 0 { Err("its picture is not there any more".into()) } else { shown }));
            }
            match self.logo.as_ref().map(|(_, shown)| shown) {
                Some(Ok(shown)) => {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, theme::R_PANEL, theme::BG);
                    let (room, size) = (rect.shrink2(Vec2::new(18.0, 12.0)), shown.resolution_vec2());
                    let place = Rect::from_center_size(rect.center(), size * (room.size() / size).min_elem());
                    egui::Image::new((shown.id(), place.size())).paint_at(ui, place);
                }
                Some(Err(why)) => {
                    ui.label(RichText::new(format!("No logo is shown: {why}.")).font(theme::small()).color(theme::CAUTION));
                }
                None => {}
            }
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            let choose = views::button(ui, if named.is_empty() { "Choose a picture…" } else { "Choose another…" });
            if choose.on_hover_text("A PNG with a clear background, such as your name in letters. Wide is fine").clicked()
                && let Some(file) = views::dialog(window).set_title("Your logo, for glass").add_filter("PNG with a clear background", &["png"]).pick_file()
            {
                self.set_setting(&["logo", "picture"], json!(file.display().to_string()));
            }
            if !named.is_empty() {
                if views::button(ui, "Remove").clicked() {
                    self.set_setting(&["logo", "picture"], json!(""));
                }
                let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                ui.add(egui::Label::new(RichText::new(name).color(QUIET)).truncate()).on_hover_text(&named);
            }
        });
        if named.is_empty() {
            return;
        }
        ui.add_space(8.0);
        for (label, help, key, on_words, off_words) in [
            ("Opening", "Alone in the dark for about three seconds. It fades as the music begins", "opening", "Opens each video", "The music starts at once"),
            (
                "Circles",
                "All song long, inside the circle, planet or eye that a look has in its middle. The other looks never show it",
                "circle",
                "Stays in circles and planets",
                "Never while the song plays",
            ),
            ("Ending", "Large over the last seven seconds, with the song's title under it", "credits", "Closes each video", "Not at the end"),
            ("Colors", "The glass takes the colors of each look. Off: it keeps its own", "recolor", "Those of each look", "Its own"),
        ] {
            let mut on = self.get_bool(&["logo", key], true);
            Self::row(ui, label, help, |ui| {
                if views::toggle(ui, &mut on, &format!("Glass logo: {label}")).on_hover_text(help).changed() {
                    self.set_setting(&["logo", key], json!(on));
                }
                ui.label(RichText::new(if on { on_words } else { off_words }).color(TEXT));
            });
        }
    }

    fn settings_right(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        Self::section(ui, "Title and ring", "What is drawn over every look.", |ui| {
            let mut ring = self.get_bool(&["look", "circle"], true);
            Self::row(ui, "Ring", "A spectrum ring round the cover, in the style each look has", |ui| {
                if views::toggle(ui, &mut ring, "Ring round the cover").changed() {
                    self.set_setting(&["look", "circle"], json!(ring));
                }
                ui.label(RichText::new(if ring { "Round the cover" } else { "None" }).color(TEXT));
            });
            let mut show = self.get_str(&["title", "show"], "intro");
            Self::row(ui, "Title card", "The song's title and the artist name, over the picture", |ui| {
                let mut changed = false;
                changed |= ui.radio_value(&mut show, "intro".to_string(), "At the start").changed();
                changed |= ui.radio_value(&mut show, "always".to_string(), "Always").changed();
                changed |= ui.radio_value(&mut show, "off".to_string(), "Never").changed();
                if changed {
                    self.set_setting(&["title", "show"], json!(show));
                }
            });
            let mut artist = self.get_str(&["title", "artist"], "");
            Self::row(ui, "Artist name", "Under the song's title on the title card", |ui| {
                if ui.add(egui::TextEdit::singleline(&mut artist).desired_width(ui.available_width().min(220.0))).changed() {
                    self.set_setting(&["title", "artist"], json!(artist));
                }
            });
        });

        Self::section(ui, "Lyrics", "A song's words, timed to its singing, in its video. Each song's own: the Look column.", |ui| {
            let mut on = self.get_bool(&["look", "lyrics"], true);
            Self::row(ui, "Lyrics", "Shown in the video of a song that has them: in the song file's tags, or given in Lyrics", |ui| {
                if views::toggle(ui, &mut on, "Lyrics").changed() {
                    self.set_setting(&["look", "lyrics"], json!(on));
                }
                ui.label(RichText::new(if on { "When a song has them" } else { "Never" }).color(TEXT));
            });
            let mut style = self.get_str(&["look", "lyrics_style"], "highlight");
            Self::row(ui, "Style", "How the words are drawn", |ui| {
                let mut changed = false;
                for (value, label, help) in [
                    ("karaoke", "Karaoke", "The line fills with color as it is sung; the next one waits under it"),
                    ("highlight", "Highlight", "The line lights up whole when its turn comes; the next one waits under it"),
                    ("rise", "Rise", "Each word rises into place as it is sung"),
                    ("cinema", "Cinema", "Quiet, with a hairline drawn under the line as it is sung"),
                ] {
                    changed |= ui.radio_value(&mut style, value.to_string(), label).on_hover_text(help).changed();
                }
                if changed {
                    self.set_setting(&["look", "lyrics_style"], json!(style));
                }
            });
            let mut room = self.get_bool(&["look", "lyrics_room"], true);
            Self::row(ui, "Make room", "In a song with lyrics, the logo and its ring move up a little and shrink, so the words sit under them", |ui| {
                if views::toggle(ui, &mut room, "Make room").changed() {
                    self.set_setting(&["look", "lyrics_room"], json!(room));
                }
                ui.label(RichText::new(if room { "The logo moves up for lyrics" } else { "The logo stays in the middle" }).color(TEXT));
            });
            Self::row(ui, "Speech model", "Times lyrics to the singing by listening, on this PC. Downloaded once.", |ui| {
                self.speech_row(ui);
            });
            if self.speech.old > 0 {
                Self::row(ui, "Old speech files", "An older WaveForm timed lyrics with these. Nothing uses them now", |ui| {
                    self.old_speech_row(ui);
                });
            }
        });

        Self::section(ui, "Drums", "What moves with the drums, in every look.", |ui| {
            Self::row(ui, "Real drums", "Only a song's drums move it: no notes, voices or clicks. Notes still light up the pictures", |ui| self.drums_row(ui));
        });

        Self::section(ui, "Start and end", "How each video begins and ends.", |ui| {
            for (label, help, path) in
                [("Fade in", "Seconds from black at the start", ["timing", "fade_in"]), ("Fade out", "Seconds to black at the end", ["timing", "fade_out"])]
            {
                let mut v = self.get_f64(&path, 0.0);
                Self::row(ui, label, help, |ui| {
                    if ui.add(egui::DragValue::new(&mut v).range(0.0..=10.0).speed(0.05).fixed_decimals(1).suffix(" s")).on_hover_text(help).changed() {
                        self.set_setting(&path, json!((v * 10.0).round() / 10.0));
                    }
                });
            }
            // (A silent tail is cut to 2 s by the engine, config.toml [timing] trim_silence: no choice to make here.)
        });

        Self::section(ui, "Encoding", "What turns the frames into the video file.", |ui| {
            let mut encoder = self.get_str(&["video", "encoder"], "cpu");
            Self::row(ui, "Encoded on", "Where each video is compressed", |ui| {
                let mut changed = false;
                changed |= ui.radio_value(&mut encoder, "cpu".to_string(), "CPU").on_hover_text("x264, as always: the smallest files").changed();
                changed |= ui
                    .radio_value(&mut encoder, "gpu".to_string(), "Graphics card")
                    .on_hover_text("Measured at every quality: the same picture as the CPU's or better, in bigger files. 4K is made 1.4 to 1.6 times as fast, and the CPU stays free")
                    .changed();
                if changed {
                    self.set_setting(&["video", "encoder"], json!(encoder));
                }
            });
            let words = match &self.gpu {
                GpuCheck::NotAsked | GpuCheck::Asking => "Looking for this PC's graphics card encoder…".to_string(),
                GpuCheck::Found(maker) => {
                    format!("This PC's: {maker}. Its videos are {GPU_SIZE} the CPU's. A video it gets wrong is made again on the CPU.")
                }
                GpuCheck::NoneHere => "No graphics card encoder works on this PC: the CPU encodes either way.".to_string(),
                GpuCheck::Failed(message) => format!("Could not look for one: {message}"),
            };
            views::quiet(ui, words);
        });

        Self::section(ui, "Songs and videos", "Where songs are read from and videos are made. Not during a render.", |ui| {
            let rendering = self.rendering();
            for (label, help, key, writes) in [
                ("Songs come from", "The folder WaveForm lists songs from. It is only read: nothing in it is changed.", "songs_dir", false),
                ("Videos go to", "Each video is named after its song.", "output_dir", true),
            ] {
                let shown = match (key, &self.info) {
                    ("output_dir", Some(info)) => info.output_dir.clone(),
                    ("songs_dir", Some(info)) => info.songs_dir.clone(),
                    _ => self.get_str(&[key], ""),
                };
                ui.label(RichText::new(label).color(TEXT)).on_hover_text(help);
                let words = if shown.is_empty() { "No folder: only the songs added" } else { shown.as_str() };
                ui.add(egui::Label::new(RichText::new(words).color(theme::TEXT.gamma_multiply(0.8))).truncate()).on_hover_text(words);
                ui.horizontal(|ui| {
                    let browse = ui.add_enabled_ui(!rendering, |ui| views::button(ui, "Change…").on_disabled_hover_text("After the render")).inner;
                    if browse.clicked()
                        && let Some(folder) = views::dialog(window).set_directory(&shown).pick_folder()
                    {
                        self.set_setting(&[key], json!(folder.display().to_string()));
                    }
                    if !shown.is_empty() && views::button(ui, "Open").clicked() {
                        if writes {
                            let _ = std::fs::create_dir_all(&shown);
                        }
                        win::open(&shown);
                    }
                });
                ui.add_space(8.0);
            }
            // Songs dropped on the window, from other folders.
            let added: Vec<String> = self.info.as_ref().map_or(Vec::new(), |i| i.songs.iter().filter(|s| s.added).map(|s| s.file.clone()).collect());
            if added.is_empty() {
                views::quiet(ui, "Songs from other folders: drop them on the window, or use Add songs.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    let words = if added.len() == 1 { "1 more song added".to_string() } else { format!("{} more songs added", added.len()) };
                    ui.label(RichText::new(words).color(TEXT)).on_hover_text(added.join("\n"));
                    if views::button(ui, "Take them off the list").on_hover_text("The files stay where they are").clicked() {
                        self.take_off_list(&added);
                    }
                });
            }
        });

        Self::section(ui, "WaveForm", "", |ui| {
            self.updates(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                self.report_button(ui);
                views::quiet(ui, "When something went wrong: a file for whoever helps you.");
            });
        });

        // Two steps: it takes the folders, the reactions, the quality and the artist name back at once.
        let asked_id = egui::Id::unique("reset-asked");
        let asked = ui.ctx().data(|d| d.get_temp::<bool>(asked_id)).unwrap_or(false);
        // Not during a render: it takes the videos folder back too, and the songs still queued would go there.
        let rendering = self.rendering();
        if !asked || rendering {
            let reset = ui
                .add_enabled_ui(!rendering, |ui| views::button(ui, "Reset every setting to the defaults…"))
                .inner
                .on_hover_text("Every setting back to what config.toml says")
                .on_disabled_hover_text("After the render: it changes where the videos go too");
            if reset.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(asked_id, true));
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                views::quiet(ui, "Every setting, folders included, back to the defaults?");
                if ui.add(egui::Button::new(RichText::new("Reset").color(theme::ERROR))).clicked() {
                    self.settings = json!({});
                    self.settings_dirty = Some(std::time::Instant::now());
                    self.save_settings_now();
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, false));
                }
                if views::button(ui, "Keep them").clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(asked_id, false));
                }
            });
        }
    }

    /// "Save a report": everything about the last crash in one file on the Desktop, to send to whoever helps.
    pub fn report_button(&mut self, ui: &mut egui::Ui) {
        let busy = self.report_slot.is_some();
        let words = if busy { "Saving the report…" } else { "Save a report" };
        let response = ui
            .add_enabled(!busy, egui::Button::new(words))
            .on_hover_text("For when something goes wrong: one zip on your Desktop with this PC's graphics card and driver, every crash WaveForm and Windows recorded, and WaveForm's whole log. Send it to whoever helps you; nothing is sent by itself. It may hold the names of your songs and folders.");
        if response.clicked() {
            self.save_report(ui.ctx());
        }
    }

    pub fn save_report(&mut self, ctx: &egui::Context) {
        if self.report_slot.is_some() {
            return;
        }
        let slot = Arc::new(std::sync::Mutex::new(None));
        self.report_slot = Some(slot.clone());
        let (last, settings, ctx) = (self.closed_unexpectedly.clone(), serde_json::to_string_pretty(&self.settings).unwrap_or_default(), ctx.clone());
        std::thread::spawn(move || {
            let result = crate::report::write(last.as_deref(), &settings);
            if let Ok(mut s) = slot.lock() {
                *s = Some(result);
            }
            ctx.request_repaint();
        });
    }

    /// Called every frame: once the report is written, show it in its folder and say where it is.
    pub fn finish_report(&mut self, ctx: &egui::Context) {
        let Some(slot) = &self.report_slot else { return };
        let Some(result) = slot.lock().ok().and_then(|mut s| s.take()) else {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        self.report_slot = None;
        let words = match result {
            Ok(path) => {
                win::show_in_folder(&path.to_string_lossy());
                self.crash_seen = true;
                format!("Report saved: {}. Send that zip to whoever helps you.", path.display())
            }
            Err(message) => message,
        };
        self.notice = Some((words, std::time::Instant::now()));
    }

    /// After WaveForm closed unexpectedly: what it was doing, and the report to send.
    pub fn crash_banner(&mut self, ui: &mut egui::Ui) {
        let Some(last) = self.closed_unexpectedly.clone().filter(|_| !self.crash_seen) else { return };
        let fill = theme::BG.lerp_to_gamma(theme::CAUTION, 0.12);
        egui::Panel::top("crash-banner").exact_size(52.0).frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 5.0, theme::CAUTION);
                ui.add_space(4.0);
                ui.label(RichText::new("WaveForm closed unexpectedly last time").font(theme::semibold(theme::BODY)).color(TEXT));
                let doing = last.split_once(": ").map_or(last.as_str(), |(_, d)| d).to_string();
                ui.add(egui::Label::new(RichText::new(format!("while {doing}")).font(theme::small()).color(QUIET)).truncate()).on_hover_text(&last);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let busy = self.report_slot.is_some();
                    let install = views::accent_button(ui, if busy { "Saving…" } else { "Save a report" }, !busy)
                        .on_hover_text("A file on your Desktop with what went wrong: send it to whoever helps you");
                    if install.clicked() {
                        self.save_report(ui.ctx());
                    }
                    if views::button(ui, "Dismiss").clicked() {
                        self.crash_seen = true;
                    }
                });
            });
        });
    }

    fn updates(&mut self, ui: &mut egui::Ui) {
        let bundled = self.engine.as_ref().is_some_and(|e| e.location.is_bundled());
        views::quiet(ui, format!("Version {VERSION}"));
        if !bundled {
            views::quiet(ui, "A development folder: updated with git, not here.");
            return;
        }
        let service = self.updater.clone();
        let status = if service.is_checking() {
            "Looking for updates".to_string()
        } else if service.is_downloading() {
            format!("Downloading the update: {:.0} %", service.download_progress())
        } else {
            service.last_result().map_or("Not checked yet".to_string(), |r| r.message.clone())
        };
        views::quiet(ui, status);
        if let Some(error) = &self.update_error {
            ui.label(RichText::new(error).font(theme::small()).color(theme::ERROR));
        }
        let busy = service.is_checking() || service.is_downloading() || self.installing;
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new("Check now")).clicked() {
                std::thread::spawn(move || {
                    service.check();
                });
            }
            let result = self.updater.last_result();
            if let Some(result) = result.filter(|r| r.can_download) {
                let rendering = self.rendering();
                let response = ui
                    .add_enabled(!busy && !rendering, egui::Button::new(format!("Install {}", result.latest_version_text)))
                    .on_hover_text("Downloads the signed installer, closes WaveForm and installs it; your settings, looks and videos stay")
                    .on_disabled_hover_text("Finish or stop the render first");
                if response.clicked() {
                    self.install_update(ui.ctx());
                }
            }
        });
    }

    /// The update banner under the header, on every view: hard to miss, one click to install. WaveForm closes, the
    /// installer runs without a question (only its progress shows) and opens WaveForm again. "Later" hides it until
    /// the next start.
    pub fn update_banner(&mut self, ui: &mut egui::Ui) {
        let Some(result) = self.updater.last_result().filter(|r| r.can_download) else { return };
        let version = result.latest_version_text.clone();
        if !self.installing && self.update_later.as_deref() == Some(version.as_str()) {
            return;
        }
        let fill = theme::BG.lerp_to_gamma(theme::VIOLET, 0.16);
        egui::Panel::top("update-banner").exact_size(52.0).frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(16, 0))).show(ui, |ui| {
            let edge = ui.max_rect();
            ui.painter().hline(edge.x_range(), edge.bottom(), egui::Stroke::new(1.0, theme::VIOLET.gamma_multiply(0.5)));
            ui.horizontal_centered(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 5.0, theme::CYAN);
                ui.add_space(4.0);
                if self.installing {
                    let pct = self.updater.download_progress();
                    ui.label(RichText::new(format!("Downloading WaveForm {version}")).font(theme::semibold(theme::BODY)).color(TEXT));
                    ui.allocate_ui(Vec2::new(220.0, 10.0), |ui| views::progress_bar(ui, (pct / 100.0) as f32));
                    views::quiet(ui, format!("{pct:.0} %  ·  WaveForm closes, updates itself and opens again"));
                    return;
                }
                ui.label(RichText::new(format!("WaveForm {version} is ready")).font(theme::semibold(theme::BODY)).color(TEXT));
                match &self.update_error {
                    Some(error) => ui.label(RichText::new(error).font(theme::small()).color(theme::ERROR)),
                    None => views::quiet(ui, "Install now: WaveForm closes, updates itself and opens again."),
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let rendering = self.rendering();
                    let install = views::accent_button(ui, "Install now", !rendering)
                        .on_hover_text(
                            "Downloads the signed update, closes WaveForm, installs it and opens it again. Your settings, looks, drops and videos stay.",
                        )
                        .on_disabled_hover_text("After the render: finish or stop it first.");
                    if install.clicked() && !rendering {
                        self.install_update(ui.ctx());
                    }
                    if views::button(ui, "Later").on_hover_text("Hide this until WaveForm starts again").clicked() {
                        self.update_later = Some(version.clone());
                    }
                    if views::button(ui, "What's new").on_hover_text("What changed from your version to this one").clicked() {
                        self.whats_new = true;
                    }
                });
            });
        });
    }

    /// What's new: every version from the one running to the one offered, from the newer release's changelog, in the
    /// app (the owner: "should show a diff between current version and the version to be installed inside the app, not
    /// pull up github"). Install now from here too; Esc or a click beside it closes it.
    pub fn whats_new_window(&mut self, ctx: &egui::Context) {
        if !self.whats_new {
            return;
        }
        let Some(result) = self.updater.last_result().filter(|r| r.can_download) else {
            self.whats_new = false;
            return;
        };
        let rendering = self.rendering();
        let mut install = false;
        let modal = egui::Modal::new(egui::Id::unique("whats-new")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(RichText::new(format!("What's new in WaveForm {}", result.latest_version_text)).font(theme::semibold(theme::HEADING)).color(TEXT));
            let count = result.notes.len();
            let since = match count {
                0 => format!("You have {}.", result.current_version),
                1 => format!("Since your {}: 1 update.", result.current_version),
                n => format!("Since your {}: {n} updates, newest first.", result.current_version),
            };
            views::quiet(ui, since);
            ui.add_space(10.0);
            if result.notes.is_empty() {
                let words = match &result.notes_error {
                    Some(error) => format!("The notes could not be read just now ({error}). The update itself is signed and ready."),
                    None => "This version came without notes.".to_string(),
                };
                ui.label(RichText::new(words).color(TEXT));
            }
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 260.0).clamp(160.0, 520.0)).show(ui, |ui| {
                for notes in &result.notes {
                    ui.add_space(4.0);
                    ui.label(RichText::new(notes.version.to_string()).font(theme::semibold(theme::BODY)).color(theme::CYAN));
                    for item in &notes.items {
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new("•").color(theme::QUIET));
                            ui.add(egui::Label::new(RichText::new(item).color(TEXT)).wrap());
                        });
                    }
                    ui.add_space(6.0);
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let button = views::accent_button(ui, "Install now", !rendering)
                    .on_hover_text("Downloads the signed update, closes WaveForm, installs it and opens it again. Your settings, looks, drops and videos stay.")
                    .on_disabled_hover_text("After the render: finish or stop it first.");
                install = button.clicked() && !rendering;
                if views::button(ui, "Close").on_hover_text("Esc").clicked() {
                    ui.close();
                }
            });
        });
        if install {
            self.whats_new = false;
            self.install_update(ctx);
        } else if modal.should_close() {
            self.whats_new = false;
        }
    }

    pub fn install_update(&mut self, ctx: &egui::Context) {
        self.installing = true;
        self.update_error = None;
        let service: Arc<crate::update::UpdateService> = self.updater.clone();
        let (tx_ctx, slot) = (ctx.clone(), Arc::new(std::sync::Mutex::new(None)));
        let keep = slot.clone();
        std::thread::spawn(move || {
            let outcome = service.download_latest();
            if let Ok(mut s) = keep.lock() {
                *s = Some(outcome);
            }
            tx_ctx.request_repaint();
        });
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("update-download"), slot));
    }

    /// Called every frame: once the download is in, stop the engine, start the installer, close.
    pub fn finish_update(&mut self, ctx: &egui::Context) {
        if !self.installing {
            return;
        }
        type Slot = Arc<std::sync::Mutex<Option<crate::Result<std::path::PathBuf>>>>;
        let Some(slot) = ctx.data(|d| d.get_temp::<Slot>(egui::Id::unique("update-download"))) else { return };
        if !self.footage_saving.is_empty() {
            return; // the answer to that comes here again
        }
        let Some(outcome) = slot.lock().ok().and_then(|mut s| s.take()) else { return };
        if self.rendering() {
            // Render is off while installing, but one that started before the download must not be killed.
            self.installing = false;
            self.update_error = Some("The update is downloaded; it installs when you press Install again after the render.".into());
            return;
        }
        match outcome.and_then(|path| {
            self.flush_saves();
            self.live.close();
            if let Some(engine) = &self.engine {
                engine.stop_all();
            }
            self.updater.install_downloaded_update(&path)
        }) {
            Ok(()) => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                self.installing = false;
                self.update_error = Some(error.message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_paths_are_made_as_needed() {
        let mut s = Value::Null;
        set_in(&mut s, &["react", "camera"], json!(0.5));
        set_in(&mut s, &["songs_dir"], json!("x"));
        set_in(&mut s, &["react", "flash"], json!(1.0));
        assert_eq!(s, json!({"react": {"camera": 0.5, "flash": 1.0}, "songs_dir": "x"}));
        assert_eq!(get(&s, &["react", "camera"]), Some(&json!(0.5)));
    }
}
