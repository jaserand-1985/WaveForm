//! The window's parts, one file each, and the few drawn widgets egui does not have in this style:
//! the segmented control, the primary button, the switch, tiles and the progress bar.

pub mod colors;
pub mod drops;
pub mod live;
pub mod looks;
pub mod lyric_timing;
pub mod lyrics;
pub mod problems;
pub mod run;
pub mod settings;
pub mod songs;

use std::path::Path;

use eframe::egui::{self, Align2, Color32, CornerRadius, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, epaint::Vertex};

/// Pictures drawn smaller than their file (a 640 px still as a 150 px tile, the 256 px icon at 28 px) are scaled
/// with mipmaps: thin rings and bars stay smooth instead of jagged and flickering.
pub const SMOOTH: egui::TextureOptions = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));

use crate::theme::{self, HAIRLINE, HAIRLINE_HOVER, HOVER, PRESSED, QUIET, R_CONTROL, R_PANEL, RAISED, TEXT, VIOLET};

pub fn file_uri(path: &Path) -> String {
    // file:///D:/... : with two slashes egui reads a Windows path as a network share.
    format!("file:///{}", path.display().to_string().replace('\\', "/"))
}

/// A keyboard focus ring (violet, outside the shape).
fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(2.0), radius + 2, Stroke::new(1.5, VIOLET), StrokeKind::Outside);
    }
}

/// One choice of a few, as a row of equal segments. Returns true when the choice changed.
///
/// The segments' Ids come from the row's own (an automatic Id, unique to where the row is). They came from the Ui's
/// scope, which sibling Uis share in egui: the Render column's Quality row had the Ids of the Look column's mode row
/// beside it, and the Look column, drawn later, took the first three segments' clicks and names ("i can only mouse
/// select ones to the right of selected"). The test `screen` in main.rs clicks every one.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str, &str)], enabled: bool) -> bool {
    let height = 32.0;
    let width = ui.available_width();
    let (outer, row) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect(outer, R_CONTROL, theme::BG, Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    let seg = (width - 4.0) / options.len() as f32;
    let mut changed = false;
    for (i, (option, label, tip)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(outer.left() + 2.0 + seg * i as f32, outer.top() + 2.0), Vec2::new(seg, height - 4.0));
        let id = row.id.with(("segment", i));
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let mut response = ui.interact(rect, id, sense);
        if !tip.is_empty() {
            response = response.on_hover_text(*tip);
        }
        let selected = *option == *value;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, *label));
        let hot = ui.ctx().animate_bool_with_time(id, selected, theme::EASE);
        let fill = if response.is_pointer_button_down_on() {
            PRESSED
        } else if response.hovered() && !selected {
            HOVER.gamma_multiply(0.8)
        } else {
            RAISED.gamma_multiply(hot)
        };
        ui.painter().rect_filled(rect, R_CONTROL - 1, fill);
        if selected {
            ui.painter().rect_stroke(rect, R_CONTROL - 1, Stroke::new(1.0, HAIRLINE_HOVER), StrokeKind::Inside);
        }
        let color = if !enabled {
            QUIET.gamma_multiply(0.6)
        } else if selected || response.hovered() {
            TEXT
        } else {
            QUIET
        };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, *label, egui::FontId::proportional(theme::BODY), color);
        focus_ring(ui, &response, R_CONTROL);
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
    }
    changed
}

/// A row of cells with two lines each, a name and what it holds, one of them chosen: a story's parts. The hint is the
/// cell's tooltip, and a quiet cell has nothing of its own. True: a cell was clicked, the chosen one too.
pub fn cells(ui: &mut Ui, chosen: &mut usize, cells: &[(&str, String, bool)], tips: &[String]) -> bool {
    let (outer, row) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
    ui.painter().rect(outer, R_CONTROL, theme::BG, Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    let wide = (outer.width() - 4.0) / cells.len() as f32;
    let mut clicked = false;
    for (i, (name, holds, own)) in cells.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(outer.left() + 2.0 + wide * i as f32, outer.top() + 2.0), Vec2::new(wide, outer.height() - 4.0));
        let response = ui.interact(rect, row.id.with(("cell", i)), Sense::click()).on_hover_text(&tips[i]);
        let selected = *chosen == i;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, format!("{name}: {holds}")));
        let hot = ui.ctx().animate_bool_with_time(response.id, selected, theme::EASE);
        let fill = if response.hovered() && !selected { HOVER.gamma_multiply(0.8) } else { RAISED.gamma_multiply(hot) };
        ui.painter().rect_filled(rect, R_CONTROL - 1, fill);
        if selected {
            ui.painter().rect_stroke(rect, R_CONTROL - 1, Stroke::new(1.0, HAIRLINE_HOVER), StrokeKind::Inside);
        }
        let (bright, words) = (selected || response.hovered(), ui.painter().with_clip_rect(rect.shrink(3.0).intersect(ui.clip_rect())));
        words.text(rect.center_top() + Vec2::new(0.0, 4.0), Align2::CENTER_TOP, *name, theme::small(), if bright { TEXT } else { QUIET });
        let color = if *own { theme::CYAN } else { QUIET.gamma_multiply(0.7) };
        words.text(rect.center_bottom() - Vec2::new(0.0, 4.0), Align2::CENTER_BOTTOM, holds, theme::small(), color);
        focus_ring(ui, &response, R_CONTROL);
        if response.clicked() {
            *chosen = i;
            clicked = true;
        }
    }
    clicked
}

