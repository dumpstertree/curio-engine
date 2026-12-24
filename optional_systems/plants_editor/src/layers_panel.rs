//! The layers panel: the plant's tree of layers, to add, rename, copy, delete, drag onto a new parent, switch off and
//! show alone, and the rows that open the plant's own fields.
use crate::Selection;
use crate::layer_action::LayerAction;
use curio_editor_api::egui::{self, Color32, RichText, Sense, Ui};
use plants_core::{LayerFile, LayerType, PlantFile};

const GROUPS: [&str; 6] = ["Plant", "Crown", "Colours", "Age and state", "Wind", "Detail levels"];

/// What the panel keeps between frames.
pub struct PanelState<'a> {
    pub selection: &'a mut Selection,
    pub alone: &'a mut Option<Vec<usize>>,
    pub renaming: &'a mut Option<(Vec<usize>, String)>,
    pub clipboard: &'a mut Option<LayerFile>,
}

/// Draws the panel and applies what was done. True when the file changed.
pub fn show(ui: &mut Ui, plant: &mut PlantFile, mut state: PanelState) -> bool {
    let mut actions = vec![];
    ui.label(RichText::new("LAYERS").small().strong());
    for (i, layer) in plant.layers.iter().enumerate() {
        row(ui, layer, vec![i], &state, &mut actions);
    }
    let selected_stem = match &*state.selection {
        Selection::Layer(path) => plant
            .layer_at(path)
            .filter(|x| x.kind.is_stem())
            .map(|_| path.clone()),
        _ => None,
    };
    ui.horizontal(|ui| {
        ui.menu_button("+ Add layer", |ui| {
            for kind in LayerType::ALL {
                let into = if kind.is_ground() || (kind == LayerType::Root && selected_stem.is_none()) { None } else { selected_stem.clone() };
                if into.is_none() && !kind.is_ground() && kind != LayerType::Root {
                    continue;
                }
                let place = if into.is_some() { "on the chosen layer" } else { "from the ground" };
                if ui
                    .button(kind.name())
                    .on_hover_text(format!("A {} layer, {place}", kind.name()))
                    .clicked()
                {
                    actions.push(LayerAction::Add(into, kind));
                    ui.close_menu();
                }
            }
        });
        if state.clipboard.is_some()
            && ui
                .small_button("Paste")
                .on_hover_text("Paste the copied layer on the chosen one")
                .clicked()
        {
            actions.push(LayerAction::Paste(selected_stem.clone()));
        }
    });
    // dropped on the empty part of the panel: to the top
    let rest = ui.allocate_response(egui::vec2(ui.available_width(), 12.0), Sense::hover());
    if let Some(from) = rest.dnd_release_payload::<Vec<usize>>() {
        actions.push(LayerAction::Move((*from).clone(), None));
    }
    ui.separator();
    for group in GROUPS {
        let title = match group {
            "Crown" => format!("CROWN  {}", plant.text("crown.outline")),
            other => other.to_uppercase(),
        };
        if ui
            .selectable_label(*state.selection == Selection::Plant(group), RichText::new(title).small())
            .clicked()
        {
            *state.selection = Selection::Plant(group);
        }
    }
    let mut changed = false;
    for action in actions {
        changed |= apply(plant, action, &mut state);
    }
    changed
}

