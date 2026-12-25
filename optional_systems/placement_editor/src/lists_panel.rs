//! The lists on the left: the rules in the order they run, and the maps, areas, gathered pieces and things of the file.
use crate::{ListAction, Selection, colours};
use curio_editor_api::egui::{self, Color32, RichText, Sense, Ui};
use placement_core::{ListKind, MapType, NameKind, Owner, Piece, PlacementFile, Setting};

/// What the panel keeps between frames.
pub struct ListState<'a> {
    pub selection: &'a mut Selection,
    pub alone: &'a mut Option<String>,
    pub renaming: &'a mut Option<(ListKind, String, String)>,
    /// What is about to be deleted though it is used, and what by.
    pub deleting: &'a mut Option<(ListKind, String, Vec<String>)>,
    pub clipboard: &'a mut Option<(ListKind, Piece)>,
    /// What the pointer is on, for highlighting the rules that use it.
    pub hovered: &'a mut Option<(ListKind, String)>,
}

/// What each row shows beside its name.
pub struct RowInfo {
    pub count: String,
    pub colour: Option<Color32>,
    /// Why it placed nothing.
    pub warning: Option<String>,
}

type Row<'a> = (ListKind, &'a str, &'a str, bool);

/// Draws the lists and applies what was done. True when the file changed.
pub fn show(ui: &mut Ui, file: &mut PlacementFile, mut state: ListState, info: &dyn Fn(ListKind, &str) -> RowInfo) -> bool {
    let mut actions = vec![];
    let hovered = state.hovered.take();
    let lit = match &hovered {
        Some((kind, id)) if *kind != ListKind::Rules => file.rules_using(kind.names(), id),
        _ => vec![],
    };
    let mut now = None;

    if ui
        .selectable_label(*state.selection == Selection::File, RichText::new("PLACEMENT").small().strong())
        .on_hover_text("The file's notes")
        .clicked()
    {
        *state.selection = Selection::File;
    }
    if let Some((kind, id, users)) = &*state.deleting {
        let text = format!("{id} is used by {}", users.join(", "));
        ui.label(RichText::new(text).small().color(colours::FIXED));
        ui.horizontal(|ui| {
            if ui.small_button("Delete anyway").clicked() {
                actions.push(ListAction::DeleteAnyway(*kind, id.clone()));
            }
            if ui.small_button("Keep it").clicked() {
                actions.push(ListAction::KeepIt);
            }
        });
    }
    for kind in [ListKind::Rules, ListKind::Maps, ListKind::Areas, ListKind::Gathered, ListKind::Looks] {
        ui.add_space(4.0);
        ui.label(RichText::new(kind.key().to_uppercase()).small().strong());
        let things = file.names(NameKind::Thing);
        let rows: Vec<Row> = if kind == ListKind::Looks {
            things
                .iter()
                .map(|x| (kind, x.as_str(), x.as_str(), true))
                .collect()
        } else {
            file.list(kind)
                .iter()
                .map(|x| (kind, x.id.as_str(), x.title(), x.on))
                .collect()
        };
        for entry in &rows {
            let used = kind == ListKind::Rules && lit.iter().any(|x| x == entry.1);
            if row(ui, *entry, &state, used, info(kind, entry.1), &mut actions) {
                now = Some((kind, entry.1.to_string()));
            }
        }
        if rows.is_empty() {
            let text = match kind {
                ListKind::Rules => "No rules yet",
                ListKind::Maps => "No maps yet: they say what the space is like at each spot",
                ListKind::Areas => "No areas yet: needs and tags that rules share",
                ListKind::Gathered => "None yet: smaller things that rules gather round theirs",
                ListKind::Looks => "The rules name no things yet",
            };
            ui.label(RichText::new(text).small().weak());
        }
        ui.horizontal(|ui| match kind {
            ListKind::Rules => {
                if ui
                    .button("+ Add rule")
                    .on_hover_text("Runs after the others. Drag it up to have it choose its spots earlier")
                    .clicked()
                {
                    actions.push(ListAction::AddRule);
                }
                if let Some((_, piece)) = &*state.clipboard {
                    if ui
                        .small_button("Paste")
                        .on_hover_text(format!("Paste {}", piece.title()))
                        .clicked()
                    {
                        actions.push(ListAction::Paste);
                    }
                }
            }
            ListKind::Maps => {
                ui.menu_button("+ Add map", |ui| {
                    for x in MapType::ALL {
                        if ui.button(x.name()).on_hover_text(x.help()).clicked() {
                            actions.push(ListAction::AddMap(x));
                            ui.close_menu();
                        }
                    }
                });
            }
            ListKind::Areas => {
                if ui.button("+ Add area").clicked() {
                    actions.push(ListAction::AddArea);
                }
            }
            ListKind::Gathered => {
                if ui.button("+ Add gathered").clicked() {
                    actions.push(ListAction::AddGathered);
                }
            }
            ListKind::Looks => {}
        });
        // dropped below the rows: to the end
        if kind != ListKind::Looks {
            let rest = ui.allocate_response(egui::vec2(ui.available_width(), 6.0), Sense::hover());
            if let Some(from) = rest
                .dnd_release_payload::<(ListKind, String)>()
                .filter(|x| x.0 == kind)
            {
                actions.push(ListAction::Move(kind, from.1.clone(), None));
            }
        }
    }
    if now != hovered {
        ui.ctx().request_repaint();
    }
    *state.hovered = now;
    let mut changed = false;
    for action in actions {
        changed |= apply(file, action, &mut state);
    }
    changed
}

