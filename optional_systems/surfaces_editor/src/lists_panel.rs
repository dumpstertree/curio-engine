//! The list: the surface's layers from the top down, to add, rename, copy, delete, drag to reorder, switch off and show
//! alone, and under them the pattern and the base they lie on.
use crate::colours::heading;
use crate::{Selection, SurfaceAction, SurfaceEditor};
use curio_editor_api::egui::{self, Color32, RichText, Sense, Ui};
use surfaces_core::{LayerType, MAX_LAYERS, PartFile, SurfaceFile};

/// Draws the panel and applies what was done. True when the file changed.
pub fn show(ui: &mut Ui, editor: &mut SurfaceEditor, file: &mut SurfaceFile) -> bool {
    let mut actions = vec![];
    ui.label(heading("LAYERS").small())
        .on_hover_text("In the order they lie, the top one first. Drag to reorder");
    for (i, layer) in file.layers.iter().enumerate().rev() {
        row(ui, editor, layer, i, &mut actions);
    }
    ui.horizontal(|ui| {
        ui.menu_button("+ Add layer", |ui| {
            for kind in LayerType::ALL {
                if ui.button(kind.name()).on_hover_text(kind.help()).clicked() {
                    actions.push(SurfaceAction::Add(kind));
                    ui.close_menu();
                }
            }
        });
        if editor.clipboard.is_some()
            && ui
                .small_button("Paste")
                .on_hover_text("Paste the copied layer")
                .clicked()
        {
            actions.push(SurfaceAction::Paste);
        }
    });
    ui.separator();
    let pattern = file.pattern.text("kind");
    for (at, title, what) in [(Selection::Pattern, "PATTERN", pattern.as_str()), (Selection::Base, "BASE", "what is under it"), (Selection::Surface, "SURFACE", "its name, age and seeds")] {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(editor.selection == at, RichText::new(title).small())
                .clicked()
            {
                actions.push(SurfaceAction::Select(at));
            }
            ui.label(RichText::new(what).small().weak());
        });
    }
    let mut changed = false;
    for action in actions {
        changed |= apply(editor, file, action);
    }
    changed
}

fn row(ui: &mut Ui, editor: &SurfaceEditor, layer: &PartFile, i: usize, actions: &mut Vec<SurfaceAction>) {
    ui.horizontal(|ui| {
        let mut on = layer.on;
        if ui
            .checkbox(&mut on, "")
            .on_hover_text("Off leaves it out")
            .changed()
        {
            actions.push(SurfaceAction::Toggle(i));
        }
        if let Some((_, name)) = editor.renaming.as_ref().filter(|x| x.0 == i) {
            let mut name = name.clone();
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
            // asked for once: asking every frame would never let it go, and so never rename
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                actions.push(SurfaceAction::Rename(i, name));
            } else if edit.changed() {
                actions.push(SurfaceAction::Typing(i, name));
            }
            return;
        }
        let alone = editor.alone == Some(i);
        let mut text = RichText::new(format!("{}  ({})", layer.title(), layer.kind().map_or("", LayerType::name)));
        if !layer.on {
            text = text.color(Color32::from_gray(110));
        }
        if alone {
            text = text.underline();
        }
        let response = ui
            .add(egui::SelectableLabel::new(editor.selection == Selection::Layer(i), text))
            .interact(Sense::click_and_drag());
        response.dnd_set_drag_payload(i);
        if let Some(from) = response.dnd_release_payload::<usize>() {
            actions.push(SurfaceAction::Move(*from, i));
        }
        if response.clicked() {
            actions.push(SurfaceAction::Select(Selection::Layer(i)));
        }
        if response.double_clicked() {
            actions.push(SurfaceAction::StartRename(i));
        }
        response.context_menu(|ui| {
            let mut item = |ui: &mut Ui, label: &str, action: SurfaceAction| {
                if ui.button(label).clicked() {
                    actions.push(action);
                    ui.close_menu();
                }
            };
            item(ui, "Rename", SurfaceAction::StartRename(i));
            item(ui, "Duplicate", SurfaceAction::Duplicate(i));
            item(ui, "Copy", SurfaceAction::Copy(i));
            item(ui, if alone { "Show all" } else { "Show alone" }, SurfaceAction::Alone(i));
            item(ui, "Move up", SurfaceAction::Raise(i));
            item(ui, "Move down", SurfaceAction::Lower(i));
            ui.separator();
            item(ui, "Delete", SurfaceAction::Delete(i));
        });
    });
}