fn row(ui: &mut Ui, layer: &LayerFile, path: Vec<usize>, state: &PanelState, actions: &mut Vec<LayerAction>) {
    let depth = path.len() - 1;
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 12.0);
        let mut on = layer.on;
        if ui
            .checkbox(&mut on, "")
            .on_hover_text("Off leaves the layer and its children out")
            .changed()
        {
            actions.push(LayerAction::Toggle(path.clone()));
        }
        if let Some((at, name)) = state.renaming.as_ref().filter(|(at, _)| *at == path) {
            let mut name = name.clone();
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
            // asked for once: asking every frame would never let it go, and so never rename
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                actions.push(LayerAction::Rename(at.clone(), name));
            } else if edit.changed() {
                actions.push(LayerAction::StartRename(at.clone()));
                actions.push(LayerAction::Rename(at.clone(), format!("\u{1}{name}")));
            }
            return;
        }
        let chosen = *state.selection == Selection::Layer(path.clone());
        let mut text = RichText::new(format!("{}  ({})", layer.title(), layer.kind.name()));
        if !layer.on {
            text = text.color(Color32::from_gray(110));
        }
        if state.alone.as_ref() == Some(&path) {
            text = text.underline();
        }
        let response = ui
            .add(egui::SelectableLabel::new(chosen, text))
            .interact(Sense::click_and_drag());
        response.dnd_set_drag_payload(path.clone());
        if let Some(from) = response.dnd_release_payload::<Vec<usize>>() {
            actions.push(LayerAction::Move((*from).clone(), Some(path.clone())));
        }
        if response.clicked() {
            actions.push(LayerAction::Select(path.clone()));
        }
        if response.double_clicked() {
            actions.push(LayerAction::StartRename(path.clone()));
        }
        response.context_menu(|ui| {
            let item = |ui: &mut Ui, label: &str, action: LayerAction, actions: &mut Vec<LayerAction>| {
                if ui.button(label).clicked() {
                    actions.push(action);
                    ui.close_menu();
                }
            };
            item(ui, "Rename", LayerAction::StartRename(path.clone()), actions);
            item(ui, "Duplicate", LayerAction::Duplicate(path.clone()), actions);
            item(ui, "Copy", LayerAction::Copy(path.clone()), actions);
            if layer.kind.is_stem() && state.clipboard.is_some() {
                item(ui, "Paste onto it", LayerAction::Paste(Some(path.clone())), actions);
            }
            item(ui, if state.alone.as_ref() == Some(&path) { "Show all" } else { "Show alone" }, LayerAction::Alone(path.clone()), actions);
            item(ui, "Move up", LayerAction::Up(path.clone()), actions);
            item(ui, "Move down", LayerAction::Down(path.clone()), actions);
            if layer.kind.is_stem() {
                ui.menu_button("Add on it", |ui| {
                    for kind in LayerType::ALL.into_iter().filter(|x| !x.is_ground()) {
                        if ui.button(kind.name()).clicked() {
                            actions.push(LayerAction::Add(Some(path.clone()), kind));
                            ui.close_menu();
                        }
                    }
                });
            }
            ui.separator();
            item(ui, "Delete", LayerAction::Delete(path.clone()), actions);
        });
    });
    for (i, child) in layer.layers.iter().enumerate() {
        let mut child_path = path.clone();
        child_path.push(i);
        row(ui, child, child_path, state, actions);
    }
}

/// Every id in `layer` made new, so a copy does not share random choices or ids with what it was copied from.
fn fresh(plant: &PlantFile, mut layer: LayerFile, taken: &mut Vec<String>) -> LayerFile {
    let mut id = plant.new_id(&layer.id);
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{}_{n}", plant.new_id(&layer.id));
        n += 1;
    }
    taken.push(id.clone());
    layer.id = id;
    layer.layers = layer
        .layers
        .into_iter()
        .map(|x| fresh(plant, x, taken))
        .collect();
    layer
}

fn siblings<'a>(plant: &'a mut PlantFile, parent: &[usize]) -> Option<&'a mut Vec<LayerFile>> {
    if parent.is_empty() { Some(&mut plant.layers) } else { plant.layer_at_mut(parent).map(|x| &mut x.layers) }
}

// whether a layer of `kind` may grow on `parent`, or from the ground when it is none
fn fits(plant: &PlantFile, kind: LayerType, parent: Option<&[usize]>) -> bool {
    match parent {
        None => kind.is_ground() || kind == LayerType::Root,
        Some(p) => !kind.is_ground() && plant.layer_at(p).is_some_and(|x| x.kind.is_stem()),
    }
}

