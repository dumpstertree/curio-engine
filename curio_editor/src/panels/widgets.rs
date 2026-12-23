//! The pieces every pane is built from: header strips, icon buttons, tree rows and name/value rows.

use crate::icons::{self, Icon};
use crate::theme;
use eframe::egui::{self, Align, Color32, Layout, Rect, Response, RichText, Sense, Stroke, TextStyle, TextWrapMode, Ui, UiBuilder, WidgetText};

pub const HEADER_HEIGHT: f32 = 28.0;
pub const ROW_HEIGHT: f32 = 22.0;
pub const FIELD_HEIGHT: f32 = 18.0;
const INDENT: f32 = 16.0;
const ICON: f32 = 15.0;
const MARGIN: f32 = 9.0;

/// The strip at the top of a pane, filled with the accent while the pane is `focused`.
pub fn header(ui: &mut Ui, focused: bool, add_contents: impl FnOnce(&mut Ui)) {
    let (bg, fg) = if focused { (theme::ACCENT, theme::BG_PRIMARY) } else { (theme::BG_SECONDARY, theme::ACCENT) };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, bg);
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0_f32, theme::LINE));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(5.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = 3.0;
    child.spacing_mut().interact_size.y = 20.0;
    child.spacing_mut().button_padding.y = 1.0;
    theme::tint(&mut child, bg, fg);
    add_contents(&mut child);
}

/// The part of a pane under its header: scrolling is up to the caller.
pub fn body(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(0, 5))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add_contents(ui);
        });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(text).truncate().selectable(false));
}

/// Fills the rest of a header from its right edge.
pub fn right(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add_contents);
}

pub fn icon(ui: &mut Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(ICON), Sense::hover());
    icons::paint(ui.painter(), rect, icon, color);
}

/// Marks what a linked design keeps up to date, or did until it was `gone` from there.
pub fn link_mark(ui: &mut Ui, gone: bool) {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(12.0), Sense::hover());
    let (color, text) = if gone { (theme::RED, "From a linked design, but no longer in it") } else { (theme::CREAM, "From a linked design, which updates it") };
    icons::paint(ui.painter(), rect, Icon::Link, color);
    response.on_hover_text(text);
}

/// Marks a name whose file has unsaved changes.
pub fn unsaved_dot(ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(8.0, ICON), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, theme::CREAM);
    response.on_hover_text("Unsaved changes");
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    icon_button_sized(ui, icon, tooltip, egui::vec2(26.0, 22.0), false)
}

/// An icon button that stays lit while `on`.
pub fn icon_toggle(ui: &mut Ui, icon: Icon, tooltip: &str, on: bool) -> Response {
    icon_button_sized(ui, icon, tooltip, egui::vec2(26.0, 22.0), on)
}

/// For rows, where the full size would push them apart.
pub fn small_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    icon_button_sized(ui, icon, tooltip, egui::vec2(19.0, 18.0), false)
}

fn icon_button_sized(ui: &mut Ui, icon: Icon, tooltip: &str, size: egui::Vec2, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let color = text_color(ui);
    let color = if on {
        ui.painter().rect_filled(rect, 2.0, color);
        ui.visuals().widgets.noninteractive.weak_bg_fill
    } else {
        color
    };
    if response.hovered() {
        ui.painter()
            .rect_stroke(rect, 2.0, Stroke::new(1.0_f32, text_color(ui)), egui::StrokeKind::Inside);
    }
    let side = if size.y < 20.0 { 12.0 } else { ICON };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), egui::Vec2::splat(side)), icon, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    response.on_hover_text(tooltip)
}

/// An icon that opens a menu.
pub fn icon_menu(ui: &mut Ui, icon: Icon, tooltip: &str, add_contents: impl FnOnce(&mut Ui)) {
    let button = egui::Button::new("").min_size(egui::vec2(26.0, 22.0));
    let response = egui::menu::menu_custom_button(ui, button, add_contents).response;
    icons::paint(ui.painter(), Rect::from_center_size(response.rect.center(), egui::Vec2::splat(ICON)), icon, text_color(ui));
    response.on_hover_text(tooltip);
}