/// True while the pointer is on it.
fn row(ui: &mut Ui, (kind, id, title, on): Row, state: &ListState, used: bool, info: RowInfo, actions: &mut Vec<ListAction>) -> bool {
    let owned = || id.to_string();
    ui.push_id((kind, id), |ui| {
        ui.horizontal(|ui| {
            if kind == ListKind::Rules {
                let mut on = on;
                if ui
                    .checkbox(&mut on, "")
                    .on_hover_text("Off leaves the rule out")
                    .changed()
                {
                    actions.push(ListAction::Toggle(owned()));
                }
            }
            if let Some(colour) = info.colour {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                ui.painter().rect_filled(rect, 2.0, colour);
            }
            if let Some((_, _, draft)) = state.renaming.as_ref().filter(|x| x.0 == kind && x.1 == id) {
                let mut draft = draft.clone();
                let edit = ui.add(egui::TextEdit::singleline(&mut draft).desired_width(110.0));
                // asked for once: asking every frame would never let it go, and so never rename
                if !edit.has_focus() && !edit.lost_focus() {
                    edit.request_focus();
                }
                if edit.lost_focus() {
                    actions.push(ListAction::Rename(kind, owned(), draft));
                } else if edit.changed() {
                    actions.push(ListAction::Rename(kind, owned(), format!("\u{1}{draft}")));
                }
                return false;
            }
            let chosen = *state.selection == Selection::Piece(kind, owned());
            let mut text = RichText::new(title);
            if !on {
                text = text.color(Color32::from_gray(110));
            } else if used {
                text = text.color(colours::MARKED).strong();
            }
            if state.alone.as_deref() == Some(id) && kind == ListKind::Rules {
                text = text.underline();
            }
            let response = ui
                .add(egui::SelectableLabel::new(chosen, text))
                .interact(Sense::click_and_drag());
            if kind != ListKind::Looks {
                response.dnd_set_drag_payload((kind, owned()));
                if let Some(from) = response
                    .dnd_release_payload::<(ListKind, String)>()
                    .filter(|x| x.0 == kind && x.1 != id)
                {
                    actions.push(ListAction::Move(kind, from.1.clone(), Some(owned())));
                }
            }
            if response.clicked() {
                actions.push(ListAction::Select(kind, owned()));
            }
            if response.double_clicked() {
                actions.push(ListAction::StartRename(kind, owned()));
            }
            response.context_menu(|ui| {
                let mut item = |ui: &mut Ui, label: &str, action: ListAction| {
                    if ui.button(label).clicked() {
                        actions.push(action);
                        ui.close_menu();
                    }
                };
                item(ui, "Rename", ListAction::StartRename(kind, owned()));
                if kind == ListKind::Looks {
                    return;
                }
                item(ui, "Duplicate", ListAction::Duplicate(kind, owned()));
                item(ui, "Copy", ListAction::Copy(kind, owned()));
                if state.clipboard.is_some() {
                    item(ui, "Paste", ListAction::Paste);
                }
                if kind == ListKind::Rules {
                    item(ui, if state.alone.as_deref() == Some(id) { "Show all" } else { "Show alone" }, ListAction::Alone(owned()));
                }
                item(ui, "Move up", ListAction::Up(kind, owned()));
                item(ui, "Move down", ListAction::Down(kind, owned()));
                ui.separator();
                item(ui, "Delete", ListAction::Delete(kind, owned()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(x) = &info.warning {
                    ui.label(RichText::new("!").strong().color(colours::WARNING))
                        .on_hover_text(x);
                }
                ui.label(RichText::new(&info.count).small().weak());
            });
            response.hovered()
        })
        .inner
    })
    .inner
}

fn add(file: &mut PlacementFile, kind: ListKind, piece: Piece, after: Option<usize>, state: &mut ListState) -> bool {
    *state.selection = Selection::Piece(kind, piece.id.clone());
    let list = file.list_mut(kind);
    list.insert(after.map_or(list.len(), |x| (x + 1).min(list.len())), piece);
    true
}

/// Does `action` to `file`. True when the file changed.
pub fn apply(file: &mut PlacementFile, action: ListAction, state: &mut ListState) -> bool {
    let place = |file: &PlacementFile, kind: ListKind, id: &str| file.list(kind).iter().position(|x| x.id == id);
    match action {
        ListAction::Select(kind, id) => {
            *state.selection = Selection::Piece(kind, id);
            false
        }
        ListAction::Toggle(id) => file
            .rules
            .iter_mut()
            .find(|x| x.id == id)
            .map(|x| x.on = !x.on)
            .is_some(),
        ListAction::StartRename(kind, id) => {
            let title = file
                .find(kind, &id)
                .map_or(id.clone(), |x| x.title().to_string());
            *state.renaming = Some((kind, id, title));
            false
        }
        ListAction::Rename(kind, id, name) => {
            if let Some(typing) = name.strip_prefix('\u{1}') {
                *state.renaming = Some((kind, id, typing.to_string()));
                return false;
            }
            *state.renaming = None;
            if kind == ListKind::Rules {
                // its id stays, as its random choices come from it
                let name = if name.trim() == id { "" } else { name.trim() };
                return file
                    .rules
                    .iter_mut()
                    .find(|x| x.id == id && x.name != name)
                    .map(|x| x.name = name.to_string())
                    .is_some();
            }
            let renamed = file.rename(kind.names(), &id, &name);
            if renamed && *state.selection == Selection::Piece(kind, id) {
                *state.selection = Selection::Piece(kind, name.trim().to_string());
            }
            renamed
        }
        ListAction::Delete(kind, id) => {
            let users = file.uses(kind.names(), &id);
            if users.is_empty() {
                return apply(file, ListAction::DeleteAnyway(kind, id), state);
            }
            *state.deleting = Some((kind, id, users));
            false
        }
        ListAction::DeleteAnyway(kind, id) => {
            *state.deleting = None;
            let Some(i) = place(file, kind, &id).filter(|_| kind != ListKind::Looks) else { return false };
            file.list_mut(kind).remove(i);
            if *state.selection == Selection::Piece(kind, id.clone()) {
                *state.selection = Selection::File;
            }
            if state.alone.as_deref() == Some(id.as_str()) && kind == ListKind::Rules {
                *state.alone = None;
            }
            true
        }
        ListAction::KeepIt => {
            *state.deleting = None;
            false
        }
        ListAction::Duplicate(kind, id) => {
            let Some(i) = place(file, kind, &id).filter(|_| kind != ListKind::Looks) else { return false };
            let mut copy = file.list(kind)[i].clone();
            copy.id = file.new_id(kind, &id);
            if !copy.name.is_empty() {
                copy.name = format!("{} copy", copy.name);
            }
            add(file, kind, copy, Some(i), state)
        }
        ListAction::Copy(kind, id) => {
            if let Some(x) = file.find(kind, &id) {
                *state.clipboard = Some((kind, x.clone()));
            }
            false
        }
        ListAction::Paste => {
            let Some((kind, mut piece)) = state.clipboard.clone() else { return false };
            piece.id = file.new_id(kind, &piece.id);
            let after = match &*state.selection {
                Selection::Piece(x, id) if *x == kind => place(file, kind, id),
                _ => None,
            };
            add(file, kind, piece, after, state)
        }
        ListAction::AddRule => {
            let mut rule = Piece::new(Owner::Rule, &file.new_id(ListKind::Rules, "rule"));
            let thing = (1..)
                .map(|n| format!("thing {n}"))
                .find(|x| !file.names(NameKind::Thing).contains(x))
                .unwrap_or_default();
            rule.set("things", Setting::Amounts(vec![(thing, 1.0)]));
            add(file, ListKind::Rules, rule, None, state)
        }
        ListAction::AddMap(kind) => {
            let map = Piece::new(Owner::Map(kind), &file.new_id(ListKind::Maps, kind.name()));
            add(file, ListKind::Maps, map, None, state)
        }
        ListAction::AddArea => {
            let area = Piece::new(Owner::Area, &file.new_id(ListKind::Areas, "area"));
            add(file, ListKind::Areas, area, None, state)
        }
        ListAction::AddGathered => {
            let mut piece = Piece::new(Owner::Gathered, &file.new_id(ListKind::Gathered, "gathered"));
            piece.set("things", Setting::Amounts(vec![("small thing".to_string(), 1.0)]));
            add(file, ListKind::Gathered, piece, None, state)
        }
        ListAction::Move(kind, id, before) => {
            let Some(from) = place(file, kind, &id).filter(|_| before.as_ref() != Some(&id)) else { return false };
            let piece = file.list_mut(kind).remove(from);
            let to = before
                .and_then(|x| place(file, kind, &x))
                .unwrap_or(file.list(kind).len());
            file.list_mut(kind).insert(to, piece);
            from != to
        }
        ListAction::Up(kind, id) => {
            let Some(i) = place(file, kind, &id).filter(|x| *x > 0) else { return false };
            file.list_mut(kind).swap(i, i - 1);
            true
        }
        ListAction::Down(kind, id) => {
            let Some(i) = place(file, kind, &id).filter(|x| *x + 1 < file.list(kind).len()) else { return false };
            file.list_mut(kind).swap(i, i + 1);
            true
        }
        ListAction::Alone(id) => {
            *state.alone = if state.alone.as_ref() == Some(&id) { None } else { Some(id) };
            false
        }
    }
}