/// The one large accent button of a view (Render). A soft glow under it; quiet when disabled.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool, danger: bool) -> Response {
    accent_button_sized(ui, Vec2::new(ui.available_width(), 44.0), text, 16.0, enabled, danger)
}

/// The same accent button at the size of its words (Install now in the update banner).
pub fn accent_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let width = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), theme::semibold(14.0), TEXT).size().x) + 36.0;
    accent_button_sized(ui, Vec2::new(width, 32.0), text, 14.0, enabled, false)
}

fn accent_button_sized(ui: &mut Ui, size: Vec2, text: &str, font: f32, enabled: bool, danger: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let painter = ui.painter();
    let hover = ui.ctx().animate_bool_with_time(response.id, enabled && response.hovered(), theme::EASE);
    if enabled {
        let base = if danger { RAISED } else { VIOLET };
        let glow = if danger { Color32::TRANSPARENT } else { VIOLET.gamma_multiply(0.10 + 0.08 * hover) };
        for k in 1..=4 {
            painter.rect_filled(rect.expand(k as f32 * 2.0).translate(Vec2::new(0.0, 3.0)), R_PANEL + k * 2, glow.gamma_multiply(1.0 / k as f32));
        }
        let fill = if response.is_pointer_button_down_on() { base.gamma_multiply(0.78) } else { base.lerp_to_gamma(Color32::WHITE, 0.12 * hover) };
        painter.rect(rect, R_PANEL, fill, Stroke::new(1.0, if danger { theme::ERROR.gamma_multiply(0.7) } else { VIOLET }), StrokeKind::Inside);
    } else {
        painter.rect(rect, R_PANEL, RAISED, Stroke::new(1.0, HAIRLINE), StrokeKind::Inside);
    }
    let color = if !enabled {
        QUIET
    } else if danger {
        theme::ERROR
    } else {
        Color32::WHITE
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, text, theme::semibold(font), color);
    focus_ring(ui, &response, R_PANEL);
    response
}

/// An on/off switch. Returns its response; `changed()` is set when it was flipped.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let size = Vec2::new(38.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
    let t = ui.ctx().animate_bool_with_time(response.id, *on, theme::EASE);
    // On is light, off is dark: the accent stays for the few things the plan gives it.
    let track = RAISED.lerp_to_gamma(theme::QUIET, t);
    let stroke = if response.hovered() { HAIRLINE_HOVER } else { HAIRLINE };
    ui.painter().rect(rect, CornerRadius::same(11), track, Stroke::new(1.0, stroke), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter().circle_filled(
        Pos2::new(x, rect.center().y),
        8.0,
        if response.is_pointer_button_down_on() {
            HAIRLINE_HOVER
        } else if t > 0.5 {
            theme::BG
        } else {
            TEXT
        },
    );
    focus_ring(ui, &response, 11);
    response
}

/// A soft placeholder with a slow shimmer, while a picture is on its way.
pub fn placeholder(ui: &Ui, rect: Rect, name: &str, radius: u8) {
    let painter = ui.painter();
    painter.rect_filled(rect, radius, RAISED);
    let t = (ui.input(|i| i.time) as f32 * 0.35).fract();
    let band = rect.width() * 0.45;
    let x = rect.left() - band + (rect.width() + band * 2.0) * t;
    let clip = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
    let shine = Color32::from_white_alpha(9);
    let mut mesh = Mesh::default();
    for (dx, color) in [(0.0, Color32::TRANSPARENT), (band * 0.5, shine), (band, Color32::TRANSPARENT)] {
        let idx = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex { pos: Pos2::new(x + dx, rect.top()), uv: Pos2::ZERO, color });
        mesh.vertices.push(Vertex { pos: Pos2::new(x + dx, rect.bottom()), uv: Pos2::ZERO, color });
        if idx > 0 {
            mesh.add_triangle(idx - 2, idx - 1, idx);
            mesh.add_triangle(idx - 1, idx, idx + 1);
        }
    }
    clip.add(Shape::mesh(mesh));
    if !name.is_empty() {
        painter.text(rect.center(), Align2::CENTER_CENTER, name, theme::small(), QUIET);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
}

