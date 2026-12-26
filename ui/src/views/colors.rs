//! Appearance ("Colors" until 2026-12-15, when it gained the cover's fit): one song's own colours, in every look it is
//! made with (user.json `colors`, `stviz.api colors`). They start from the cover's colours, the channel's or one of the
//! 16 palettes, and can be turned round the colour wheel, made more or less vivid, and picked by hand, each of the five.
//! Saved as they change; the picture follows once they settle. Also what the song has in its middle, how its picture
//! reacts (Settings' three reactions, its own in their place), how much of its cover the looks that spread it behind
//! them show and how bright, and their vignette.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use serde_json::Value;

use crate::colors::{self, HOUSE_L, Own, REACTIONS, STOP_NAMES};
use crate::model::{Info, Palettes, Song};
use crate::theme::{self, CAUTION, CYAN, ERROR, HAIRLINE, QUIET, TEXT};
use crate::views;
use crate::{App, LookMode, Moment};

/// The five stops' names under their swatches (STOP_NAMES on hover).
const STOP_SHORT: [&str; 5] = ["Back", "Shade", "Main", "Second", "Accent"];

/// How long the colours rest before they are saved and drawn (a slider being dragged is not saved at every step).
const SETTLE: Duration = Duration::from_millis(350);

/// The height under the picture in the left column: its title and moments, the badge choice and the reactions (the
/// picture is made smaller when the sheet is short; the screen tests check all of it shows at the smallest window).
const BELOW_PICTURE: f32 = 290.0;

#[derive(Default)]
pub struct Sheet {
    pub open: bool,
    pub song: Option<String>,
    /// What the song's colours start from (the engine's answer), for `song`.
    pub start: Option<Palettes>,
    pub loading: bool,
    pub error: Option<String>,
    /// The song's own colours as set here.
    pub own: Own,
    /// What its pictures are drawn with: `own` once it has stopped changing (and was sent to be saved).
    pub settled: Option<Value>,
    pub dirty: Option<Instant>,
    /// "Reset…" was clicked once: the second click forgets the song's own colours.
    reset_asked: bool,
}

impl Sheet {
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
        self.reset_asked = false;
    }
}

impl App {
    /// Opens the sheet for the song shown in the Look column (or the first one).
    pub fn open_colors(&mut self) {
        self.settings_open = false;
        self.close_drops();
        self.close_lyrics();
        self.colors.open = true;
        let song = self.picture_song().map(|s| s.title.clone()).or_else(|| self.info.as_ref().and_then(|i| i.songs.first()).map(|s| s.title.clone()));
        if let Some(song) = song {
            self.load_colors(&song);
        }
    }

    pub fn close_colors(&mut self) {
        self.save_colors_now();
        self.colors.open = false;
        self.colors.reset_asked = false;
    }

    /// Shows a song's colours: the saved ones at once, and what they start from when the engine has read its cover.
    pub fn load_colors(&mut self, song: &str) {
        self.save_colors_now();
        let saved = self.info.as_ref().and_then(|i| i.songs.iter().find(|s| s.title == song)).and_then(|s| s.colors.clone());
        let c = &mut self.colors;
        if c.song.as_deref() != Some(song) {
            c.song = Some(song.to_string());
            c.start = None;
        }
        c.error = None;
        c.reset_asked = false;
        c.own = Own::from_value(saved.as_ref());
        c.settled = c.own.to_value();
        if let Some(engine) = &self.engine {
            c.loading = true;
            engine.colors(song);
        }
    }

    pub fn colors_arrived(&mut self, song: String, result: Result<Box<Palettes>, String>) {
        if self.colors.song.as_deref() != Some(song.as_str()) {
            return;
        }
        self.colors.loading = false;
        match result {
            Ok(start) => {
                // Nothing changed here meanwhile: what is saved is what is shown.
                if self.colors.dirty.is_none() {
                    self.colors.own = Own::from_value(start.colors.as_ref());
                    self.colors.settled = self.colors.own.to_value();
                }
                self.colors.start = Some(*start);
            }
            Err(message) => self.colors.error = Some(message),
        }
    }

