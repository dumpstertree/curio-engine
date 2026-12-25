//! The inspector's widget for each kind of field: every number has a slider and a box, hovering says what it does and
//! its units, a field changed from its default is marked and can be put back, and any number that can follow a field of
//! the ground has a menu of them.
use crate::colours::{FOLLOWS, MARKED};
use crate::curve_widget::curve;
use crate::known::Known;
use covers_core::{Colour, Field, FieldKind, Setting, Value};
use curio_editor_api::egui::{self, RichText, Ui};
use std::collections::BTreeMap;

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
    let hi: f32 = match (field.unit, field.name) {
        (_, "far" | "near" | "gap_size") => 100.0,
        ("m", "width") => 0.3,
        ("m", "height") => 3.0,
        ("m", _) if field.max > 20.0 => 20.0,
        ("m", _) if field.group == "Shape" => 1.0,
        ("to a m²", _) => 1000.0,
        ("triangles", _) => 10_000.0,
        ("s", _) => 60.0,
        ("days", _) => 60.0,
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

/// One field's row: its name (marked when changed, and with a wave when it follows a field of the ground), a button that
/// puts it back, and its widget. True when it changed.
pub fn field_row(ui: &mut Ui, id: &str, field: &'static Field, settings: &mut BTreeMap<String, Setting>, known: &Known) -> bool {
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
        let follows = match &setting {
            Setting::Value(x) => x.by.as_str(),
            Setting::Text(x) if field.kind == FieldKind::Pattern => x.as_str(),
            _ => "",
        };
        if !follows.is_empty() {
            ui.label(RichText::new(format!("~ {follows}")).small().color(FOLLOWS))
                .on_hover_text("It follows this field of the ground");
        }
        if set
            && ui
                .small_button("↺")
                .on_hover_text("Put back the default")
                .clicked()
        {
            reset = true;
        }
    });
    ui.push_id((id, field.name), |ui| {
        ui.indent(field.name, |ui| changed = widget(ui, field, &mut setting, known));
    });
    if reset {
        settings.remove(field.name);
        return true;
    }
    if changed {
        let mut fixes = vec![];
        settings.insert(field.name.to_string(), covers_core::clamped(field, setting, field.name, &mut fixes));
    }
    changed
}

fn widget(ui: &mut Ui, field: &'static Field, setting: &mut Setting, known: &Known) -> bool {
    let mut changed = false;
    match (field.kind, setting) {
        (FieldKind::Number, Setting::Number(x)) => changed = number(ui, field, x, false),
        (FieldKind::Whole, Setting::Number(x)) => changed = number(ui, field, x, true),
        (FieldKind::Toggle, Setting::Toggle(x)) => changed = ui.checkbox(x, "").on_hover_text(hover(field)).changed(),
        (FieldKind::Text, Setting::Text(x)) => {
            let choices = match field.name {
                "placement" => &known.placements,
                "paint" => &known.maps,
                _ => {
                    return ui
                        .text_edit_singleline(x)
                        .on_hover_text(hover(field))
                        .changed();
                }
            };
            changed = pick(ui, x, choices, "none in this project", &hover(field));
        }
        (FieldKind::Pattern, Setting::Text(x)) => changed = follow(ui, x, known),
        (FieldKind::ChoiceOrPath(names), Setting::Text(x)) => {
            egui::ComboBox::from_id_salt("choice")
                .selected_text(x.as_str())
                .show_ui(ui, |ui| {
                    for name in names
                        .iter()
                        .copied()
                        .chain(known.pictures.iter().map(String::as_str))
                    {
                        changed |= ui.selectable_value(x, name.to_string(), name).changed();
                    }
                })
                .response
                .on_hover_text(hover(field));
        }
        (FieldKind::Models, Setting::Weights(list)) => changed = names(ui, list, &known.models, "model", "There is no .glb in this project's assets", 1.0, field),
        (FieldKind::Clear, Setting::Weights(list)) => changed = names(ui, list, &known.shapes, "shape", "This space has no shapes", 0.5, field),
        (FieldKind::Needs | FieldKind::Likes, Setting::Spans(list)) => changed = spans(ui, list, field, known),
        (FieldKind::Varying | FieldKind::Following, Setting::Value(v)) => changed = value(ui, field, v, known),
        (FieldKind::OptionalColour, Setting::Colour(c)) => {
            ui.horizontal(|ui| {
                let mut on = c.is_some();
                if ui.checkbox(&mut on, "").changed() {
                    *c = on.then_some(Colour::new(0.45, 0.38, 0.3));
                    changed = true;
                }
                if let Some(c) = c {
                    changed |= colour_button(ui, c);
                }
            });
        }
        (FieldKind::Pair, Setting::Pair(pair)) => {
            ui.horizontal(|ui| {
                changed |= colour_button(ui, &mut pair[0]);
                ui.label("to");
                changed |= colour_button(ui, &mut pair[1]);
            });
        }
        (FieldKind::Pairs, Setting::Pairs(list)) => {
            let mut remove = None;
            for (i, pair) in list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= colour_button(ui, &mut pair[0]);
                    ui.label("to");
                    changed |= colour_button(ui, &mut pair[1]);
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove.filter(|_| list.len() > 1) {
                list.remove(i);
                changed = true;
            }
            if ui.small_button("+ pair").clicked() {
                let last = *list.last().unwrap_or(&[Colour::new(0.3, 0.5, 0.2); 2]);
                list.push(last);
                changed = true;
            }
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
        (FieldKind::Curve, Setting::Curve(c)) => changed = curve(ui, "curve", c, field.max.max(1.0), "lowest to highest"),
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

// the menu of the file's fields
fn follow(ui: &mut Ui, by: &mut String, known: &Known) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("follow").small().weak());
        changed = pick(ui, by, &known.patterns, "add a field first", "Rises and falls with this field, so neighbours agree");
    });
    changed
}

// a value, how far it varies, and the field it follows
fn value(ui: &mut Ui, field: &'static Field, v: &mut Value, known: &Known) -> bool {
    let mut changed = number(ui, field, &mut v.value, false);
    if field.kind == FieldKind::Varying {
        ui.horizontal(|ui| {
            ui.label(RichText::new("vary").small().weak());
            changed |= ui
                .add(egui::Slider::new(&mut v.vary, 0.0..=1.0))
                .on_hover_text("Plus or minus, as a share of the value")
                .changed();
        });
    }
    changed | follow(ui, &mut v.by, known)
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

// maps and fields with a range each, or with what is liked and how much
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
    let mut choices = known.patterns.clone();
    choices.extend(known.maps.iter().cloned());
    choices.retain(|x| !list.iter().any(|y| y.0 == *x));
    if let Some(name) = add_menu(ui, "map or field", &choices, "Add a field, or try it on a space that has maps") {
        list.push((name, if field.kind == FieldKind::Needs { [0.5, 1.0] } else { [1.0, 0.5] }));
        changed = true;
    }
    changed
}
