//! The lists: the cover's layers and fields, to add, rename, copy, delete, drag to reorder, switch off and show alone,
//! and the rows that open the cover's own settings.
use crate::colours::{self, heading};
use crate::{CoverAction, CoverEditor, GrownView, Selection};
use covers_core::{CoverFile, ElementType, MAX_PATTERNS, PartFile, Setting};
use curio_editor_api::egui::{self, Color32, Rect, RichText, Sense, Ui, Vec2};

const GROUPS: [&str; 3] = ["Ground", "Near and far", "Cover"];

/// Draws the panel and applies what was done. True when the file changed.
pub fn show(ui: &mut Ui, editor: &mut CoverEditor, file: &mut CoverFile, view: &GrownView) -> bool {
    let mut actions = vec![];
    ui.label(heading("LAYERS").small())
        .on_hover_text("Each is made of one kind of small element, all over the ground");
    for (i, layer) in file.layers.iter().enumerate() {
        row(ui, editor, layer, Selection::Layer(i), None, &mut actions);
    }
    ui.horizontal(|ui| {
        ui.menu_button("+ Add layer", |ui| {
            for element in ElementType::ALL {
                if ui
                    .button(element.name())
                    .on_hover_text(element.help())
                    .clicked()
                {
                    actions.push(CoverAction::AddLayer(element));
                    ui.close_menu();
                }
            }
        });
        if editor.clipboard.is_some()
            && ui
                .small_button("Paste")
                .on_hover_text("Paste the copied layer or field")
                .clicked()
        {
            actions.push(CoverAction::Paste);
        }
    });
    ui.separator();
    ui.label(heading("FIELDS").small())
        .on_hover_text("Smooth patterns over the ground. Numbers that follow the same one agree with each other");
    for (i, pattern) in file.patterns.iter().enumerate() {
        row(ui, editor, pattern, Selection::Field(i), Some(view), &mut actions);
    }
    if file.patterns.len() < MAX_PATTERNS && ui.button("+ Add field").clicked() {
        actions.push(CoverAction::AddField);
    }
    ui.separator();
    for group in GROUPS {
        if ui
            .selectable_label(editor.selection == Selection::Cover(group), RichText::new(group.to_uppercase()).small())
            .clicked()
        {
            actions.push(CoverAction::Select(Selection::Cover(group)));
        }
    }
    let mut changed = false;
    for action in actions {
        changed |= apply(editor, file, action);
    }
    changed
}

fn row(ui: &mut Ui, editor: &CoverEditor, part: &PartFile, at: Selection, view: Option<&GrownView>, actions: &mut Vec<CoverAction>) {
    ui.horizontal(|ui| {
        if let Selection::Layer(i) = at {
            let mut on = part.on;
            if ui
                .checkbox(&mut on, "")
                .on_hover_text("Off leaves it out")
                .changed()
            {
                actions.push(CoverAction::Toggle(i));
            }
        }
        if let Some((_, name)) = editor.renaming.as_ref().filter(|x| x.0 == at) {
            let mut name = name.clone();
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
            // asked for once: asking every frame would never let it go, and so never rename
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                actions.push(CoverAction::Rename(at, name));
            } else if edit.changed() {
                actions.push(CoverAction::Typing(at, name));
            }
            return;
        }
        let alone = at.layer().is_some() && editor.alone == at.layer();
        let mut text = RichText::new(match part.element() {
            Some(element) => format!("{}  ({})", part.title(), element.name()),
            None => part.title().to_string(),
        });
        if !part.on {
            text = text.color(Color32::from_gray(110));
        }
        if alone {
            text = text.underline();
        }
        let response = ui
            .add(egui::SelectableLabel::new(editor.selection == at, text))
            .interact(Sense::click_and_drag());
        response.dnd_set_drag_payload(at);
        if let Some(from) = response.dnd_release_payload::<Selection>() {
            actions.push(CoverAction::Move(*from, at));
        }
        if response.clicked() {
            actions.push(CoverAction::Select(at));
        }
        if response.double_clicked() {
            actions.push(CoverAction::StartRename(at));
        }
        response.context_menu(|ui| {
            let mut item = |ui: &mut Ui, label: &str, action: CoverAction| {
                if ui.button(label).clicked() {
                    actions.push(action);
                    ui.close_menu();
                }
            };
            item(ui, "Rename", CoverAction::StartRename(at));
            item(ui, "Duplicate", CoverAction::Duplicate(at));
            item(ui, "Copy", CoverAction::Copy(at));
            if let Selection::Layer(i) = at {
                item(ui, if alone { "Show all" } else { "Show alone" }, CoverAction::Alone(i));
                item(ui, "One up close", CoverAction::CloseUp(Some(i)));
            }
            item(ui, "Move up", CoverAction::Up(at));
            item(ui, "Move down", CoverAction::Down(at));
            ui.separator();
            item(ui, "Delete", CoverAction::Delete(at));
        });
        if let (Selection::Field(i), Some(view)) = (at, view) {
            thumbnail(ui, view, i, part.number("size"));
        }
    });
}

