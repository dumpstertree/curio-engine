//! The inspector's widget for each kind of field: every number has a slider and a box, hovering says what it does and
//! its units, and a field changed from its default is marked and can be put back.
use crate::colours::MARKED;
use crate::curve_widget::curve;
use crate::known::Known;
use curio_editor_api::egui::{self, RichText, Ui};
use std::collections::BTreeMap;
use surfaces_core::{Colour, Field, FieldKind, Follows, Setting};

fn hover(field: &Field) -> String {
    let unit = if field.unit.is_empty() { String::new() } else { format!(" ({})", field.unit) };
    format!("{}{unit}", field.help)
}

fn colour_button(ui: &mut Ui, c: &mut Colour) -> bool {
    let mut value = c.rgb;
    let changed = ui.color_edit_button_rgb(&mut value).changed();
    if changed {
        *c = Colour { rgb: value };
    }
    changed
}

// the top of a slider: the field's own range, cut down where it is far wider than anyone needs
fn slider_range(field: &Field, value: f32) -> (f32, f32) {
    let hi: f32 = match (field.name, field.group) {
        ("size", "Pattern") => 4.0,
        ("size", _) | ("length", _) => 8.0,
        ("gap" | "width", _) => 0.3,
        ("spread" | "rivets" | "border", _) => 2.0,
        ("near", _) => 5.0,
        _ if field.max > 1000.0 => 1000.0,
        _ => field.max,
    };
    (field.min, hi.max(value).min(field.max))
}

fn number(ui: &mut Ui, field: &Field, value: &mut f32, whole: bool) -> bool {
    let (lo, hi) = slider_range(field, *value);
    let mut slider = egui::Slider::new(value, lo..=hi).clamping(egui::SliderClamping::Never);
    if whole {
        slider = slider.integer();
    } else if lo > 0.0 && hi / lo >= 100.0 {
        slider = slider.logarithmic(true);
    }
    if !field.unit.is_empty() {
        slider = slider.suffix(format!(" {}", field.unit));
    }
    let changed = ui.add(slider).on_hover_text(hover(field)).changed();
    *value = value.clamp(field.min, field.max);
    changed
}

/// One field's row: its name, marked when changed, a button that puts it back, and its widget. True when it changed.
/// `lit` takes what a `follows` menu that is open points at.
pub fn field_row(ui: &mut Ui, id: &str, field: &'static Field, settings: &mut BTreeMap<String, Setting>, known: &Known, lit: &mut Option<Follows>) -> bool {
    let mut setting = settings
        .get(field.name)
        .cloned()
        .unwrap_or_else(|| field.default.setting());
    let set = settings.contains_key(field.name);
    let mut changed = false;
    let mut reset = false;
    ui.horizontal(|ui| {
        let name = RichText::new(field.name);
        ui.label(if set { name.color(MARKED) } else { name })
            .on_hover_text(hover(field));
        if set
            && ui
                .small_button("↺")
                .on_hover_text("Put back the default")
                .clicked()
        {
            reset = true;
        }
    });
    ui.push_id((id, field.group, field.name), |ui| {
        ui.indent(field.name, |ui| changed = widget(ui, field, &mut setting, known, lit));
    });
    if reset {
        settings.remove(field.name);
        return true;
    }
    if changed {
        let mut fixes = vec![];
        settings.insert(field.name.to_string(), surfaces_core::clamped(field, setting, field.name, &mut fixes));
    }
    changed
}

fn widget(ui: &mut Ui, field: &'static Field, setting: &mut Setting, known: &Known, lit: &mut Option<Follows>) -> bool {
    let mut changed = false;
    match (field.kind, setting) {
        (FieldKind::Number, Setting::Number(x)) => changed = number(ui, field, x, false),
        (FieldKind::Whole, Setting::Number(x)) => changed = number(ui, field, x, true),
        (FieldKind::Toggle, Setting::Toggle(x)) => changed = ui.checkbox(x, "").on_hover_text(hover(field)).changed(),
        (FieldKind::Text, Setting::Text(x)) if field.name == "placement" => changed = pick(ui, x, &known.placements, "none in this project", &hover(field)),
        (FieldKind::Text, Setting::Text(x)) => {
            changed = ui
                .text_edit_singleline(x)
                .on_hover_text(hover(field))
                .changed();
        }
        (FieldKind::Choice(names), Setting::Text(x)) => changed = choice(ui, field, names, x, lit),
        (FieldKind::Picture, Setting::Text(x)) => changed = pick(ui, x, &known.pictures, "There is no .png or .jpg in this project's assets", &hover(field)),
        (FieldKind::Map, Setting::Text(x)) => changed = pick(ui, x, &known.maps, "This place has no maps", &hover(field)),
        (FieldKind::Spot, Setting::Text(x)) => changed = pick(ui, x, &known.spots, "This place has no shapes or spots", &hover(field)),
        (FieldKind::Two, Setting::Numbers(list)) => {
            let titles = if field.name == "offset" { ["across", "down"] } else { ["along", "across"] };
            for (title, x) in titles.iter().zip(list.iter_mut()) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*title).small().weak());
                    changed |= number(ui, field, x, false);
                });
            }
        }
        (FieldKind::Clear, Setting::Weights(list)) => changed = names(ui, list, &known.shapes, "shape", "This place has no shapes", 0.5, field),
        (FieldKind::Needs | FieldKind::Likes, Setting::Spans(list)) => changed = spans(ui, list, field, known),
        (FieldKind::Colour, Setting::Colour(Some(c))) => changed = colour_button(ui, c),
        (FieldKind::Colours, Setting::Colours(list)) => {
            ui.horizontal_wrapped(|ui| {
                let mut remove = None;
                let several = list.len() > 1;
                for (i, c) in list.iter_mut().enumerate() {
                    changed |= colour_button(ui, c);
                    if several && ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    list.remove(i);
                    changed = true;
                }
                if ui
                    .small_button("+")
                    .on_hover_text("Another colour")
                    .clicked()
                {
                    let last = list.last().copied().unwrap_or_default();
                    list.push(last.mix(Colour::new(1.0, 1.0, 1.0), 0.12));
                    changed = true;
                }
            });
        }
        (FieldKind::Seeds, Setting::Numbers(list)) => {
            ui.horizontal_wrapped(|ui| {
                let mut remove = None;
                for (i, x) in list.iter_mut().enumerate() {
                    changed |= ui
                        .add(egui::DragValue::new(x).speed(1.0).range(0.0..=1e9))
                        .changed();
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    list.remove(i);
                    changed = true;
                }
                if ui.small_button("+").clicked() {
                    list.push(list.iter().cloned().fold(0.0, f32::max) + 1.0);
                    changed = true;
                }
            });
        }
        (FieldKind::Curve, Setting::Curve(c)) => changed = curve(ui, "curve", c, field.max.max(1.0), "new to ruin"),
        (_, other) => {
            ui.label(RichText::new(format!("{other:?}")).weak());
        }
    }
    changed
}

