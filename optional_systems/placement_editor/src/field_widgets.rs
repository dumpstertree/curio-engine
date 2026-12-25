//! The inspector's widget for each kind of field, as in the plant designer: every number has a slider and a box, hovering
//! says what it does and its units, and a field changed from its default is marked and can be put back.
use crate::curve_widget::curve;
use crate::{Known, colours, graph_widget};
use curio_editor_api::egui::{self, Color32, RichText, Ui};
use placement_core::{Around, At, Colour, DataValue, FIELDS, Field, FieldKind, Like, NameKind, Owner, Piece, Setting, Turn, clamped, data_text, read_data};

fn hover(field: &Field) -> String {
    let unit = if field.unit.is_empty() { String::new() } else { format!(" ({})", field.unit) };
    format!("{}{unit}", field.help)
}

// the top of a slider: the field's own range, cut down where it is far wider than anyone needs
fn slider_range(field: &Field, value: f32) -> (f32, f32) {
    let wide = |usual: f32| (usual.max(value), if field.min < 0.0 { (-usual).min(value) } else { field.min });
    let (high, low) = match (field.name, field.unit) {
        ("size" | "range", _) => wide(40.0),
        (_, "units") => wide(20.0),
        (_, "×") => wide(4.0),
        ("max", _) => wide(400.0),
        ("count" | "group", _) => wide(20.0),
        ("things", _) => wide(10.0),
        ("reseed", _) => wide(100.0),
        _ => (field.max, field.min),
    };
    (low.max(field.min), high.min(field.max))
}

fn number(ui: &mut Ui, field: &Field, value: &mut f32) -> bool {
    let (low, high) = slider_range(field, *value);
    let whole = matches!(field.kind, FieldKind::Whole | FieldKind::WholeSpan);
    let mut slider = egui::Slider::new(value, low..=high).clamping(egui::SliderClamping::Never);
    if whole {
        slider = slider.integer();
    } else if low > 0.0 && high / low >= 100.0 {
        slider = slider.logarithmic(true);
    }
    if !field.unit.is_empty() {
        slider = slider.suffix(format!(" {}", field.unit));
    }
    let changed = ui.add(slider).on_hover_text(hover(field)).changed();
    *value = value.clamp(field.min, field.max);
    changed
}

/// Every field of `piece` in its folds, those of the first open. `inherited` are what a rule gets from the one it starts from.
pub fn fields(ui: &mut Ui, piece: &mut Piece, inherited: Option<&Piece>, known: &Known) -> bool {
    let owner = piece.owner;
    let mut groups: Vec<&str> = vec![];
    for field in FIELDS.iter().filter(|x| x.takes(owner)) {
        if !groups.contains(&field.group) {
            groups.push(field.group);
        }
    }
    let mut changed = false;
    for (i, group) in groups.into_iter().enumerate() {
        let list: Vec<&'static Field> = FIELDS
            .iter()
            .filter(|x| x.takes(owner) && x.group == group)
            .collect();
        let used = list.iter().any(|f| piece.settings.contains_key(f.name));
        egui::CollapsingHeader::new(RichText::new(group).strong())
            .id_salt(("placement_group", owner.word(), group))
            .default_open(used || i == 0)
            .show(ui, |ui| {
                for field in list {
                    changed |= field_row(ui, piece, field, inherited, known);
                }
            });
    }
    changed
}

/// One field's row: its name (marked when changed, grey when inherited), a button that puts it back, and its widget.
fn field_row(ui: &mut Ui, piece: &mut Piece, field: &'static Field, inherited: Option<&Piece>, known: &Known) -> bool {
    let set = piece.settings.contains_key(field.name);
    let from = inherited
        .and_then(|x| x.settings.get(field.name))
        .filter(|_| !set);
    let mut setting = from.cloned().unwrap_or_else(|| piece.get(field.name));
    let (mut changed, mut reset) = (false, false);
    ui.horizontal(|ui| {
        let name = RichText::new(field.name.replace('_', " "));
        let name = if set { name.color(colours::MARKED).strong() } else { name };
        ui.label(name).on_hover_text(hover(field));
        if from.is_some() {
            ui.label(RichText::new("inherited").small().weak())
                .on_hover_text("From the rule it starts from, until it is changed here");
        }
        let back = if inherited.is_some_and(|x| x.settings.contains_key(field.name)) { "Put back what it inherits" } else { "Put back the default" };
        reset = set && ui.small_button("↺").on_hover_text(back).clicked();
    });
    ui.push_id((piece.owner.word(), &piece.id, field.name), |ui| {
        ui.indent(field.name, |ui| {
            if from.is_some() {
                let grey = ui.visuals().weak_text_color();
                ui.visuals_mut().override_text_color = Some(grey);
            }
            changed = widget(ui, field, &mut setting, known);
        });
    });
    if reset {
        piece.settings.remove(field.name);
        return true;
    }
    if changed {
        piece.set(field.name, clamped(field, setting, field.name, &mut vec![]));
    }
    changed
}

