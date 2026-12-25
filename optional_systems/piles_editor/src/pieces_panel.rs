//! The lists: the pile's pieces and the parts of an opened one, to add, rename, copy, delete, drag to reorder, switch
//! off and show alone, and the rows that open the pile's own fields.
use crate::Selection;
use crate::colours::{self, WARNING};
use crate::piece_action::PieceAction;
use curio_editor_api::egui::{self, Color32, RichText, Sense, Ui};
use piles_core::{Built, PieceFile, PileFile, ShapeType};

const GROUPS: [&str; 4] = ["Heap", "Colours", "Detail levels", "Pile"];

/// What the panel keeps between frames.
pub struct PanelState<'a> {
    pub selection: &'a mut Selection,
    pub alone: &'a mut Option<usize>,
    pub renaming: &'a mut Option<(Selection, String)>,
    pub clipboard: &'a mut Option<PieceFile>,
    pub opened: &'a mut Option<usize>,
}

/// Draws the panel and applies what was done. True when the file changed.
pub fn show(ui: &mut Ui, pile: &mut PileFile, built: &Built, state: &mut PanelState) -> bool {
    let mut actions = vec![];
    if let Some((index, piece)) = state
        .opened
        .and_then(|i| pile.pieces.get(i).map(|x| (i, x)))
    {
        if ui
            .button("‹ Back to the pile")
            .on_hover_text("Shows the whole pile again")
            .clicked()
        {
            actions.push(PieceAction::Open(None));
        }
        ui.label(colours::heading(format!("PARTS OF {}", piece.title().to_uppercase())).small());
        for (i, part) in piece.parts.iter().enumerate() {
            row(ui, part, Selection::Part(index, i), None, state, &mut actions);
        }
        ui.horizontal(|ui| {
            ui.menu_button("+ Add part", |ui| {
                for shape in ShapeType::ALL.into_iter().filter(|x| x.is_simple()) {
                    if ui
                        .button(shape.name())
                        .on_hover_text(shape.help())
                        .clicked()
                    {
                        actions.push(PieceAction::AddPart(index, shape));
                        ui.close_menu();
                    }
                }
            });
            paste(ui, state, &mut actions);
        });
    } else {
        ui.label(colours::heading("PIECES").small())
            .on_hover_text("Put down from the top of the list to the bottom: big ones first, small ones to fill the gaps");
        for (i, piece) in pile.pieces.iter().enumerate() {
            row(ui, piece, Selection::Piece(i), Some(built), state, &mut actions);
        }
        ui.horizontal(|ui| {
            ui.menu_button("+ Add piece", |ui| {
                for shape in ShapeType::ALL {
                    if ui
                        .button(shape.name())
                        .on_hover_text(shape.help())
                        .clicked()
                    {
                        actions.push(PieceAction::AddPiece(shape));
                        ui.close_menu();
                    }
                }
            });
            paste(ui, state, &mut actions);
        });
        ui.separator();
        for group in GROUPS {
            if ui
                .selectable_label(*state.selection == Selection::Pile(group), RichText::new(group.to_uppercase()).small())
                .clicked()
            {
                actions.push(PieceAction::Select(Selection::Pile(group)));
            }
        }
    }
    let mut changed = false;
    for action in actions {
        changed |= apply(pile, action, state);
    }
    changed
}

fn paste(ui: &mut Ui, state: &PanelState, actions: &mut Vec<PieceAction>) {
    if state.clipboard.is_some()
        && ui
            .small_button("Paste")
            .on_hover_text("Paste the copied piece or part")
            .clicked()
    {
        actions.push(PieceAction::Paste);
    }
}

