use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui;

/// Asks what to do with unsaved changes before the project or the editor is closed.
pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    let Some(leave) = state.leave.clone() else { return };
    let unsaved = state.files.unsaved();
    let (mut go, mut failed, mut cancel) = (false, false, false);
    let modal = egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
        ui.set_width(380.0);
        widgets::note(ui, "These files have unsaved changes", theme::CREAM);
        let folder = format!("{}/", state.project_path.trim_end_matches('/'));
        for path in &unsaved {
            widgets::note(ui, path.strip_prefix(&folder).unwrap_or(path), theme::TEXT_PRIMARY);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Save all").clicked() {
                go = state.files.save_all();
                failed = !go;
            }
            if ui.button("Discard").clicked() {
                state.files = Default::default();
                go = true;
            }
            cancel = ui.button("Cancel").clicked();
        });
    });
    if go {
        state.leave = None;
        state.leave(ctx, leave);
    } else if failed {
        state.leave = None;
        // its own pane says why it could not be saved
        if let Some(path) = state.files.unsaved().into_iter().next() {
            state.start.shown = false;
            state.active_tab = crate::state::TopTab::Asset;
            state.asset.selected_path = Some(path);
        }
    } else if cancel || modal.should_close() {
        state.leave = None;
    }
}
