use crate::field_value::FieldValue;
use crate::icons::Icon;
use crate::pane::Pane;
use crate::panels::{left_panel, widgets};
use crate::state::{EditorMode, EditorState};
use crate::theme;
use curio_core::{ComponentState, EditableField};
use eframe::egui::{self, Color32, RichText, Ui};
use std::time::{Duration, Instant};

/// The fields of the object selected in the ledger or context tree. The ones the game takes edits for can be changed in place.
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    widgets::header(ui, state.focused == Pane::Right, |ui| widgets::title(ui, "Inspector"));
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // a copy, so an edit can be sent while the fields are drawn
        let Some(mut object) = state.selected_object().cloned() else {
            let gone = state.selected_object.is_some() && state.mode != EditorMode::Stopped;
            widgets::note(ui, if gone { "The selected object is gone" } else { "Select an object" }, theme::TEXT_MUTED);
            return;
        };
        // the game lists them in no particular order: where something is comes first, the rest by name
        object
            .components
            .sort_by_key(|c| (!c.component_name.starts_with("transform"), c.component_name.clone()));
        let editable = state.editable_fields().to_vec();
        let mut edits = vec![];
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                widgets::row(ui, |ui| widgets::row_label(ui, &object.object_name, theme::TEXT_PRIMARY));
                if !editable.is_empty() {
                    let paused = state.mode == EditorMode::Paused;
                    let note = if paused { "Changes show in the game once it resumes, and last until it stops." } else { "Changes last until the game stops." };
                    widgets::note(ui, note, theme::TEXT_MUTED);
                }
                if object.components.is_empty() {
                    widgets::note(ui, "No components", theme::TEXT_MUTED);
                }
                for (i, component) in object.components.iter().enumerate() {
                    ui.push_id((&object.id, &component.component_name), |ui| component_block(ui, component, &editable, i == 0, &mut edits));
                }
            });
        for (component, field, value) in edits {
            state.edit_field(&object.id, component, field, value);
        }
    });
}

type Edit = (String, String, String);

fn component_block(ui: &mut Ui, component: &ComponentState, editable: &[EditableField], first: bool, edits: &mut Vec<Edit>) {
    let name = &component.component_name;
    widgets::section(ui, Some(Icon::for_component(name)), name, first, |_| {});
    if component.fields.is_empty() {
        widgets::note(ui, "No fields", theme::TEXT_MUTED);
    }
    for field in &component.fields {
        let value = FieldValue::from_json(&field.data);
        let takes_edits = editable
            .iter()
            .find(|x| x.component == *name && x.field == field.field_name);
        // values with no widget of their own, such as lists, are shown as text like the ones that take no edits
        let edited = takes_edits.filter(|_| value.to_text().is_some());
        let Some(edited) = edited else {
            value_rows(ui, 0, &field.field_name, &value.unpacked());
            continue;
        };
        if let Some(text) = field_editor(ui, &field.field_name, value, &edited.options) {
            edits.push((name.clone(), field.field_name.clone(), text));
        }
    }
}

// ── Editing ─────────────────────────────────────────────────────────────────

/// One field with a widget for its kind. Returns the new value as text when it was changed.
fn field_editor(ui: &mut Ui, name: &str, live: FieldValue, options: &[String]) -> Option<String> {
    // the game answers a frame or two later: until then the value just set is shown, or it would jump back for a moment
    let id = ui.id().with(name);
    let draft = ui.data(|d| d.get_temp::<(FieldValue, Instant)>(id));
    let held = ui.input(|i| i.pointer.any_down());
    let mut value = match draft {
        Some((draft, at)) if held || at.elapsed() < Duration::from_millis(300) => draft,
        Some(_) => {
            ui.data_mut(|d| d.remove::<(FieldValue, Instant)>(id));
            live
        }
        None => live,
    };

    // the game keeps a quaternion, which reads back as other angles for the same turn (0, 100, 0 as 180, 80, 180)
    let typed = id.with("typed");
    if let Some(angles) = ui.data(|d| d.get_temp::<FieldValue>(typed)) {
        if angles.is_same_rotation(&value) {
            value = angles;
        }
    }

    let mut changed = false;
    widgets::field(ui, name, theme::TEXT_SECONDARY, |ui| {
        changed = match &mut value {
            FieldValue::Text(text) if !options.is_empty() => choice(ui, id, text, options),
            FieldValue::Text(text) => match widgets::text_field(ui, id.with("text"), text) {
                Some(new) => {
                    *text = new;
                    true
                }
                None => false,
            },
            FieldValue::Bool(on) => ui.checkbox(on, "").changed(),
            FieldValue::Int(n) => {
                let width = ui.available_width();
                let drag = egui::DragValue::new(n)
                    .speed(0.1)
                    .update_while_editing(false);
                ui.add_sized(egui::vec2(width, widgets::FIELD_HEIGHT), drag)
                    .changed()
            }
            FieldValue::Float(n) => numbers(ui, std::slice::from_mut(n), scaled),
            FieldValue::Vector(parts) => numbers(ui, parts, scaled),
            FieldValue::Rotation(degrees) => numbers(ui, degrees, |_| 0.5),
            FieldValue::Color { rgba, .. } => color(ui, rgba),
            FieldValue::None | FieldValue::List(_) | FieldValue::Map(_) => false,
        };
    });
    if !changed {
        return None;
    }
    let text = value.to_text();
    if matches!(value, FieldValue::Rotation(_)) {
        ui.data_mut(|d| d.insert_temp(typed, value.clone()));
    }
    ui.data_mut(|d| d.insert_temp(id, (value, Instant::now())));
    text
}