    pub fn colors_saved(&mut self, song: String, result: Result<Value, String>) {
        match result {
            Ok(_) => self.refresh(), // the song's colours are part of its pictures' key: the Look column follows
            Err(message) if self.colors.song.as_deref() == Some(song.as_str()) => self.colors.error = Some(format!("Not saved. {message}")),
            Err(message) => self.colors.error = Some(format!("{song}: not saved. {message}")),
        }
    }

    /// Sends the colours now (and the pictures are drawn with them).
    pub fn save_colors_now(&mut self) {
        if self.colors.dirty.take().is_none() {
            return;
        }
        let value = self.colors.own.to_value();
        self.colors.settled = value.clone();
        if let (Some(engine), Some(song)) = (&self.engine, &self.colors.song) {
            engine.save_colors(song, value);
        }
    }

    /// Saves a moment after the last change, once nothing is held down (a slider, the colour picker).
    pub fn save_colors_when_settled(&mut self, ctx: &egui::Context) {
        let Some(since) = self.colors.dirty else { return };
        if ctx.input(|i| i.pointer.any_down()) || since.elapsed() < SETTLE {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        self.save_colors_now();
    }

    /// The song's own colours its pictures are drawn with now: the sheet's while they are set there, else the saved.
    pub fn colors_for(&self, song: &Song) -> Option<Value> {
        if self.colors.song.as_deref() == Some(song.title.as_str()) && (self.colors.open || self.colors.dirty.is_some()) {
            self.colors.settled.clone()
        } else {
            song.colors.clone()
        }
    }

    /// The song the Look column shows: the sheet's while it is open, else the first selected one.
    pub fn shown_song(&self) -> Option<&Song> {
        match self.colors.song.as_ref().filter(|_| self.colors.open) {
            Some(title) => self.info.as_ref()?.songs.iter().find(|s| &s.title == title),
            None => self.picture_song(),
        }
    }

    /// The look the sheet shows the colours in: the one the Look column has chosen, else the default.
    pub fn colors_look(&self, info: &Info, song: &Song) -> String {
        let default = self.default_look(info);
        match self.mode {
            LookMode::Sets => self.set_shown(info).map_or(default, |(set, _)| set.look),
            LookMode::Story if self.story.is_known(info) => self.story.look_in(self.part).to_string(),
            LookMode::Pick if info.visuals.iter().any(|v| v.id == self.picked) => self.picked.clone(),
            LookMode::Fits => song.look.as_ref().map(|l| l.main.clone()).filter(|m| info.visuals.iter().any(|v| &v.id == m)).unwrap_or(default),
            _ => default,
        }
    }

    /// Where a look takes its colours from when the song has none of its own: the channel looks as Settings say (the
    /// cover's or the channel's), every other look the cover's.
    fn look_source(&self, info: &Info, look: &str) -> String {
        if info.visuals.iter().any(|v| v.id == look && v.emblem) { self.get_str(&["look", "emblem_colors"], "cover") } else { "cover".to_string() }
    }

    pub fn colors_sheet(&mut self, ui: &mut egui::Ui, area: Rect, window: Option<&eframe::Frame>) {
        let t = ui.ctx().animate_bool_with_time(egui::Id::unique("colors-sheet"), self.colors.open, 0.18);
        if t <= 0.0 {
            return;
        }
        let rect = Rect::from_min_max(egui::pos2(area.left() + area.width() * (1.0 - t), area.top()), area.max);
        egui::Area::new(egui::Id::unique("colors-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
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
                self.colors_body(ui, window);
            });
        });
    }

    fn colors_body(&mut self, ui: &mut egui::Ui, window: Option<&eframe::Frame>) {
        let Some(info) = self.info.clone() else { return };
        let titles: Vec<String> = info.songs.iter().map(|s| s.title.clone()).collect();
        let own_now = self.colors.own != Own::default();
        let recolored = self.colors.own.recolors();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Appearance").font(theme::semibold(theme::HEADING)).color(TEXT));
            ui.add_space(12.0);
            let current = self.colors.song.clone().unwrap_or_default();
            let index = titles.iter().position(|t| *t == current);
            if ui.add_enabled(index.is_some_and(|i| i > 0), egui::Button::new("‹")).on_hover_text("The song before").clicked()
                && let Some(i) = index
            {
                self.load_colors(&titles[i - 1]);
            }
            let mut pick = current.clone();
            egui::ComboBox::from_id_salt("colors-song").selected_text(&current).width(260.0).height(420.0).show_ui(ui, |ui| {
                for title in &titles {
                    ui.selectable_value(&mut pick, title.clone(), title);
                }
            });
            if pick != current {
                self.load_colors(&pick);
            }
            if ui.add_enabled(index.is_some_and(|i| i + 1 < titles.len()), egui::Button::new("›")).on_hover_text("The song after").clicked()
                && let Some(i) = index
            {
                self.load_colors(&titles[i + 1]);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if views::button(ui, "Close").on_hover_text("Esc").clicked() {
                    self.close_colors();
                }
                // Two steps: colours picked by hand are not lost to one stray click.
                let label = if self.colors.reset_asked { "Back to the look's?" } else { "Reset…" };
                let reset = ui.add_enabled_ui(own_now, |ui| views::button(ui, label)).inner;
                let reset = reset.on_hover_text(
                    "Forget all this song's own settings here: each look takes its own colors, cover size, cover brightness and vignette again, and Settings' reactions",
                );
                if reset.clicked() {
                    if self.colors.reset_asked {
                        self.colors.own = Own::default();
                        self.colors.changed();
                    } else {
                        self.colors.reset_asked = true;
                    }
                } else if self.colors.reset_asked && reset.clicked_elsewhere() {
                    self.colors.reset_asked = false;
                }
            });
        });
        ui.add_space(2.0);
        views::quiet(
            ui,
            if recolored {
                "This song's own colors, in every look it is made with. Saved as you change them."
            } else {
                "The look's own colors. Change any of them and they become this song's own, in every look it is made with."
            },
        );
        if let Some(error) = &self.colors.error {
            ui.label(RichText::new(error).font(theme::small()).color(ERROR));
        }
        ui.add_space(10.0);
        let Some(song) = self.colors.song.as_ref().and_then(|t| info.songs.iter().find(|s| &s.title == t)).cloned() else {
            views::quiet(ui, "No song to show.");
            return;
        };
        let look = self.colors_look(&info, &song);
        let room = ui.available_size();
        let controls_w = 336.0;
        let pic_w = (room.x - controls_w - 24.0).max(200.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(pic_w);
                // Under the picture: the moments, the badge and the reactions; the picture leaves them room.
                let h = (pic_w * 9.0 / 16.0).min(room.y - BELOW_PICTURE).max(60.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(h * 16.0 / 9.0, h), Sense::hover());
                let path = self.still(&song, &look, self.moment);
                let ready = self.ready.contains(&path).then_some(path.as_path());
                let failed = self.failed.contains(&path);
                let label = if failed { "This picture could not be made" } else { "Making the picture" };
                views::picture(ui, rect, ready, label, theme::R_PANEL, 0.0, !failed);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let title = format!("{} on {}", info.look_title(&look), song.title);
                    ui.allocate_ui_with_layout(
                        Vec2::new((ui.available_width() - 220.0).max(60.0), 20.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(egui::Label::new(RichText::new(&title).font(theme::small()).color(QUIET)).truncate())
                                .on_hover_text(format!("{title}. Another look: pick it in the Look column"));
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.set_max_width(210.0);
                        views::segmented(
                            ui,
                            &mut self.moment,
                            &[
                                (Moment::Calm, "calm", "A quiet part"),
                                (Moment::Groove, "groove", "A busy part"),
                                (Moment::Drop, "drop", "A few seconds into a drop"),
                            ],
                            true,
                        );
                    });
                });
                ui.add_space(16.0);
                self.badge_choice(ui, &info, &look, window);
                ui.add_space(16.0);
                self.reaction_controls(ui);
            });
            ui.add_space(24.0);
            ui.vertical(|ui| {
                ui.set_width(controls_w);
                egui::ScrollArea::vertical().id_salt("colors-controls").auto_shrink([false, false]).show(ui, |ui| {
                    self.colors_controls(ui, &info, &look);
                    ui.add_space(16.0);
                    self.cover_controls(ui, &info, &look);
                });
            });
        });
    }

    fn colors_controls(&mut self, ui: &mut egui::Ui, info: &Info, look: &str) {
        let Some(start) = self.colors.start.clone() else {
            views::quiet(ui, if self.colors.loading { "Reading the song's colors…" } else { "" });
            return;
        };
        let auto = self.look_source(info, look);
        let from = self.colors.own.from.clone().unwrap_or_else(|| auto.clone());
        heading(ui, "Start from");
        let mut options: Vec<(String, String, Vec<String>)> =
            vec![("cover".into(), "The cover".into(), start.cover.clone()), ("emblem".into(), "WaveForm's".into(), start.emblem.clone())];
        options.extend(start.palettes.iter().map(|(name, cols)| (name.clone(), capitalized(name), cols.clone())));
        let mut picked = None;
        egui::Grid::new("colors-from").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for (i, (id, name, cols)) in options.iter().enumerate() {
                let tip = match id.as_str() {
                    _ if *id == auto => "The look's own",
                    "cover" => "Taken from the song's cover",
                    "emblem" => "WaveForm's own cyan and violet",
                    _ => "One of the palettes the looks were made with",
                };
                if swatch_choice(ui, name, cols, *id == from).on_hover_text(tip).clicked() {
                    picked = Some(id.clone());
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        if let Some(id) = picked {
            self.colors.own.from = (id != auto).then_some(id);
            self.colors.changed();
        }

        ui.add_space(12.0);
        ui.spacing_mut().slider_width = 180.0;
        let mut hue = self.colors.own.hue;
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(90.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(RichText::new("Hue").color(TEXT))
            });
            ui.add(egui::Slider::new(&mut hue, -180.0..=180.0).step_by(1.0).suffix("°"))
                .on_hover_text("Turns every color round the color wheel; how light each one is stays as it is");
        });
        if hue != self.colors.own.hue {
            self.colors.own.hue = hue;
            self.colors.changed();
        }
        let shown = (self.colors.own.vivid * 100.0).round();
        let mut vivid = shown;
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(90.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(RichText::new("Vividness").color(TEXT))
            });
            ui.add(egui::Slider::new(&mut vivid, 0.0..=200.0).step_by(1.0).suffix(" %"))
                .on_hover_text("0 % is grey, 100 % as they are, 200 % twice as vivid (as far as the screen can show)");
        });
        if vivid != shown {
            self.colors.own.vivid = vivid / 100.0;
            self.colors.changed();
        }

        ui.add_space(12.0);
        heading(ui, "The five colors");
        let base = match from.as_str() {
            "cover" => &start.cover,
            "emblem" => &start.emblem,
            name => start.palettes.get(name).unwrap_or(&start.cover),
        };
        let tuned = self.colors.own.tune(base);
        // One row, dark to light: a click picks one by hand; × under one picked lets it follow the rest again.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (i, (name, short)) in STOP_NAMES.iter().zip(STOP_SHORT).enumerate() {
                let Some(hex) = tuned.get(i) else { break };
                ui.allocate_ui_with_layout(Vec2::new(62.0, 64.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.spacing_mut().interact_size = Vec2::new(54.0, 30.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut color = colors::color32(hex);
                    let before = color;
                    let picked = self.colors.own.stops[i].is_some();
                    let tip = if picked { format!("{name}: picked by hand ({hex})") } else { format!("{name} ({hex}): click to pick it by hand") };
                    egui::color_picker::color_edit_button_srgba(ui, &mut color, egui::color_picker::Alpha::Opaque).on_hover_text(tip);
                    if color != before {
                        self.colors.own.stops[i] = Some(colors::hex_of(color));
                        self.colors.changed();
                    }
                    if picked {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(format!("{short} ×")).font(theme::small()).color(TEXT))
                                    .small()
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            )
                            .on_hover_text("Not picked by hand: it follows the colors above again")
                            .clicked()
                        {
                            self.colors.own.stops[i] = None;
                            self.colors.changed();
                        }
                    } else {
                        ui.label(RichText::new(short).font(theme::small()).color(QUIET)).on_hover_text(*name);
                    }
                });
            }
        });
        // The looks were made with these lightnesses: picked by hand, a colour can go past them.
        let house = if start.lightness.len() == 5 { start.lightness.clone() } else { HOUSE_L.to_vec() };
        let bright = (0..5).any(|i| self.colors.own.stops[i].as_deref().is_some_and(|h| colors::lightness(h) > house[i] + 0.12));
        let light_back = tuned.first().is_some_and(|h| colors::lightness(h) > 0.30);
        if bright || light_back {
            ui.add_space(6.0);
            let words = if light_back {
                "A light background: the looks were made for a dark one, and may wash out or flash more."
            } else {
                "Brighter than the looks were made for: a video may flash more."
            };
            ui.add(egui::Label::new(RichText::new(words).font(theme::small()).color(CAUTION)).wrap());
        }
    }

    /// How much of the cover the looks that spread it behind them show, and the look's vignette (the owner, 2026-12-15:
    /// "most art is square and tops and bottoms get cut off a lot"): from filling the frame, as the looks were made, to
    /// the whole cover, its sides dark and its edges dissolving into them. And how bright that cover is (2026-12-16: "can
    /// cover art brightness settings be added to 'appearance' for styles that support it?").
    fn cover_controls(&mut self, ui: &mut egui::Ui, info: &Info, look: &str) {
        heading(ui, "The cover behind");
        let mut fit = self.colors.own.fit;
        ui.horizontal(|ui| {
            row_name(ui, "Size");
            ui.label(RichText::new("Fill").font(theme::small()).color(QUIET));
            ui.spacing_mut().slider_width = 130.0;
            let slider = ui.add(egui::Slider::new(&mut fit, 0.0..=1.0).step_by(0.05).show_value(false));
            slider.widget_info(|| egui::WidgetInfo::slider(true, fit, "Cover size"));
            let twice = slider.hovered() && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
            slider.on_hover_text("Fill: the cover fills the picture, its top and bottom cut, as the looks were made. Whole: all of the cover, its sides dark. Double-click: fill.");
            ui.label(RichText::new("Whole").font(theme::small()).color(QUIET));
            if twice {
                fit = 0.0;
            }
        });
        if fit != self.colors.own.fit {
            self.colors.own.fit = fit;
            self.colors.changed();
        }
        let mut brightness = self.colors.own.brightness;
        ui.horizontal(|ui| {
            row_name(ui, "Brightness");
            let help = "How bright the cover behind is: 100 % as the look has it, 0 % dark. Double-click: 100 %.";
            if views::percent_slider(ui, "Cover brightness", help, &mut brightness, 1.0, 150.0).1 {
                brightness = 1.0;
            }
        });
        if brightness != self.colors.own.brightness {
            self.colors.own.brightness = brightness;
            self.colors.changed();
        }
        let mut vignette = self.colors.own.vignette;
        ui.horizontal(|ui| {
            row_name(ui, "Vignette");
            let help = "How dark the picture's edges are: 100 % as the look has them, 0 % not darker at all. Double-click: 100 %.";
            if views::percent_slider(ui, "Vignette", help, &mut vignette, 1.0, 150.0).1 {
                vignette = 1.0;
            }
        });
        if vignette != self.colors.own.vignette {
            self.colors.own.vignette = vignette;
            self.colors.changed();
        }
        let note = if !info.visuals.iter().any(|v| v.id == look && v.backdrop) {
            "This look does not spread the cover behind it: the size and brightness show in the looks that do."
        } else if fit <= 0.0 {
            "The cover fills the picture: its top and bottom are cut."
        } else if fit >= 1.0 {
            "The whole cover, its sides dark."
        } else {
            "More of the cover, its sides dark."
        };
        let those: Vec<&str> = info.visuals.iter().filter(|v| v.backdrop).map(|v| v.title.as_str()).collect();
        views::quiet(ui, note).on_hover_text(format!("The looks that spread the cover behind them: {}", those.join(", ")));
    }

    /// How this song's picture reacts, in place of Settings' ("'How the picture reacts' settings should also be allowed
    /// per song under 'colors'", 2026-12-11): Settings' three sliders, each as Settings have it until it is moved, then
    /// this song's own; "Use Settings'" (or a double-click on the slider) gives it back to Settings.
    fn reaction_controls(&mut self, ui: &mut egui::Ui) {
        heading(ui, "How this song's picture reacts");
        for (i, (key, label, help)) in REACTIONS.iter().enumerate() {
            let settings = self.get_f64(&["react", key], 1.0);
            let own = self.colors.own.react[i];
            let mut value = own.unwrap_or(settings);
            let mut follow = false;
            ui.horizontal(|ui| {
                // The names in a column of their own, so the three sliders line up (the slider itself carries the name
                // for screen readers).
                let (rect, name) = ui.allocate_exact_size(Vec2::new(128.0, 24.0), Sense::hover());
                ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, *label, egui::FontId::proportional(theme::BODY), TEXT);
                name.on_hover_text(*help);
                let width = (ui.available_width() - 190.0).clamp(110.0, 240.0);
                let tip = format!("{help} Double-click: as in Settings ({:.0} %).", settings * 100.0);
                let (response, twice) = views::percent_slider(ui, label, &tip, &mut value, settings, width);
                if twice {
                    follow = true;
                } else if response.changed() {
                    self.colors.own.react[i] = Some((value * 100.0).round() / 100.0);
                    self.colors.changed();
                }
                if own.is_some() {
                    if views::button(ui, "Use Settings'").on_hover_text(format!("Back to Settings' {:.0} %", settings * 100.0)).clicked() {
                        follow = true;
                    }
                } else {
                    ui.label(RichText::new("as in Settings").font(theme::small()).color(QUIET));
                }
            });
            if follow && self.colors.own.react[i].is_some() {
                self.colors.own.react[i] = None;
                self.colors.changed();
            }
        }
    }

    /// What this song has in its middle: as in Settings (Settings' badge in the looks made round a badge, the cover in
    /// the others), or in every look the song's cover, WaveForm's badge or a picture (the owner, 2026-12-15).
    fn badge_choice(&mut self, ui: &mut egui::Ui, info: &Info, look: &str, window: Option<&eframe::Frame>) {
        heading(ui, "In the middle");
        let badge = self.colors.own.badge.clone();
        let file_name = |path: &str| std::path::Path::new(path).file_name().map_or(path.to_string(), |n| n.to_string_lossy().to_string());
        let shown = match badge.as_deref() {
            None => "As in Settings".to_string(),
            Some("cover") => "The song's cover".to_string(),
            Some("waveform") => "WaveForm's badge".to_string(),
            Some(path) => file_name(path),
        };
        let mut picked: Option<Option<String>> = None;
        let mut choose_file = false;
        // A logo with an equalizer printed above and below its name (Settings' logo, as the engine read it, or a picture
        // chosen for this song) can have its bars play this song's music. Off unless turned on here: the layout is one
        // badge's (the StaticTrapeze badge), and the engine plays it only for a badge that has the bars.
        let bars = match badge.as_deref() {
            None => info.badge_has_equalizer,
            Some("cover") | Some("waveform") => false,
            Some(_) => true,
        };
        let mut equalizer = self.colors.own.equalizer;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("colors-badge").selected_text(&shown).width(200.0).show_ui(ui, |ui| {
                let settings = self.get_str(&["look", "badge"], "");
                let theirs = if settings.is_empty() { "WaveForm's badge".to_string() } else { file_name(&settings) };
                if ui
                    .selectable_label(badge.is_none(), "As in Settings")
                    .on_hover_text(format!("Settings' logo ({theirs}) in the looks made round a logo, the cover in the others"))
                    .clicked()
                {
                    picked = Some(None);
                }
                if ui
                    .selectable_label(badge.as_deref() == Some("cover"), "The song's cover")
                    .on_hover_text("Its cover in the middle of every look, as it is")
                    .clicked()
                {
                    picked = Some(Some("cover".into()));
                }
                if ui
                    .selectable_label(badge.as_deref() == Some("waveform"), "WaveForm's badge")
                    .on_hover_text("WaveForm's own badge in every look, whatever Settings have")
                    .clicked()
                {
                    picked = Some(Some("waveform".into()));
                }
                let own_file = badge.as_deref().is_some_and(|b| b != "cover" && b != "waveform");
                if ui
                    .selectable_label(own_file, "A picture…")
                    .on_hover_text("A picture of your own in every look for this song: a round one fits best (PNG, JPG)")
                    .clicked()
                {
                    choose_file = true;
                }
            });
            if bars {
                ui.add_space(12.0);
                views::toggle(ui, &mut equalizer, "Play its equalizer")
                    .on_hover_text("The bars printed above and below the logo's name light up with this song's music, in the looks made round a logo");
                ui.label(RichText::new(if equalizer { "Its bars play the music" } else { "Play its equalizer" }).color(TEXT));
            }
        });
        if equalizer != self.colors.own.equalizer {
            self.colors.own.equalizer = equalizer;
            self.colors.changed();
        }
        if choose_file
            && let Some(file) =
                views::dialog(window).set_title("The picture in the middle").add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file()
        {
            picked = Some(Some(file.display().to_string()));
        }
        if let Some(choice) = picked
            && choice != self.colors.own.badge
        {
            self.colors.own.badge = choice;
            self.colors.changed();
        }
        let channel = info.visuals.iter().any(|v| v.id == look && v.emblem);
        let note = match badge.as_deref() {
            Some(path) if path != "cover" && path != "waveform" && !std::path::Path::new(path).is_file() => {
                ui.label(RichText::new("That picture is not there any more: WaveForm's badge is used.").font(theme::small()).color(CAUTION));
                None
            }
            None if !channel => Some("This look keeps the song's cover in the middle unless a logo is picked here."),
            _ => None,
        };
        if let Some(note) = note {
            views::quiet(ui, note);
        }
    }
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::semibold(theme::BODY)).color(TEXT));
    ui.add_space(2.0);
}

