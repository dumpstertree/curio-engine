//! The inspector's widget for each kind of field: every number has a slider and a box, hovering says what it does and
//! its units, and a field changed from its default is marked and can be put back.
use crate::colours::MARKED;
use crate::curve_widget::curve;
use curio_editor_api::egui::{self, RichText, Ui};
use piles_core::{Colour, Curve, Field, FieldKind, Setting, Value};
use std::collections::BTreeMap;

fn hover(field: &Field) -> String {
    let unit = if field.unit.is_empty() { String::new() } else { format!(" ({})", field.unit) };
    format!("{}{unit}", field.help)
}

fn rgb(c: Colour) -> [f32; 3] {
    c.rgb
}

fn colour_button(ui: &mut Ui, c: &mut Colour) -> bool {
    let mut value = rgb(*c);
    let changed = ui.color_edit_button_rgb(&mut value).changed();
    if changed {
        *c = Colour { rgb: value };
    }
    changed
}

// the top of a slider: the field's own range, cut down where it is far wider than anyone needs
fn slider_range(field: &Field, value: f32) -> (f32, f32) {
    let hi = match field.unit {
        "m" if field.max > 20.0 => 20.0f32.max(value),
        "×" if field.max > 10.0 => 4.0f32.max(value),
        // a count or a budget: a slider over all of it could not pick a small number
        "" if field.max == 500.0 => 40.0f32.max(value),
        "triangles" => 20_000.0f32.max(value),
        _ if field.max > 1000.0 => 1000.0f32.max(value),
        _ => field.max,
    };
    (field.min, hi.min(field.max))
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

/// One field's row: its name (marked when changed), a button that puts it back, and its widget. `settings` are the
/// piece's or pile's own, `unset` what the field is without one of them, and `models` the project's `.glb` files. True
/// when it changed.
pub fn field_row(ui: &mut Ui, id: &str, field: &'static Field, settings: &mut BTreeMap<String, Setting>, unset: Setting, models: &[String]) -> bool {
    let mut setting = settings.get(field.name).cloned().unwrap_or(unset);
    let set = settings.contains_key(field.name);
    let mut changed = false;
    let mut reset = false;
    ui.horizontal(|ui| {
        let name = RichText::new(field.short_name());
        let name = if set { name.color(MARKED) } else { name };
        ui.label(name).on_hover_text(hover(field));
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
        ui.indent(field.name, |ui| changed = widget(ui, field, &mut setting, models));
    });
    if reset {
        settings.remove(field.name);
        return true;
    }
    if changed {
        let mut fixes = vec![];
        settings.insert(field.name.to_string(), piles_core::clamped(field, setting, field.name, &mut fixes));
    }
    changed
}

fn widget(ui: &mut Ui, field: &'static Field, setting: &mut Setting, models: &[String]) -> bool {
    let mut changed = false;
    match (field.kind, setting) {
        (FieldKind::Number, Setting::Number(x)) => changed = number(ui, field, x, false),
        (FieldKind::Whole, Setting::Number(x)) => changed = number(ui, field, x, true),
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
        (FieldKind::ChoiceOrCurve(names), setting) => {
            let shown = match &*setting {
                Setting::Text(x) => x.clone(),
                _ => "drawn".to_string(),
            };
            egui::ComboBox::from_id_salt("choice")
                .selected_text(&shown)
                .show_ui(ui, |ui| {
                    for name in names {
                        if ui.selectable_label(shown == *name, *name).clicked() {
                            *setting = Setting::Text(name.to_string());
                            changed = true;
                        }
                    }
                    if ui.selectable_label(shown == "drawn", "drawn").clicked() && shown != "drawn" {
                        *setting = Setting::Curve(Curve::new(&[[0.0, 1.0], [0.25, 0.7], [0.5, 1.0], [0.75, 0.7]]));
                        changed = true;
                    }
                });
            if let Setting::Curve(c) = setting {
                changed |= curve(ui, "curve", c, field.max, "once round, from +x");
            }
        }
        (FieldKind::Models, Setting::Weights(list)) => {
            let mut remove = None;
            for (i, (name, weight)) in list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::TextEdit::singleline(name).desired_width(130.0))
                        .on_hover_text(hover(field))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(weight).speed(0.05).range(0.0..=100.0))
                        .on_hover_text("How often it is picked, against the others")
                        .changed();
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                list.remove(i);
                changed = true;
            }
            ui.menu_button("+ model", |ui| {
                if models.is_empty() {
                    ui.label(RichText::new("There is no .glb in this project's assets").weak());
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for name in models {
                            if ui.button(name).clicked() {
                                list.push((name.clone(), 1.0));
                                changed = true;
                                ui.close_menu();
                            }
                        }
                    });
            });
        }
        (FieldKind::Text, Setting::Text(x)) => {
            changed = ui
                .text_edit_singleline(x)
                .on_hover_text(hover(field))
                .changed()
        }
        (FieldKind::Ranged | FieldKind::Out, Setting::Value(v)) => changed = value(ui, field, v),
        (FieldKind::OptionalColour, Setting::Colour(c)) => {
            ui.horizontal(|ui| {
                let mut on = c.is_some();
                if ui.checkbox(&mut on, "").changed() {
                    *c = on.then_some(Colour::new(0.5, 0.5, 0.5));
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
        (FieldKind::Vector(_), Setting::Numbers(list)) => {
            ui.horizontal(|ui| {
                for x in list.iter_mut() {
                    changed |= ui
                        .add(
                            egui::DragValue::new(x)
                                .speed(0.02)
                                .range(field.min..=field.max),
                        )
                        .on_hover_text(hover(field))
                        .changed();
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
        (FieldKind::Curve, Setting::Curve(c)) => changed = curve(ui, "curve", c, field.max.max(1.0), curve_label(field)),
        (_, other) => {
            ui.label(RichText::new(format!("{other:?}")).weak());
        }
    }
    changed
}

fn curve_label(field: &Field) -> &'static str {
    if field.name.starts_with("repeat") { "first to last" } else { "middle to edge" }
}

// a value, how far it varies, and its curve from the pile's middle to its edge
fn value(ui: &mut Ui, field: &'static Field, v: &mut Value) -> bool {
    let mut changed = number(ui, field, &mut v.value, field.name == "count");
    ui.horizontal(|ui| {
        ui.label(RichText::new("vary").small().weak());
        changed |= ui
            .add(egui::Slider::new(&mut v.vary, 0.0..=1.0))
            .on_hover_text("Plus or minus, as a share of the value")
            .changed();
    });
    if field.kind == FieldKind::Out {
        let open = !v.along.points.is_empty();
        egui::CollapsingHeader::new(RichText::new("middle to edge").small())
            .id_salt("curve")
            .default_open(open)
            .show(ui, |ui| {
                let mut c: Curve = v.along.clone();
                if curve(ui, "curve", &mut c, 2.0, "") {
                    v.along = c;
                    changed = true;
                }
            });
    }
    changed
}