// one of `choices`, or none
fn pick(ui: &mut Ui, name: &mut String, choices: &[String], without: &str, hint: &str) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt("pick")
        .selected_text(if name.is_empty() { "none" } else { name.as_str() })
        .show_ui(ui, |ui| {
            changed |= ui.selectable_value(name, String::new(), "none").changed();
            if choices.is_empty() {
                ui.label(RichText::new(without).weak());
            }
            for x in choices {
                changed |= ui.selectable_value(name, x.clone(), x.as_str()).changed();
            }
        })
        .response
        .on_hover_text(hint);
    changed
}

// one of the names. While the menu of a `follows` is open it says which is pointed at
fn choice(ui: &mut Ui, field: &Field, names: &[&str], x: &mut String, lit: &mut Option<Follows>) -> bool {
    let mut changed = false;
    let mut over = None;
    let open = egui::ComboBox::from_id_salt("choice")
        .selected_text(x.as_str())
        .show_ui(ui, |ui| {
            for name in names {
                let response = ui.selectable_value(x, name.to_string(), *name);
                if response.hovered() {
                    over = Some(*name);
                }
                changed |= response.changed();
            }
        });
    if field.name == "follows" && open.inner.is_some() {
        *lit = Some(Follows::parse(over.unwrap_or(x)));
    }
    open.response.on_hover_text(hover(field));
    changed
}

// a list of names, each with a number, that more can be picked for
fn names(ui: &mut Ui, list: &mut Vec<(String, f32)>, choices: &[String], what: &str, without: &str, usual: f32, field: &Field) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (i, (name, amount)) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(name.as_str());
            let mut drag = egui::DragValue::new(amount)
                .speed(0.05)
                .range(field.min..=field.max);
            if !field.unit.is_empty() {
                drag = drag.suffix(format!(" {}", field.unit));
            }
            changed |= ui.add(drag).on_hover_text(hover(field)).changed();
            if ui.small_button("×").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if let Some(name) = add_menu(ui, what, choices, without) {
        list.push((name, usual));
        changed = true;
    }
    changed
}

fn add_menu(ui: &mut Ui, what: &str, choices: &[String], without: &str) -> Option<String> {
    let mut picked = None;
    ui.menu_button(format!("+ {what}"), |ui| {
        if choices.is_empty() {
            ui.label(RichText::new(without).weak());
        }
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for name in choices {
                    if ui.button(name).clicked() {
                        picked = Some(name.clone());
                        ui.close_menu();
                    }
                }
            });
    });
    picked
}

// maps with a range each, or with what is liked and how much
fn spans(ui: &mut Ui, list: &mut Vec<(String, [f32; 2])>, field: &Field, known: &Known) -> bool {
    let mut changed = false;
    let mut remove = None;
    let titles = if field.kind == FieldKind::Needs { ["from", "to"] } else { ["at", "weight"] };
    for (i, (name, span)) in list.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label(name.as_str());
                if ui.small_button("×").clicked() {
                    remove = Some(i);
                }
            });
            for (title, x) in titles.iter().zip(span.iter_mut()) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*title).small().weak());
                    changed |= ui
                        .add(egui::Slider::new(x, 0.0..=1.0))
                        .on_hover_text(hover(field))
                        .changed();
                });
            }
            if field.kind == FieldKind::Needs && span[0] > span[1] {
                span.swap(0, 1);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    let mut choices = known.maps.clone();
    choices.retain(|x| !list.iter().any(|y| y.0 == *x));
    if let Some(name) = add_menu(ui, "map", &choices, "Every map is there already") {
        list.push((name, if field.kind == FieldKind::Needs { [0.5, 1.0] } else { [1.0, 0.5] }));
        changed = true;
    }
    changed
}