/// Drag speed for a plain number: larger ones move faster.
fn scaled(number: f64) -> f64 {
    0.01 * number.abs().max(1.0)
}

/// Numbers to drag or type, sharing the width. `speed` gives the change per pixel for a value.
fn numbers(ui: &mut Ui, numbers: &mut [f64], speed: fn(f64) -> f64) -> bool {
    let gaps = 3.0 * (numbers.len() - 1) as f32;
    let size = egui::vec2((ui.available_width() - gaps) / numbers.len() as f32, widgets::FIELD_HEIGHT);
    ui.spacing_mut().item_spacing.x = 3.0;
    ui.spacing_mut().interact_size.x = 0.0;
    let several = numbers.len() > 1;
    let mut changed = false;
    // laid out from the right
    for (number, axis) in numbers.iter_mut().zip(["x", "y", "z", "w"]).rev() {
        let speed = speed(*number);
        let drag = egui::DragValue::new(number)
            .speed(speed)
            .max_decimals(3)
            .custom_formatter(|n, _| widgets::number(n))
            .update_while_editing(false);
        let response = ui.add_sized(size, drag);
        changed |= response.changed();
        if several {
            response.on_hover_text(axis);
        }
    }
    changed
}

fn color(ui: &mut Ui, rgba: &mut [f32; 4]) -> bool {
    // brighter than white, which the picker cannot show
    if rgba.iter().any(|n| *n > 1.0) {
        let mut parts = rgba.map(f64::from);
        let changed = numbers(ui, &mut parts, scaled);
        *rgba = parts.map(|n| n as f32);
        return changed;
    }
    let bytes = rgba.map(|n| (n.max(0.0) * 255.0).round() as u8);
    let mut picked = bytes;
    ui.spacing_mut().interact_size = egui::vec2(38.0, widgets::FIELD_HEIGHT - 2.0);
    ui.color_edit_button_srgba_unmultiplied(&mut picked);
    let [r, g, b, a] = picked;
    let hex = if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") };
    widgets::row_label(ui, &hex, theme::TEXT_PRIMARY);
    if picked != bytes {
        *rgba = picked.map(|n| n as f32 / 255.0);
    }
    picked != bytes
}

fn choice(ui: &mut Ui, id: egui::Id, text: &mut String, options: &[String]) -> bool {
    let mut changed = false;
    let is_open = egui::ComboBox::is_open(ui.ctx(), ui.make_persistent_id(egui::Id::new(id)));
    let color = if is_open { theme::BG_PRIMARY } else { theme::TEXT_PRIMARY };
    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(text.as_str()).color(color))
        .width(ui.available_width())
        .icon(left_panel::chevron)
        .show_ui(ui, |ui| {
            for option in options {
                let current = option.eq_ignore_ascii_case(text);
                if ui.selectable_label(current, option).clicked() && !current {
                    *text = option.clone();
                    changed = true;
                }
            }
        });
    changed
}

// ── Reading ─────────────────────────────────────────────────────────────────

/// One row for a plain value; a list or struct gets a row for its name and one for each entry below it.
fn value_rows(ui: &mut Ui, depth: usize, name: &str, value: &FieldValue) {
    let one = |ui: &mut Ui, text: String| widgets::values(ui, depth, name, &[text]);
    match value {
        FieldValue::None => one(ui, "none".to_string()),
        FieldValue::Bool(on) => one(ui, on.to_string()),
        FieldValue::Int(n) => one(ui, n.to_string()),
        FieldValue::Float(n) => one(ui, widgets::number(*n)),
        FieldValue::Text(text) if text.contains('\n') || text.chars().count() > 60 => {
            widgets::values(ui, depth, name, &[]);
            widgets::note(ui, text, theme::TEXT_PRIMARY);
        }
        FieldValue::Text(text) => one(ui, text.clone()),
        FieldValue::Vector(numbers) | FieldValue::Rotation(numbers) => {
            let texts: Vec<String> = numbers.iter().map(|n| widgets::number(*n)).collect();
            widgets::values(ui, depth, name, &texts);
        }
        FieldValue::Color { rgba, .. } => {
            let [r, g, b, a] = rgba.map(|n| (n.clamp(0.0, 1.0) * 255.0).round() as u8);
            let top = ui.cursor().min;
            one(ui, format!("#{r:02x}{g:02x}{b:02x}{a:02x}   "));
            let right = ui.max_rect().right() - 9.0;
            let swatch = egui::Rect::from_min_size(egui::pos2(right - 12.0, top.y + 5.0), egui::vec2(12.0, 10.0));
            ui.painter()
                .rect_filled(swatch, 1.0, Color32::from_rgb(r, g, b));
        }
        FieldValue::List(items) => {
            widgets::values(ui, depth, name, &[items.len().to_string()]);
            for (i, item) in items.iter().enumerate() {
                value_rows(ui, depth + 1, &i.to_string(), item);
            }
        }
        FieldValue::Map(fields) => {
            widgets::values(ui, depth, name, &[]);
            for (key, value) in fields {
                value_rows(ui, depth + 1, key, value);
            }
        }
    }
}