/// Text that is taken over when the user leaves it, so half a word is never a name.
pub fn typed(ui: &mut Ui, salt: &str, text: &str, width: f32) -> Option<String> {
    let id = ui.make_persistent_id(salt);
    let mut draft = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or(text.to_string());
    let response = ui.add(
        egui::TextEdit::singleline(&mut draft)
            .id(id.with("edit"))
            .desired_width(width),
    );
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, draft));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    (response.lost_focus() && draft != text).then_some(draft)
}

/// A name to pick from those there are, or to type. Flagged when nothing supplies it.
pub fn name(ui: &mut Ui, salt: &str, kind: NameKind, text: &mut String, known: &Known) -> bool {
    let mut changed = false;
    if let Some(x) = typed(ui, salt, text, 96.0) {
        *text = x.trim().to_string();
        changed = true;
    }
    ui.menu_button("▾", |ui| {
        let list = known.of(kind);
        if list.is_empty() {
            ui.label(RichText::new(format!("There is no {} yet", kind.word())).weak());
        }
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                for x in list {
                    if ui.selectable_label(x == text, x).clicked() {
                        *text = x.clone();
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
    })
    .response
    .on_hover_text(format!("Pick a {}", kind.word()));
    if !text.is_empty() && !known.has(kind, text) {
        ui.label(RichText::new("?").strong().color(colours::WARNING))
            .on_hover_text(format!("Nothing supplies a {} called {text}. It counts as empty until something does", kind.word()));
    }
    changed
}

/// A button that offers the names not in `taken` yet, and one to type over.
fn add_name(ui: &mut Ui, kind: NameKind, taken: &[String], known: &Known) -> Option<String> {
    let mut out = None;
    ui.menu_button(format!("+ {}", kind.word()), |ui| {
        for x in known.of(kind).iter().filter(|x| !taken.contains(x)) {
            if ui.button(x).clicked() {
                out = Some(x.clone());
                ui.close_menu();
            }
        }
        if ui
            .button("Another name")
            .on_hover_text("Added as a word to type over")
            .clicked()
        {
            let fresh = |n: usize| if n == 1 { kind.word().to_string() } else { format!("{} {n}", kind.word()) };
            out = (1..).map(fresh).find(|x| !taken.contains(x));
            ui.close_menu();
        }
    });
    out
}

/// Rows of names with something each, to rename, change, remove and add. `row` draws under the name.
fn named_rows<T: Clone>(ui: &mut Ui, kind: NameKind, list: &mut Vec<(String, T)>, new: T, known: &Known, mut row: impl FnMut(&mut Ui, &str, &mut T) -> bool) -> bool {
    let mut changed = false;
    let mut remove = None;
    let taken: Vec<String> = list.iter().map(|x| x.0.clone()).collect();
    for (i, (key, value)) in list.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                let mut text = key.clone();
                if name(ui, "name", kind, &mut text, known) && !text.is_empty() && !taken.contains(&text) {
                    *key = text;
                    changed = true;
                }
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
            });
            changed |= row(ui, key, value);
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if let Some(x) = add_name(ui, kind, &taken, known) {
        list.push((x, new));
        changed = true;
    }
    changed
}

