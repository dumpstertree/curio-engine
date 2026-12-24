use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui;

/// Asks once per project whether its editor plugins may run: they are code, and would start as soon as the project opens.
pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    if state.start.shown || state.plugins.declined || !state.plugins.needs_permission() {
        return;
    }
    egui::Modal::new(egui::Id::new("plugins")).show(ctx, |ui| {
        ui.set_width(400.0);
        widgets::note(ui, "This project has editor plugins", theme::CREAM);
        for plugin in state
            .plugins
            .plugins
            .iter()
            .filter(|x| x.of_project && x.is_on())
        {
            widgets::note(ui, &plugin.name, theme::TEXT_PRIMARY);
        }
        widgets::note(ui, "They are code of the project that runs in the editor. Load them only if you trust where it comes from. This is asked once per project.", theme::TEXT_MUTED);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Load them").clicked() {
                state.plugins.allow();
            }
            if ui.button("Not now").clicked() {
                state.plugins.declined = true;
            }
        });
    });
}