// a small picture of a field: four of its swells across, from the middle of the ground
fn thumbnail(ui: &mut Ui, view: &GrownView, index: usize, size: f32) {
    const CELLS: [usize; 2] = [18, 6];
    let width = ui.available_width().clamp(30.0, 72.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    let middle = view
        .cover
        .bounds()
        .map_or([0.0; 2], |(lo, hi)| [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5]);
    let step = size * 4.0 / CELLS[0] as f32;
    let cell = Vec2::new(rect.width() / CELLS[0] as f32, rect.height() / CELLS[1] as f32);
    for v in 0..CELLS[1] {
        for u in 0..CELLS[0] {
            let level = view
                .cover
                .pattern_at(index, middle[0] + (u as f32 - 9.0) * step, middle[1] + (v as f32 - 3.0) * step)
                .map_or(0.0, |x| x.level);
            let [r, g, b] = colours::heat(level);
            let at = rect.min + Vec2::new(u as f32 * cell.x, v as f32 * cell.y);
            ui.painter()
                .rect_filled(Rect::from_min_size(at, cell + Vec2::splat(0.5)), 0.0, Color32::from_rgb(r, g, b));
        }
    }
}

// the list `at` is in, and its place there
fn list(file: &mut CoverFile, at: Selection) -> Option<(&mut Vec<PartFile>, usize)> {
    let (list, i) = match at {
        Selection::Layer(i) => (&mut file.layers, i),
        Selection::Field(i) => (&mut file.patterns, i),
        Selection::Cover(_) => return None,
    };
    (i < list.len()).then_some((list, i))
}

fn sibling(at: Selection, i: usize) -> Selection {
    match at {
        Selection::Field(_) => Selection::Field(i),
        _ => Selection::Layer(i),
    }
}

/// `part` with an id none of `list` has, so a copy does not share its random choices.
fn fresh(list: &[PartFile], part: &PartFile) -> PartFile {
    PartFile { id: CoverFile::new_id(list, &part.id), ..part.clone() }
}

/// Does `action` to `file`. True when the file changed.
pub fn apply(editor: &mut CoverEditor, file: &mut CoverFile, action: CoverAction) -> bool {
    match action {
        CoverAction::Select(at) => {
            editor.selection = at;
            if editor.close_up.is_some() && editor.close_up != at.layer() {
                // another layer's element, or back to the ground
                editor.close_up = at.layer();
                editor.frame_next = true;
            }
            false
        }
        CoverAction::Toggle(i) => file.layers.get_mut(i).map(|x| x.on = !x.on).is_some(),
        CoverAction::StartRename(at) => {
            editor.renaming = list(file, at).map(|(list, i)| (at, list[i].title().to_string()));
            false
        }
        CoverAction::Typing(at, name) => {
            editor.renaming = Some((at, name));
            false
        }
        CoverAction::Rename(at, name) => {
            editor.renaming = None;
            let name = name.trim().to_string();
            let Some((list, i)) = list(file, at) else { return false };
            if let Selection::Field(_) = at {
                // numbers follow a field by its id, so every use of it changes too
                let old = list[i].id.clone();
                return file.rename_pattern(&old, &name);
            }
            // a layer's id stays, so its random choices do too
            let name = if name == list[i].id { String::new() } else { name };
            let changed = list[i].name != name;
            list[i].name = name;
            changed
        }
        CoverAction::Delete(at) => {
            let Some((list, i)) = list(file, at) else { return false };
            let gone = list.remove(i);
            let left = list.len();
            if at.field().is_some() {
                unfollow(file, &gone.id);
            }
            editor.alone = None;
            editor.close_up = None;
            editor.selection = if left > 0 { sibling(at, i.min(left - 1)) } else { Selection::default() };
            true
        }
        CoverAction::Duplicate(at) => {
            let Some((list, i)) = list(file, at) else { return false };
            if at.field().is_some() && list.len() >= MAX_PATTERNS {
                return false;
            }
            let copy = fresh(list, &list[i]);
            list.insert(i + 1, copy);
            editor.alone = None;
            editor.selection = sibling(at, i + 1);
            true
        }
        CoverAction::Copy(at) => {
            editor.clipboard = list(file, at).map(|(list, i)| list[i].clone());
            false
        }
        CoverAction::Paste => {
            let Some(mut part) = editor.clipboard.clone() else { return false };
            let is_field = part.element().is_none();
            if is_field && file.patterns.len() >= MAX_PATTERNS {
                return false;
            }
            // from another file it may follow a field this one has not
            for name in part
                .follows()
                .iter()
                .map(|x| x.1.to_string())
                .collect::<Vec<_>>()
            {
                if file.pattern(&name).is_none() {
                    drop_follow(&mut part, &name);
                }
            }
            let (list, chosen) = if is_field { (&mut file.patterns, editor.selection.field()) } else { (&mut file.layers, editor.selection.layer()) };
            let after = chosen.map_or(list.len(), |i| i + 1).min(list.len());
            list.insert(after, fresh(list, &part));
            editor.alone = None;
            editor.selection = if is_field { Selection::Field(after) } else { Selection::Layer(after) };
            true
        }
        CoverAction::AddLayer(element) => {
            file.layers
                .push(PartFile::layer(&CoverFile::new_id(&file.layers, element.name()), element));
            editor.selection = Selection::Layer(file.layers.len() - 1);
            true
        }
        CoverAction::AddField => {
            if file.patterns.len() >= MAX_PATTERNS {
                return false;
            }
            let mut pattern = PartFile::pattern(&CoverFile::new_id(&file.patterns, "field"));
            // not down to nothing, so what follows it first is still there to be seen
            pattern
                .settings
                .insert("from".to_string(), Setting::Number(0.4));
            file.patterns.push(pattern);
            editor.selection = Selection::Field(file.patterns.len() - 1);
            true
        }
        CoverAction::Move(from, to) => {
            let (target, same) = match (from, to) {
                (Selection::Layer(a), Selection::Layer(b)) | (Selection::Field(a), Selection::Field(b)) => (b, a != b),
                _ => (0, false),
            };
            let Some((list, i)) = list(file, from).filter(|(list, _)| same && target < list.len()) else { return false };
            let part = list.remove(i);
            list.insert(target, part);
            editor.alone = None;
            editor.close_up = None;
            editor.selection = to;
            true
        }
        CoverAction::Up(at) | CoverAction::Down(at) => {
            let up = matches!(action, CoverAction::Up(_));
            let Some((list, i)) = list(file, at) else { return false };
            let other = if up { i.checked_sub(1) } else { Some(i + 1).filter(|x| *x < list.len()) };
            let Some(other) = other else { return false };
            list.swap(i, other);
            editor.alone = None;
            editor.close_up = None;
            editor.selection = sibling(at, other);
            true
        }
        CoverAction::Alone(i) => {
            editor.alone = if editor.alone == Some(i) { None } else { Some(i) };
            false
        }
        CoverAction::CloseUp(at) => {
            editor.close_up = at.filter(|i| *i < file.layers.len());
            if let Some(i) = editor.close_up {
                editor.selection = Selection::Layer(i);
            }
            editor.frame_next = true;
            false
        }
    }
}

fn drop_follow(part: &mut PartFile, pattern: &str) {
    for (name, setting) in &mut part.settings {
        match setting {
            Setting::Value(v) if v.by == pattern => v.by.clear(),
            Setting::Text(x) if name == "colour_by" && x == pattern => x.clear(),
            _ => {}
        }
    }
}

// nothing follows or needs a field that is gone
fn unfollow(file: &mut CoverFile, pattern: &str) {
    for layer in &mut file.layers {
        drop_follow(layer, pattern);
        for setting in layer.settings.values_mut() {
            if let Setting::Spans(list) = setting {
                list.retain(|x| x.0 != pattern);
            }
        }
    }
}