fn widget(ui: &mut Ui, field: &'static Field, setting: &mut Setting, known: &Known) -> bool {
    let mut changed = false;
    match (field.kind, setting) {
        (FieldKind::Number | FieldKind::Whole, Setting::Number(x)) => changed = number(ui, field, x),
        (FieldKind::Toggle, Setting::Toggle(x)) => changed = ui.checkbox(x, "").on_hover_text(hover(field)).changed(),
        (FieldKind::Choice(names), Setting::Text(x)) => {
            egui::ComboBox::from_id_salt("choice")
                .selected_text(x.as_str())
                .show_ui(ui, |ui| {
                    for name in names {
                        changed |= ui.selectable_value(x, name.to_string(), *name).changed();
                    }
                });
        }
        (FieldKind::Text | FieldKind::Model, Setting::Text(x)) => {
            let hint = if field.kind == FieldKind::Model { "path of a .glb in assets" } else { "" };
            changed = ui
                .add(egui::TextEdit::singleline(x).hint_text(hint))
                .on_hover_text(hover(field))
                .changed();
        }
        (FieldKind::Name(kind), Setting::Text(x)) => {
            ui.horizontal(|ui| changed = name(ui, "name", kind, x, known));
        }
        (FieldKind::Names(kind), Setting::Names(list)) => {
            let mut rows: Vec<(String, ())> = list.iter().map(|x| (x.clone(), ())).collect();
            changed = named_rows(ui, kind, &mut rows, (), known, |_, _, _| false);
            *list = rows.into_iter().map(|x| x.0).collect();
        }
        (FieldKind::Span | FieldKind::WholeSpan | FieldKind::Ends, Setting::Span(span)) => {
            let labels = if field.kind == FieldKind::Ends { ["0 is", "1 is"] } else { ["from", "to"] };
            for (i, label) in labels.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).small().weak());
                    let moved = number(ui, field, &mut span[i]);
                    changed |= moved;
                    // an end dragged past the other takes it along
                    if moved && field.kind != FieldKind::Ends && span[0] > span[1] {
                        span[1 - i] = span[i];
                    }
                });
            }
        }
        (FieldKind::Amounts(kind), Setting::Amounts(list)) => {
            let new = if field.max <= 1.0 { 1.0 } else { 1.0f32.max(field.min) };
            changed = named_rows(ui, kind, list, new, known, |ui, _, x| number(ui, field, x));
        }
        (FieldKind::Needs, Setting::Needs(list)) => {
            changed = named_rows(ui, NameKind::Map, list, [0.3, 1.0], known, |ui, map, x| graph_widget::range(ui, known.bars.get(map), x));
        }
        (FieldKind::Likes, Setting::Likes(list)) => {
            let new = Like { at: 1.0, weight: 0.5 };
            changed = named_rows(ui, NameKind::Map, list, new, known, |ui, map, x| graph_widget::peak(ui, known.bars.get(map), x));
        }
        (FieldKind::Curve, Setting::Curve(x)) => changed = curve(ui, x),
        (FieldKind::Turn, Setting::Turn(turn)) => {
            let (shown, mut shape) = match &*turn {
                Turn::Any => ("any", String::new()),
                Turn::DownSlope => ("down the slope", String::new()),
                Turn::Toward(x) => ("toward", x.clone()),
                Turn::Away(x) => ("away from", x.clone()),
            };
            let kept = if shape.is_empty() {
                known
                    .of(NameKind::Shape)
                    .first()
                    .cloned()
                    .unwrap_or("shape".to_string())
            } else {
                shape.clone()
            };
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("turn")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (label, value) in [("any", Turn::Any), ("toward", Turn::Toward(kept.clone())), ("away from", Turn::Away(kept.clone())), ("down the slope", Turn::DownSlope)] {
                            if ui.selectable_label(label == shown, label).clicked() {
                                *turn = value;
                                changed = true;
                            }
                        }
                    });
                if let (Turn::Toward(x) | Turn::Away(x), false) = (&mut *turn, changed) {
                    if name(ui, "shape", NameKind::Shape, &mut shape, known) {
                        *x = shape;
                        changed = true;
                    }
                }
            });
        }
        (FieldKind::At, Setting::At(at)) => {
            ui.horizontal(|ui| {
                let along = matches!(at, At::Along(_));
                egui::ComboBox::from_id_salt("at")
                    .selected_text(if along { "along" } else { "anywhere" })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(!along, "anywhere").clicked() {
                            *at = At::Anywhere;
                            changed = true;
                        }
                        if ui.selectable_label(along, "along").clicked() && !along {
                            *at = At::Along(
                                known
                                    .of(NameKind::Shape)
                                    .first()
                                    .cloned()
                                    .unwrap_or("shape".to_string()),
                            );
                            changed = true;
                        }
                    });
                if let At::Along(x) = at {
                    changed |= name(ui, "shape", NameKind::Shape, x, known);
                }
            });
        }
        (FieldKind::Around, Setting::Around(list)) => changed = around(ui, list, known),
        (FieldKind::Data, Setting::Data(data)) => changed = values(ui, data),
        (FieldKind::Colour, Setting::Colour(colour)) => {
            ui.horizontal(|ui| {
                let mut on = colour.is_some();
                if ui
                    .checkbox(&mut on, "")
                    .on_hover_text(hover(field))
                    .changed()
                {
                    *colour = on.then_some(Colour { rgb: [200, 160, 90] });
                    changed = true;
                }
                if let Some(x) = colour {
                    let [r, g, b] = x.rgb;
                    let mut picked = Color32::from_rgb(r, g, b);
                    if ui.color_edit_button_srgba(&mut picked).changed() {
                        x.rgb = [picked.r(), picked.g(), picked.b()];
                        changed = true;
                    }
                }
            });
        }
        (_, other) => {
            ui.label(RichText::new(format!("{other:?}")).weak());
        }
    }
    changed
}