fn row(ui: &mut Ui, piece: &PieceFile, at: Selection, built: Option<&Built>, state: &PanelState, actions: &mut Vec<PieceAction>) {
    ui.horizontal(|ui| {
        let mut on = piece.on;
        if ui
            .checkbox(&mut on, "")
            .on_hover_text("Off leaves it out")
            .changed()
        {
            actions.push(PieceAction::Toggle(at));
        }
        if let Some((_, name)) = state.renaming.as_ref().filter(|x| x.0 == at) {
            let mut name = name.clone();
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
            // asked for once: asking every frame would never let it go, and so never rename
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                actions.push(PieceAction::Rename(at, name));
            } else if edit.changed() {
                actions.push(PieceAction::Typing(at, name));
            }
            return;
        }
        let alone = state.alone.is_some() && *state.alone == at.piece() && at.part().is_none();
        let mut text = RichText::new(format!("{}  ({})", piece.title(), piece.shape.name()));
        if !piece.on {
            text = text.color(Color32::from_gray(110));
        }
        if alone {
            text = text.underline();
        }
        let response = ui
            .add(egui::SelectableLabel::new(*state.selection == at, text))
            .interact(Sense::click_and_drag());
        response.dnd_set_drag_payload(at);
        if let Some(from) = response.dnd_release_payload::<Selection>() {
            actions.push(PieceAction::Move(*from, at));
        }
        if response.clicked() {
            actions.push(PieceAction::Select(at));
        }
        if response.double_clicked() {
            actions.push(PieceAction::StartRename(at));
        }
        response.context_menu(|ui| {
            let mut item = |ui: &mut Ui, label: &str, action: PieceAction| {
                if ui.button(label).clicked() {
                    actions.push(action);
                    ui.close_menu();
                }
            };
            item(ui, "Rename", PieceAction::StartRename(at));
            item(ui, "Duplicate", PieceAction::Duplicate(at));
            item(ui, "Copy", PieceAction::Copy(at));
            if let Selection::Piece(i) = at {
                item(ui, if alone { "Show all" } else { "Show alone" }, PieceAction::Alone(i));
                if piece.shape == ShapeType::Parts {
                    item(ui, "Open its parts", PieceAction::Open(Some(i)));
                }
            }
            item(ui, "Move up", PieceAction::Up(at));
            item(ui, "Move down", PieceAction::Down(at));
            ui.separator();
            item(ui, "Delete", PieceAction::Delete(at));
        });
        if let (Selection::Piece(i), ShapeType::Parts) = (at, piece.shape)
            && ui
                .small_button("›")
                .on_hover_text("Open its parts")
                .clicked()
        {
            actions.push(PieceAction::Open(Some(i)));
        }
        if let Some(built) = built.filter(|_| piece.on) {
            let placed = built.placed.iter().filter(|x| x.id == piece.id).count();
            match built.left_out.iter().find(|x| x.piece == piece.id) {
                Some(lost) => {
                    ui.label(RichText::new(format!("{placed} of {} !", placed + lost.count)).color(WARNING))
                        .on_hover_text(format!("{} left out: {}", lost.count, lost.why.text()));
                }
                None => {
                    ui.label(RichText::new(placed.to_string()).weak())
                        .on_hover_text("How many were placed");
                }
            }
        }
    });
}

// the list `at` is in, and its place there
fn list(pile: &mut PileFile, at: Selection) -> Option<(&mut Vec<PieceFile>, usize)> {
    let (list, i) = match at {
        Selection::Piece(i) => (&mut pile.pieces, i),
        Selection::Part(piece, i) => (&mut pile.pieces.get_mut(piece)?.parts, i),
        Selection::Pile(_) => return None,
    };
    (i < list.len()).then_some((list, i))
}

fn sibling(at: Selection, i: usize) -> Selection {
    match at {
        Selection::Part(piece, _) => Selection::Part(piece, i),
        _ => Selection::Piece(i),
    }
}

/// `piece` with an id none of `list` has, so a copy does not share its random choices.
fn fresh(list: &[PieceFile], piece: &PieceFile) -> PieceFile {
    PieceFile { id: PileFile::new_id(list, &piece.id), ..piece.clone() }
}