/// Does `action` to `plant`. True when the file changed.
pub fn apply(plant: &mut PlantFile, action: LayerAction, state: &mut PanelState) -> bool {
    let (selection, alone, renaming, clipboard) = (&mut *state.selection, &mut *state.alone, &mut *state.renaming, &mut *state.clipboard);
    match action {
        LayerAction::Select(path) => {
            *selection = Selection::Layer(path);
            false
        }
        LayerAction::Toggle(path) => plant.layer_at_mut(&path).map(|x| x.on = !x.on).is_some(),
        LayerAction::StartRename(path) => {
            if renaming.as_ref().is_none_or(|(at, _)| *at != path) {
                let name = plant
                    .layer_at(&path)
                    .map(|x| x.title().to_string())
                    .unwrap_or_default();
                *renaming = Some((path, name));
            }
            false
        }
        LayerAction::Rename(path, name) => {
            if let Some(typing) = name.strip_prefix('\u{1}') {
                *renaming = Some((path, typing.to_string()));
                return false;
            }
            *renaming = None;
            plant
                .layer_at_mut(&path)
                .map(|x| x.name = name.trim().to_string())
                .is_some()
        }
        LayerAction::Delete(path) => {
            let Some((last, parent)) = path.split_last() else { return false };
            let Some(list) = siblings(plant, parent) else { return false };
            if *last >= list.len() {
                return false;
            }
            list.remove(*last);
            *selection = Selection::default();
            *alone = None;
            true
        }
        LayerAction::Duplicate(path) => {
            let Some(layer) = plant.layer_at(&path).cloned() else { return false };
            let copy = fresh(plant, layer, &mut vec![]);
            let (last, parent) = path.split_last().unwrap();
            let Some(list) = siblings(plant, parent) else { return false };
            list.insert(last + 1, copy);
            true
        }
        LayerAction::Copy(path) => {
            *clipboard = plant.layer_at(&path).cloned();
            false
        }
        LayerAction::Paste(into) => {
            let Some(layer) = clipboard.clone() else { return false };
            let mut layer = fresh(plant, layer, &mut vec![]);
            if !fits(plant, layer.kind, into.as_deref()) {
                if into.is_some() && layer.kind.is_ground() {
                    layer.kind = LayerType::Branch;
                } else {
                    return false;
                }
            }
            let parent = into.unwrap_or_default();
            siblings(plant, &parent)
                .map(|list| list.push(layer))
                .is_some()
        }
        LayerAction::Add(into, kind) => {
            if !fits(plant, kind, into.as_deref()) {
                return false;
            }
            let mut layer = LayerFile::new(&plant.new_id(kind.name()), kind);
            if kind == LayerType::Root {
                layer
                    .settings
                    .insert("from".into(), plants_core::Setting::Number(0.0));
                layer
                    .settings
                    .insert("to".into(), plants_core::Setting::Number(0.05));
                layer
                    .settings
                    .insert("angle".into(), plants_core::Setting::Value(plants_core::Value::plain(95.0)));
            }
            let parent = into.unwrap_or_default();
            let Some(list) = siblings(plant, &parent) else { return false };
            list.push(layer);
            let mut path = parent;
            path.push(list.len() - 1);
            *selection = Selection::Layer(path);
            true
        }
        LayerAction::Move(from, to) => {
            if to.as_ref().is_some_and(|to| to.starts_with(&from)) {
                return false;
            }
            let Some(kind) = plant.layer_at(&from).map(|x| x.kind) else { return false };
            if !fits(plant, kind, to.as_deref()) {
                return false;
            }
            let (last, parent) = from.split_last().unwrap();
            let Some(layer) = siblings(plant, parent).map(|list| list.remove(*last)) else { return false };
            // the new parent's place may have moved up by one when it came after the moved layer among its siblings
            let mut to = to.unwrap_or_default();
            if to.len() > parent.len() && to[..parent.len()] == *parent && to[parent.len()] > *last {
                to[parent.len()] -= 1;
            }
            let Some(list) = siblings(plant, &to) else { return false };
            list.push(layer);
            to.push(list.len() - 1);
            *selection = Selection::Layer(to);
            true
        }
        LayerAction::Up(ref path) | LayerAction::Down(ref path) if !path.is_empty() => {
            let (last, parent) = path.split_last().unwrap();
            let up = matches!(action, LayerAction::Up(_));
            let Some(list) = siblings(plant, parent) else { return false };
            let other = if up { last.checked_sub(1) } else { Some(last + 1).filter(|x| *x < list.len()) };
            let Some(other) = other else { return false };
            list.swap(*last, other);
            let mut moved = parent.to_vec();
            moved.push(other);
            *selection = Selection::Layer(moved);
            true
        }
        LayerAction::Alone(path) => {
            *alone = if alone.as_ref() == Some(&path) { None } else { Some(path) };
            false
        }
        _ => false,
    }
}