fn around(ui: &mut Ui, list: &mut Vec<Around>, known: &Known) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, around) in list.iter_mut().enumerate() {
        ui.push_id(i, |ui| match around {
            Around::Named(x) => {
                ui.horizontal(|ui| {
                    changed |= name(ui, "gathered", NameKind::Gathered, x, known);
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
            }
            Around::Own(piece) => {
                let things: Vec<String> = piece
                    .get("things")
                    .amounts()
                    .into_iter()
                    .map(|x| x.0)
                    .collect();
                ui.horizontal(|ui| {
                    ui.label(format!("its own: {}", things.join(", ")));
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
                ui.indent("own", |ui| changed |= fields(ui, piece, None, known));
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    ui.menu_button("+ Gather", |ui| {
        for x in known.of(NameKind::Gathered) {
            if ui.button(x).clicked() {
                list.push(Around::Named(x.clone()));
                changed = true;
                ui.close_menu();
            }
        }
        if ui
            .button("Its own")
            .on_hover_text("A piece only this rule has. Add one under Gathered to share it between rules")
            .clicked()
        {
            let mut piece = Piece::new(Owner::Gathered, "");
            piece.set("things", Setting::Amounts(vec![("small thing".to_string(), 1.0)]));
            list.push(Around::Own(piece));
            changed = true;
            ui.close_menu();
        }
    });
    changed
}

fn values(ui: &mut Ui, data: &mut placement_core::Data) -> bool {
    let mut change: Option<(String, Option<(String, DataValue)>)> = None;
    for (key, value) in data.iter() {
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                if let Some(x) = typed(ui, "key", key, 80.0).filter(|x| !x.trim().is_empty() && !data.contains_key(x)) {
                    change = Some((key.clone(), Some((x, value.clone()))));
                }
                ui.label("=");
                let text = data_text(value);
                if text.contains('\n') {
                    ui.label(RichText::new("a list: edit it as text").small().weak())
                        .on_hover_text(text);
                } else if let Some(x) = typed(ui, "value", &text, 90.0) {
                    // text that YAML would read as something broken is kept as text
                    change = Some((key.clone(), Some((key.clone(), read_data(&x).unwrap_or(DataValue::from(x))))));
                }
                if ui.small_button("✕").clicked() {
                    change = Some((key.clone(), None));
                }
            });
        });
    }
    if ui.small_button("+ value").clicked() {
        let key = (1..)
            .map(|n| format!("name {n}"))
            .find(|x| !data.contains_key(x))
            .unwrap_or_default();
        change = Some((String::new(), Some((key, DataValue::from(1)))));
    }
    let Some((old, new)) = change else { return false };
    data.remove(&old);
    data.extend(new);
    true
}