/// A row's name, in a column as wide as Hue's and Vividness's, so the sliders line up.
fn row_name(ui: &mut egui::Ui, text: &str) {
    ui.allocate_ui_with_layout(Vec2::new(90.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(RichText::new(text).color(TEXT)));
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// One place the colours can start from: its five colours and its name; the one in force is outlined.
fn swatch_choice(ui: &mut egui::Ui, name: &str, cols: &[String], selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(160.0, 24.0), Sense::click());
    let painter = ui.painter();
    let fill = if response.is_pointer_button_down_on() {
        theme::PRESSED
    } else if response.hovered() {
        theme::HOVER
    } else {
        theme::RAISED
    };
    painter.rect_filled(rect, theme::R_CONTROL, fill);
    let stroke = if selected { Stroke::new(1.5, CYAN) } else { Stroke::new(1.0, if response.hovered() { theme::HAIRLINE_HOVER } else { HAIRLINE }) };
    painter.rect_stroke(rect, theme::R_CONTROL, stroke, StrokeKind::Inside);
    let chip = Vec2::new(11.0, 14.0);
    for (k, hex) in cols.iter().take(5).enumerate() {
        let at = egui::pos2(rect.left() + 6.0 + k as f32 * chip.x, rect.center().y - chip.y / 2.0);
        painter.rect_filled(Rect::from_min_size(at, chip), 0.0, colors::color32(hex));
    }
    let text_left = rect.left() + 6.0 + 5.0 * chip.x + 8.0;
    painter.text(egui::pos2(text_left, rect.center().y), Align2::LEFT_CENTER, name, theme::small(), if selected { TEXT } else { QUIET });
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, RawInput};

    fn app() -> App {
        let mut app = App::for_test();
        app.info = Some(Info {
            songs: vec![Song { title: "A".into(), ..Default::default() }, Song { title: "B".into(), ..Default::default() }],
            visuals: vec![crate::model::Visual { id: "emblem".into(), title: "Emblem".into(), kind: "default".into(), emblem: true, ..Default::default() }],
            default: "emblem".into(),
            ..Default::default()
        });
        app.mode = LookMode::Default;
        app
    }

    fn frame(app: &mut App, ctx: &egui::Context) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1180.0, 760.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.colors_sheet(ui, Rect::from_min_size(Pos2::new(320.0, 60.0), Vec2::new(860.0, 660.0)), None));
        out.textures_delta.clear();
    }

    /// The sheet draws while the engine reads the song, and with everything it can show: a source, a turn, colours picked
    /// by hand brighter than the looks were made for.
    #[test]
    fn the_sheet_draws_in_every_state() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = app();
        app.open_colors();
        assert_eq!(app.colors.song.as_deref(), Some("A"));
        for _ in 0..3 {
            frame(&mut app, &ctx);
        }
        let five = |c: &str| vec![c.to_string(); 5];
        app.colors.start = Some(Palettes {
            cover: five("#334455"),
            emblem: five("#7744aa"),
            palettes: [("ember".to_string(), five("#aa4411"))].into(),
            lightness: HOUSE_L.to_vec(),
            ..Default::default()
        });
        app.colors.own = Own {
            from: Some("ember".into()),
            hue: 40.0,
            vivid: 1.4,
            stops: [Some("#ffffff".into()), None, None, None, None],
            badge: Some("cover".into()),
            equalizer: false,
            react: [Some(0.5), None, Some(0.0)],
            fit: 0.6,
            vignette: 1.5,
            brightness: 0.7,
        };
        for _ in 0..3 {
            frame(&mut app, &ctx);
        }
    }

    /// The pictures follow the sheet while it is open, and the saved colours once it is closed.
    #[test]
    fn the_pictures_take_the_colours_set_here_once_they_settle() {
        let mut app = app();
        app.open_colors();
        let song = app.info.as_ref().unwrap().songs[0].clone();
        app.colors.own.hue = 30.0;
        app.colors.changed();
        assert_eq!(app.colors_for(&song), None, "not while it is still changing");
        app.save_colors_now();
        assert_eq!(Own::key(app.colors_for(&song).as_ref()), Own::key(Some(&serde_json::json!({"hue": 30.0}))));
        app.close_colors();
        assert_eq!(app.colors_for(&song), None, "closed: the saved ones (none yet in this list)");
        // Back to the look's own source: no source of the song's own.
        assert_eq!(app.look_source(app.info.as_ref().unwrap(), "emblem"), "cover");
    }
}