/// `layer` with an id none of `list` has, so a copy does not share its random choices.
fn fresh(list: &[PartFile], layer: &PartFile) -> PartFile {
    PartFile {
        id: SurfaceFile::new_id(list, &layer.id),
        ..layer.clone()
    }
}

/// Does `action` to `file`. True when the file changed.
pub fn apply(editor: &mut SurfaceEditor, file: &mut SurfaceFile, action: SurfaceAction) -> bool {
    let count = file.layers.len();
    // over the chosen layer, or on top of them all
    let over = |editor: &SurfaceEditor| editor.selection.layer().map_or(count, |i| i + 1).min(count);
    match action {
        SurfaceAction::Select(at) => {
            editor.selection = at;
            editor.piece = None;
            false
        }
        SurfaceAction::Toggle(i) => file.layers.get_mut(i).map(|x| x.on = !x.on).is_some(),
        SurfaceAction::StartRename(i) => {
            editor.renaming = file.layers.get(i).map(|x| (i, x.title().to_string()));
            false
        }
        SurfaceAction::Typing(i, name) => {
            editor.renaming = Some((i, name));
            false
        }
        SurfaceAction::Rename(i, name) => {
            editor.renaming = None;
            let Some(layer) = file.layers.get_mut(i) else { return false };
            // its id stays, so its random choices do too
            let name = name.trim();
            let name = if name == layer.id { String::new() } else { name.to_string() };
            let changed = layer.name != name;
            layer.name = name;
            changed
        }
        SurfaceAction::Delete(i) => {
            if i >= count {
                return false;
            }
            file.layers.remove(i);
            editor.alone = None;
            editor.selection = if count > 1 { Selection::Layer(i.min(count - 2)) } else { Selection::Pattern };
            true
        }
        SurfaceAction::Duplicate(i) => {
            if i >= count || count >= MAX_LAYERS {
                return false;
            }
            let copy = fresh(&file.layers, &file.layers[i]);
            file.layers.insert(i + 1, copy);
            editor.alone = None;
            editor.selection = Selection::Layer(i + 1);
            true
        }
        SurfaceAction::Copy(i) => {
            editor.clipboard = file.layers.get(i).cloned();
            false
        }
        SurfaceAction::Paste => {
            let Some(layer) = editor.clipboard.clone().filter(|_| count < MAX_LAYERS) else {
                return false;
            };
            let at = over(editor);
            file.layers.insert(at, fresh(&file.layers, &layer));
            editor.alone = None;
            editor.selection = Selection::Layer(at);
            true
        }
        SurfaceAction::Add(kind) => {
            if count >= MAX_LAYERS {
                return false;
            }
            file.layers
                .push(PartFile::layer(&SurfaceFile::new_id(&file.layers, kind.name()), kind));
            editor.alone = None;
            editor.selection = Selection::Layer(count);
            true
        }
        SurfaceAction::Move(from, to) => {
            if from == to || from >= count || to >= count {
                return false;
            }
            let layer = file.layers.remove(from);
            file.layers.insert(to, layer);
            editor.alone = None;
            editor.selection = Selection::Layer(to);
            true
        }
        SurfaceAction::Raise(i) => i + 1 < count && apply(editor, file, SurfaceAction::Move(i, i + 1)),
        SurfaceAction::Lower(i) => i > 0 && apply(editor, file, SurfaceAction::Move(i, i - 1)),
        SurfaceAction::Alone(i) => {
            editor.alone = if editor.alone == Some(i) { None } else { Some(i) };
            false
        }
    }
}