/// A word in a header that switches what the pane shows, underlined while `on`.
pub fn tab(ui: &mut Ui, text: &str, on: bool) -> Response {
    let color = text_color(ui);
    let color = if on { color } else { color.gamma_multiply(0.65) };
    let response = ui.add(
        egui::Button::new(RichText::new(text).color(color))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
    );
    if on {
        let y = response.rect.bottom() - 1.0;
        ui.painter()
            .hline(response.rect.x_range().shrink(7.0), y, Stroke::new(2.0_f32, color));
    }
    response
}

fn text_color(ui: &Ui) -> Color32 {
    ui.visuals()
        .override_text_color
        .unwrap_or(theme::TEXT_PRIMARY)
}

/// A row in any tree: a vertical line for each level above it, an arrow when it can open (`open`), then `add_contents`.
/// Returns the row's response and whether its arrow was clicked. Rows only join up with no spacing between them.
pub fn tree_row(ui: &mut Ui, id: impl std::hash::Hash, depth: usize, selected: bool, open: Option<bool>, add_contents: impl FnOnce(&mut Ui)) -> (Response, bool) {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), ROW_HEIGHT));
    let id = ui.id().with(id);
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if selected {
        ui.painter().rect_filled(rect, 0.0, theme::BG_ACTIVE);
    } else if response.contains_pointer() {
        ui.painter().rect_filled(rect, 0.0, theme::BG_HOVER);
    }

    let line = Stroke::new(1.0_f32, if selected { theme::ACCENT } else { theme::LINE });
    let left = rect.left() + MARGIN + 5.0;
    for level in 0..depth {
        ui.painter()
            .vline(left + level as f32 * INDENT, rect.y_range(), line);
    }

    let arrow = egui::pos2(left + depth as f32 * INDENT, rect.center().y);
    let mut toggled = false;
    if let Some(open) = open {
        let hit = ui.interact(Rect::from_center_size(arrow, egui::Vec2::splat(INDENT)), id.with("arrow"), Sense::click());
        toggled = hit.clicked();
        let color = if hit.hovered() { theme::ACCENT } else { theme::TEXT_SECONDARY };
        let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        icons::paint(ui.painter(), Rect::from_center_size(arrow, egui::Vec2::splat(10.0)), icon, color);
    }

    let content = Rect::from_min_max(egui::pos2(arrow.x + 10.0, rect.top()), egui::pos2(rect.right() - MARGIN, rect.bottom()));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add_contents(&mut child);
    (response, toggled)
}

/// Buttons over the right end of a row, for while the pointer is on it.
pub fn row_actions(ui: &mut Ui, row: Rect, selected: bool, count: usize, add_contents: impl FnOnce(&mut Ui)) {
    let width = count as f32 * 19.0 + 8.0;
    let rect = Rect::from_min_max(egui::pos2(row.right() - width, row.top()), row.max);
    ui.painter()
        .rect_filled(rect, 0.0, if selected { theme::BG_ACTIVE } else { theme::BG_HOVER });
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 0.0;
    child.visuals_mut().override_text_color = Some(theme::TEXT_SECONDARY);
    add_contents(&mut child);
}

/// A name inside a row, cut short with dots when it does not fit.
pub fn row_label(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(
        egui::Label::new(RichText::new(text).color(color))
            .selectable(false)
            .truncate(),
    );
}

/// A cream section name with an icon, and a line above it unless it is the `first`.
pub fn section(ui: &mut Ui, icon_kind: Option<Icon>, text: &str, first: bool, add_right: impl FnOnce(&mut Ui)) {
    if !first {
        ui.add_space(4.0);
        rule(ui);
    }
    row(ui, |ui| {
        if let Some(icon_kind) = icon_kind {
            icon(ui, icon_kind, theme::CREAM);
        }
        right(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            add_right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| row_label(ui, text, theme::CREAM));
        });
    });
}

pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0_f32, theme::BORDER));
}

/// One line of a pane, with its side margins.
pub fn row(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), ROW_HEIGHT));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(MARGIN, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    // so fields and buttons fit inside the row
    child.spacing_mut().interact_size.y = FIELD_HEIGHT;
    child.spacing_mut().button_padding.y = 0.0;
    add_contents(&mut child);
}

pub fn note(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(MARGIN as i8, 2))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
        });
}

/// A name on the left and widgets laid out from the right.
pub fn field(ui: &mut Ui, name: &str, name_color: Color32, add_value: impl FnOnce(&mut Ui)) {
    row(ui, |ui| {
        let name_width = (ui.available_width() * 0.36).clamp(56.0, 160.0);
        ui.allocate_ui_with_layout(egui::vec2(name_width, ROW_HEIGHT), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(name_width);
            row_label(ui, name, name_color);
        });
        right(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            add_value(ui);
        });
    });
}

/// A text field that returns its text once editing ends with a change. What is typed lives in egui until then.
pub fn text_field(ui: &mut Ui, id: egui::Id, value: &str) -> Option<String> {
    let mut draft = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.to_string());
    let response = ui.add(
        egui::TextEdit::singleline(&mut draft)
            .id(id)
            .margin(egui::Margin::symmetric(4, 1))
            .horizontal_align(Align::RIGHT)
            .desired_width(ui.available_width() - 8.0),
    );
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, draft));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
    (response.lost_focus() && !cancelled && draft != value).then_some(draft)
}

/// A name and a value that cannot be edited. Several values share the width in equal, right-aligned columns.
pub fn values(ui: &mut Ui, depth: usize, name: &str, values: &[String]) {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), ROW_HEIGHT - 2.0));
    for level in 0..depth {
        ui.painter()
            .vline(rect.left() + MARGIN + 3.0 + level as f32 * 12.0, rect.y_range(), Stroke::new(1.0_f32, theme::LINE));
    }
    let left = rect.left() + MARGIN + depth as f32 * 12.0;
    let right = rect.right() - MARGIN;

    // a lone value may use all the room its name leaves; columns keep the same place from row to row
    let name_width = if values.len() > 1 { (right - left) * 0.36 } else { (right - left) * 0.6 };
    let name = galley(ui, name, theme::TEXT_SECONDARY, if values.is_empty() { right - left } else { name_width });
    let used = name.size().x;
    let clipped = name.elided;
    let y = |height: f32| rect.center().y - height / 2.0;
    ui.painter()
        .galley(egui::pos2(left, y(name.size().y)), name.clone(), theme::TEXT_SECONDARY);
    let start = if values.len() > 1 { left + name_width } else { left + used };
    let cell = (right - start) / values.len().max(1) as f32;
    let mut shortened = clipped;
    for (i, value) in values.iter().enumerate() {
        let galley = galley(ui, value, theme::TEXT_PRIMARY, (cell - 6.0).max(8.0));
        shortened |= galley.elided;
        let x = start + cell * (i + 1) as f32 - galley.size().x;
        ui.painter()
            .galley(egui::pos2(x, y(galley.size().y)), galley, theme::TEXT_PRIMARY);
    }
    if shortened {
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        ui.interact(rect, id, Sense::hover())
            .on_hover_text(format!("{}: {}", name.text(), values.join("  ")));
    }
}

fn galley(ui: &Ui, text: &str, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(RichText::new(text).color(color)).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body)
}

/// Up to three decimals, without trailing zeros.
pub fn number(n: f64) -> String {
    let text = format!("{n:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        return "0".to_string();
    }
    text.to_string()
}
