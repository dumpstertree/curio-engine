use crate::icons::Icon;
use crate::panels::widgets;
use crate::state::{EditorState, TopTab};
use crate::theme;
use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, Ui, UiBuilder};

pub const HEIGHT: f32 = 32.0;
const TABS: &[(TopTab, &str)] = &[(TopTab::Play, "Play"), (TopTab::Asset, "Asset"), (TopTab::Input, "Input")];

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::hover());
    let mut ui = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut ui;
    ui.spacing_mut().item_spacing.x = 0.0;
    theme::tint(ui, theme::BG_SECONDARY, theme::ACCENT);
    ui.add_space(8.0);
    widgets::icon_menu(ui, Icon::Menu, "File menu", |ui| {
        // none of these do anything yet
        for label in ["New", "Load", "Undo", "Redo"] {
            ui.add_enabled(false, egui::Button::new(label));
        }
    });
    ui.add_space(8.0);

    for &(tab, label) in TABS {
        let on = state.active_tab == tab;
        let galley = egui::WidgetText::from(RichText::new(label)).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x + 24.0, HEIGHT), Sense::click());
        let color = if on { theme::BG_PRIMARY } else { theme::ACCENT };
        if on {
            ui.painter().rect_filled(rect, 0.0, theme::ACCENT);
        } else if response.hovered() {
            ui.painter()
                .rect_stroke(rect.shrink(3.0), 2.0, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
        }
        ui.painter()
            .galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label));
        if response.clicked() {
            state.active_tab = tab;
        }
    }
}