/// A picture, or while it is on its way (`waiting`) its shimmering placeholder, or a still blank one
/// when none will come (no cover, a picture that failed): only waiting repaints.
pub fn picture(ui: &Ui, rect: Rect, path: Option<&Path>, name: &str, radius: u8, dim: f32, waiting: bool) {
    match path {
        Some(path) => {
            let tint = Color32::WHITE.gamma_multiply(1.0 - dim);
            egui::Image::from_uri(file_uri(path)).texture_options(SMOOTH).corner_radius(radius).tint(tint).show_loading_spinner(false).paint_at(ui, rect);
        }
        None if waiting => placeholder(ui, rect, name, radius),
        None => {
            ui.painter().rect_filled(rect, radius, RAISED);
            if !name.is_empty() {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, theme::small(), QUIET);
            }
        }
    }
}

/// A gallery tile: the picture (16:9) and the visual's name under it. Of two pictures each shows its half: a set before
/// a drop and in it.
#[allow(clippy::too_many_arguments)]
pub fn tile(ui: &mut Ui, width: f32, pictures: &[Option<&Path>], name: &str, selected: bool, dim: f32, enabled: bool, waiting: bool) -> Response {
    let pic_h = (width * 9.0 / 16.0).round();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, pic_h + 24.0), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, name));
    let pic = Rect::from_min_size(rect.min, Vec2::new(width, pic_h));
    let sel = ui.ctx().animate_bool_with_time(response.id, selected, theme::EASE);
    if sel > 0.0 {
        for k in 1..=3 {
            ui.painter().rect_filled(pic.expand(k as f32 * 2.5), R_PANEL + k * 2, VIOLET.gamma_multiply(0.07 * sel / k as f32));
        }
    }
    if pictures.len() == 4 {
        // A storyboard: the pictures whole, two by two.
        let size = (pic.size() - Vec2::splat(2.0)) / 2.0;
        for (k, path) in pictures.iter().enumerate() {
            let at = pic.min + Vec2::new((k % 2) as f32, (k / 2) as f32) * (size + Vec2::splat(2.0));
            picture(ui, Rect::from_min_size(at, size), *path, "", 3, dim, waiting);
        }
    } else {
        picture(ui, pic, pictures.first().copied().flatten(), "", R_PANEL, dim, waiting);
    }
    if let (Some(&second), 2) = (pictures.get(1), pictures.len()) {
        let half = Rect::from_min_max(Pos2::new(pic.center().x, pic.top()), pic.max);
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(pic));
        right.set_clip_rect(half.intersect(ui.clip_rect()));
        picture(&right, pic, second, "", R_PANEL, dim, waiting);
        ui.painter().vline(half.left(), pic.y_range(), Stroke::new(1.0, TEXT.gamma_multiply(0.5)));
    }
    let hovered = enabled && response.hovered();
    let stroke = if selected {
        Stroke::new(2.0, VIOLET.gamma_multiply(sel.max(0.4)))
    } else if response.is_pointer_button_down_on() {
        Stroke::new(1.5, TEXT)
    } else if hovered {
        Stroke::new(1.0, theme::QUIET)
    } else {
        Stroke::new(1.0, HAIRLINE)
    };
    ui.painter().rect_stroke(pic, R_PANEL, stroke, StrokeKind::Inside);
    let color = if dim > 0.3 {
        QUIET.gamma_multiply(0.7)
    } else if selected || hovered {
        TEXT
    } else {
        QUIET
    };
    ui.painter().text(Pos2::new(pic.left() + 2.0, pic.bottom() + 5.0), Align2::LEFT_TOP, name, theme::small(), color);
    focus_ring(ui, &response, R_PANEL);
    response
}

/// The progress bar: a violet to cyan gradient on a dark track.
pub fn progress_bar(ui: &mut Ui, fraction: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 4, theme::BG);
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.0 {
        return;
    }
    let fill = Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * f, rect.bottom()));
    let mut mesh = Mesh::default();
    let steps = 12;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = egui::lerp(fill.left()..=fill.right(), t);
        let color = theme::accent_at(t * f);
        mesh.colored_vertex(Pos2::new(x, fill.top()), color);
        mesh.colored_vertex(Pos2::new(x, fill.bottom()), color);
        if s > 0 {
            let i = (s * 2) as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i, i + 1);
        }
    }
    // Rounded ends: clip the gradient to the bar's shape by drawing it in a rounded clip.
    ui.painter().with_clip_rect(fill.intersect(ui.clip_rect())).add(Shape::mesh(mesh));
    ui.painter().rect_stroke(rect, 4, Stroke::new(1.0, theme::BG), StrokeKind::Outside);
}

