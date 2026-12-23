use crate::icons::{self, Icon};
use crate::pane::Pane;
use crate::panels::{object_tree, widgets};
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    let tab_names: Vec<String> = state
        .tab_group_state
        .as_ref()
        .and_then(|t| t.id_for_tabs.get(&state.selected_instance))
        .map(|tabs| tabs.iter().map(|t| t.tab_name.clone()).collect())
        .unwrap_or_default();

    widgets::header(ui, state.focused == Pane::Left, |ui| {
        if tab_names.is_empty() {
            // the tabs belong to an instance; keep their place while there is none
            ui.add_enabled_ui(false, |ui| {
                widgets::tab(ui, "Ledger", false);
                widgets::tab(ui, "Context", false);
            });
        }
        for (i, name) in tab_names.iter().enumerate() {
            if widgets::tab(ui, name, state.active_left_tab == i).clicked() {
                state.set_active_left_tab(i);
            }
        }
    });
    widgets::header(ui, false, |ui| instance_picker(ui, state));

    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if state.tab_group_state.is_none() {
            widgets::note(ui, "No data", theme::TEXT_MUTED);
            return;
        }
        // a copy, so the tree can change the selection while it draws
        let objects = state
            .tab_group_state
            .as_ref()
            .and_then(|t| t.id_for_tabs.get(&state.selected_instance))
            .and_then(|tabs| tabs.get(state.active_left_tab))
            .map(|tab| tab.objects.clone())
            .unwrap_or_default();
        object_tree::show(ui, &objects, &mut state.selected_object_path, &mut state.expanded_nodes);
    });
}

fn instance_picker(ui: &mut Ui, state: &mut EditorState) {
    let mut keys: Vec<String> = state
        .tab_group_state
        .as_ref()
        .map(|t| t.id_for_tabs.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();

    widgets::icon(ui, Icon::User, theme::ACCENT);
    let selected = if state.selected_instance.is_empty() { "No instances".to_string() } else { state.selected_instance.clone() };
    ui.add_enabled_ui(!keys.is_empty(), |ui| {
        egui::ComboBox::from_id_salt("instance_dropdown")
            .selected_text(selected)
            .width(ui.available_width())
            .truncate()
            .icon(chevron)
            .show_ui(ui, |ui| {
                for key in keys {
                    if ui
                        .selectable_label(key == state.selected_instance, &key)
                        .clicked()
                    {
                        state.select_instance(key);
                    }
                }
            });
    });
}

/// The arrow of a dropdown, in the editor's own line style.
pub fn chevron(ui: &Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, _open: bool, _above_or_below: egui::AboveOrBelow) {
    icons::paint(ui.painter(), egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(10.0)), Icon::ChevronDown, visuals.fg_stroke.color);
}
