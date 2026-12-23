use crate::panels::widgets;
use crate::theme;
use curio_core::ObjectState;
use eframe::egui::{self, Ui};
use std::collections::HashSet;

/// Draws one tab's objects, writing clicks to `selected` and `expanded`. Both hold ids, so they stay right as objects come and go.
pub fn show(ui: &mut Ui, objects: &[ObjectState], selected: &mut Option<String>, expanded: &mut HashSet<String>) {
    if objects.is_empty() {
        widgets::note(ui, "No objects", theme::TEXT_MUTED);
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for obj in objects {
                node_row(ui, obj, 0, selected, expanded);
            }
        });
}

fn node_row(ui: &mut Ui, obj: &ObjectState, depth: usize, selected: &mut Option<String>, expanded: &mut HashSet<String>) {
    let has_children = !obj.children.is_empty();
    let is_selected = selected.as_deref() == Some(obj.id.as_str());
    let is_expanded = expanded.contains(&obj.id);

    let (row, toggled) = widgets::tree_row(ui, &obj.id, depth, is_selected, has_children.then_some(is_expanded), |ui| {
        widgets::right(ui, |ui| {
            if !obj.components.is_empty() {
                ui.label(egui::RichText::new(obj.components.len().to_string()).color(theme::TEXT_MUTED));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                widgets::row_label(ui, &obj.object_name, if is_selected { theme::ACCENT } else { theme::TEXT_PRIMARY });
            });
        });
    });
    if toggled {
        if !expanded.remove(&obj.id) {
            expanded.insert(obj.id.clone());
        }
    } else if row.clicked() {
        *selected = if is_selected { None } else { Some(obj.id.clone()) };
    }

    if is_expanded {
        for child in &obj.children {
            node_row(ui, child, depth + 1, selected, expanded);
        }
    }
}