/// A quiet small line of text.
pub fn quiet(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).font(theme::small()).color(QUIET))
}

/// A button that stands out without being the main action (Open folder): cyan outline and words on a cyan wash
/// that deepens on hover and more when pressed.
pub fn bright_button(ui: &mut Ui, text: &str) -> Response {
    let font = theme::semibold(13.0);
    let width = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x) + 28.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hover = ui.ctx().animate_bool_with_time(response.id, response.hovered(), theme::EASE);
    let wash = if response.is_pointer_button_down_on() { 0.45 } else { 0.16 + 0.16 * hover };
    let painter = ui.painter();
    painter.rect(rect, R_CONTROL, RAISED.lerp_to_gamma(theme::CYAN, wash), Stroke::new(1.0, theme::CYAN), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, theme::CYAN.lerp_to_gamma(Color32::WHITE, 0.35 + 0.4 * hover));
    focus_ring(ui, &response, R_CONTROL);
    response
}

/// A small secondary button.
/// A file dialog, in front of the window when there is one (none in the tests, which draw the screen without a window).
pub fn dialog(window: Option<&eframe::Frame>) -> rfd::FileDialog {
    match window {
        Some(window) => rfd::FileDialog::new().set_parent(window),
        None => rfd::FileDialog::new(),
    }
}

/// One of the reactions (colors::REACTIONS) as a percentage: 0–200 % in steps of 5 %, `width` wide, with a mark on the
/// rail at `mark` (where a double-click takes it: 100 % in Settings, Settings' value in a song's Colors sheet). It is
/// named `label` for screen readers and the screen tests; the name shown beside it is a label of its own. `value`
/// follows the pointer; the caller keeps it. Also returns whether it was double-clicked (to go back to the mark): egui's
/// slider senses drags only, so its response never says so, and "Double-click a slider for 100 %" in Settings did
/// nothing on the rail until the screen tests clicked it (2026-12-11).
pub fn percent_slider(ui: &mut Ui, label: &str, help: &str, value: &mut f64, mark: f64, width: f32) -> (Response, bool) {
    ui.spacing_mut().slider_width = width;
    let response = ui.add(
        egui::Slider::new(value, 0.0..=2.0)
            .step_by(0.05)
            .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
            .custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)),
    );
    let (enabled, now) = (ui.is_enabled(), *value);
    let thick = ui.text_style_height(&egui::TextStyle::Body).max(ui.spacing().interact_size.y);
    // Named on the rail, the node egui made for the slider: named on the whole response (rail and value box), the node
    // took the value box's room too, and a point on it was no longer that value on the rail.
    let mut rail = response.clone();
    rail.rect = Rect::from_center_size(Pos2::new(response.rect.left() + width / 2.0, response.rect.center().y), Vec2::new(width, thick));
    rail.widget_info(|| egui::WidgetInfo::slider(enabled, now, label));
    // The mark where egui puts the handle for that value.
    let inset = slider_inset(ui.style(), thick);
    let x = response.rect.left() + inset + (width - 2.0 * inset) * (mark.clamp(0.0, 2.0) / 2.0) as f32;
    ui.painter().vline(x, (response.rect.bottom() - 2.0)..=(response.rect.bottom() + 2.0), Stroke::new(1.5, QUIET));
    let twice = response.hovered() && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
    (response.on_hover_text(help), twice)
}

/// How far in from each end of a slider `thick` high its handle's centre travels (egui's SliderGeometry: the
/// handle's radius, the thickness / 2.5, times the aspect ratio of a square handle; egui's own handle is 0.75 wide).
pub fn slider_inset(style: &egui::Style, thick: f32) -> f32 {
    match style.visuals.handle_shape {
        egui::style::HandleShape::Circle => thick / 2.5,
        egui::style::HandleShape::Rect { aspect_ratio } => thick / 2.5 * aspect_ratio,
    }
}

pub fn button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(egui::RichText::new(text).font(theme::small())).min_size(Vec2::new(0.0, 26.0)))
}

/// A small amber "!" on a button's top right corner: something behind it wants a look (drops not checked by ear,
/// lyric lines whose timing is doubted).
pub fn alert_mark(ui: &Ui, button: Rect) {
    let c = button.right_top() + Vec2::new(-2.0, 2.0);
    let p = ui.painter();
    p.circle(c, 6.5, theme::CAUTION, Stroke::new(1.5, theme::BG));
    p.text(c + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, "!", egui::FontId::proportional(10.0), theme::BG);
}