/// Does `action` to `pile`. True when the file changed.
pub fn apply(pile: &mut PileFile, action: PieceAction, state: &mut PanelState) -> bool {
    match action {
        PieceAction::Select(at) => {
            *state.selection = at;
            if at.piece() != *state.opened {
                *state.opened = None;
            }
            false
        }
        PieceAction::Toggle(at) => list(pile, at)
            .map(|(list, i)| list[i].on = !list[i].on)
            .is_some(),
        PieceAction::StartRename(at) => {
            *state.renaming = list(pile, at).map(|(list, i)| (at, list[i].title().to_string()));
            false
        }
        PieceAction::Typing(at, name) => {
            *state.renaming = Some((at, name));
            false
        }
        PieceAction::Rename(at, name) => {
            *state.renaming = None;
            let Some((list, i)) = list(pile, at) else { return false };
            let name = name.trim();
            // its id stays, so its random choices do too
            let name = if name == list[i].id { "" } else { name };
            let changed = list[i].name != name;
            list[i].name = name.to_string();
            changed
        }
        PieceAction::Delete(at) => {
            let Some((list, i)) = list(pile, at) else { return false };
            list.remove(i);
            let left = list.len();
            *state.alone = None;
            *state.selection = match at {
                _ if left > 0 => sibling(at, i.min(left - 1)),
                Selection::Part(piece, _) => Selection::Piece(piece),
                _ => Selection::default(),
            };
            true
        }
        PieceAction::Duplicate(at) => {
            let Some((list, i)) = list(pile, at) else { return false };
            let copy = fresh(list, &list[i]);
            list.insert(i + 1, copy);
            *state.alone = None;
            *state.selection = sibling(at, i + 1);
            true
        }
        PieceAction::Copy(at) => {
            *state.clipboard = list(pile, at).map(|(list, i)| list[i].clone());
            false
        }
        PieceAction::Paste => {
            let Some(mut piece) = state.clipboard.clone() else { return false };
            let (list, at): (_, fn(usize, usize) -> Selection) = match *state.opened {
                Some(i) if i < pile.pieces.len() => (&mut pile.pieces[i].parts, Selection::Part),
                _ => (&mut pile.pieces, |_, i| Selection::Piece(i)),
            };
            let part = state.opened.is_some();
            if part && !piece.shape.is_simple() {
                return false;
            }
            if piece.is_part != part {
                // a part has no field for how it lies, and a piece none for its place
                piece.is_part = part;
                piece.settings.remove("size");
                piece.set_shape(piece.shape);
            }
            let after = match *state.selection {
                Selection::Piece(i) if !part => i + 1,
                Selection::Part(_, i) if part => i + 1,
                _ => list.len(),
            }
            .min(list.len());
            list.insert(after, fresh(list, &piece));
            *state.alone = None;
            *state.selection = at(state.opened.unwrap_or(0), after);
            true
        }
        PieceAction::AddPiece(shape) => {
            let mut piece = PieceFile::new(&PileFile::new_id(&pile.pieces, shape.name()), shape);
            if shape == ShapeType::Parts {
                // something to see and take hold of at once
                piece.parts = vec![PieceFile::new_part("block", ShapeType::Block)];
            }
            pile.pieces.push(piece);
            *state.selection = Selection::Piece(pile.pieces.len() - 1);
            *state.opened = None;
            true
        }
        PieceAction::AddPart(index, shape) => {
            let Some(piece) = pile
                .pieces
                .get_mut(index)
                .filter(|x| x.shape == ShapeType::Parts && shape.is_simple())
            else {
                return false;
            };
            piece
                .parts
                .push(PieceFile::new_part(&PileFile::new_id(&piece.parts, shape.name()), shape));
            *state.selection = Selection::Part(index, piece.parts.len() - 1);
            *state.opened = Some(index);
            true
        }
        PieceAction::Move(from, to) => {
            let same = match (from, to) {
                (Selection::Piece(a), Selection::Piece(b)) => a != b,
                (Selection::Part(x, a), Selection::Part(y, b)) => x == y && a != b,
                _ => false,
            };
            let target = to.part().or(to.piece()).unwrap_or(0);
            let Some((list, i)) = list(pile, from).filter(|(list, _)| same && target < list.len()) else { return false };
            let piece = list.remove(i);
            list.insert(target, piece);
            *state.alone = None;
            *state.selection = to;
            true
        }
        PieceAction::Up(at) | PieceAction::Down(at) => {
            let up = matches!(action, PieceAction::Up(_));
            let Some((list, i)) = list(pile, at) else { return false };
            let other = if up { i.checked_sub(1) } else { Some(i + 1).filter(|x| *x < list.len()) };
            let Some(other) = other else { return false };
            list.swap(i, other);
            *state.alone = None;
            *state.selection = sibling(at, other);
            true
        }
        PieceAction::Alone(i) => {
            *state.alone = if *state.alone == Some(i) { None } else { Some(i) };
            false
        }
        PieceAction::Open(at) => {
            *state.opened = at.filter(|i| {
                pile.pieces
                    .get(*i)
                    .is_some_and(|x| x.shape == ShapeType::Parts)
            });
            if let Some(i) = *state.opened {
                *state.selection = if pile.pieces[i].parts.is_empty() { Selection::Piece(i) } else { Selection::Part(i, 0) };
            } else if let Some(i) = state.selection.piece() {
                *state.selection = Selection::Piece(i);
            }
            false
        }
    }
}
