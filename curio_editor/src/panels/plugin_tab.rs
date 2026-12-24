//! An asset opened by an editor plugin. The editor keeps the file, its unsaved changes and undo; the plugin draws.

use crate::panels::{placeholder, text_tab, widgets};
use crate::state::EditorState;
use crate::theme;
use curio_editor_api::{Asset, AssetView};
use eframe::egui::{self, util::undoer::Undoer, Id, Key, Modifiers, Ui};
use std::path::Path;

/// What was said when a plugin's editor panicked, and for which file.
type Failure = (String, String);

pub fn show(ui: &mut Ui, state: &mut EditorState, path: &str, extension: &str) {
    let as_text = Id::new("plugin_as_text");
    let mut text = ui.data(|d| d.get_temp::<bool>(as_text).unwrap_or(false));
    let top = text_tab::top(ui, state, path, false, |ui| {
        ui.add_space(8.0);
        for (label, value) in [("Editor", false), ("Text", true)] {
            if widgets::tab(ui, label, text == value).clicked() {
                text = value;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(as_text, text));
    let Some(id) = top else { return };
    if text {
        text_tab::text(ui, state, path, false, id);
        return;
    }

    let failure = Id::new("plugin_failure");
    let failed = ui
        .data(|d| d.get_temp::<Failure>(failure))
        .filter(|(at, _)| at == path);
    if let Some((_, message)) = failed {
        ui.add_space(6.0);
        widgets::note(ui, &format!("The plugin stopped with an error: {message}"), theme::RED);
        widgets::note(ui, "The file can still be edited as text.", theme::TEXT_MUTED);
        widgets::row(ui, |ui| {
            if ui.button("Try again").clicked() {
                ui.data_mut(|d| d.remove::<Failure>(failure));
            }
        });
        return;
    }

    let file = state.files.open(path, false);
    let before = file.text.clone();
    undo(ui, path, &mut file.text);
    let project = Path::new(&state.project_path);
    let views = &mut state.plugin_views;
    let view = views.has_gpu().then_some(views as &mut dyn AssetView);
    let result = match state.plugins.asset_editor(extension) {
        Some(editor) => {
            let mut asset = Asset {
                path: Path::new(path),
                project,
                text: &mut file.text,
                view,
            };
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    usual_spacing(ui);
                    editor.show(ui, &mut asset)
                })
                .inner
        }
        None => {
            placeholder::message(ui, "The plugin for this file is not loaded", theme::TEXT_MUTED);
            Ok(())
        }
    };
    if file.text != before {
        file.changed();
    }
    if let Err(message) = result {
        ui.data_mut(|d| d.insert_temp::<Failure>(failure, (path.to_string(), message)));
    }
}

/// The plugin's part of the inspector.
pub fn show_inspector(ui: &mut Ui, state: &mut EditorState, path: &str, extension: &str) {
    let file = state.files.open(path, false);
    if file.read_error.is_some() {
        return;
    }
    let Some(editor) = state.plugins.asset_editor(extension) else { return };
    let before = file.text.clone();
    let mut asset = Asset {
        path: Path::new(path),
        project: Path::new(&state.project_path),
        text: &mut file.text,
        view: None,
    };
    let result = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            usual_spacing(ui);
            editor.show_inspector(ui, &mut asset)
        })
        .inner;
    if file.text != before {
        file.changed();
    }
    if let Err(message) = result {
        widgets::note(ui, &format!("The plugin stopped with an error: {message}"), theme::RED);
    }
}

/// The editor's own panes put their rows close together, which a plugin does not expect.
fn usual_spacing(ui: &mut Ui) {
    let spacing = ui.ctx().style().spacing.clone();
    *ui.spacing_mut() = spacing;
}

/// Ctrl+Z over the whole file, as a plugin's fields only undo while one of them has the keyboard.
fn undo(ui: &Ui, path: &str, text: &mut String) {
    let id = Id::new(("plugin_undo", path));
    let mut undoer = ui.data(|d| d.get_temp::<Undoer<String>>(id).unwrap_or_default());
    undoer.feed_state(ui.input(|i| i.time), text);
    if ui.memory(|m| m.focused().is_none()) {
        let redo = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y));
        let undo = !redo && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
        let found = if redo {
            undoer.redo(text)
        } else if undo {
            undoer.undo(text)
        } else {
            None
        };
        if let Some(found) = found.cloned() {
            *text = found;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, undoer));
}
