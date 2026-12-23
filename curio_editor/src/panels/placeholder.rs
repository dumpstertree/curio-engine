use crate::theme;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, what: &str) {
    message(ui, &format!("{what}: not yet implemented"), theme::TEXT_MUTED);
}

/// A line of text in the middle of an otherwise empty pane.
pub fn message(ui: &mut Ui, text: &str, color: egui::Color32) {
    let rect = ui.available_rect_before_wrap();
    let galley = ui
        .painter()
        .layout(text.to_string(), egui::FontId::proportional(13.0), color, (rect.width() - 24.0).max(40.0));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}
