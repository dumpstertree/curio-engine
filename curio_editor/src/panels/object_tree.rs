use crate::panels::widgets;
use crate::state::ObjectPath;
use crate::theme;
use curio_core::ObjectState;
use eframe::egui::{self, Ui};
use std::collections::HashSet;

/// Draws one tab's objects, writing clicks to `selected_path` and `expanded`.
pub fn show(ui: &mut Ui, objects: &[ObjectState], selected_path: &mut Option<ObjectPath>, expanded: &mut HashSet<String>) {
    if objects.is_empty() {
        widgets::note(ui, "No objects", theme::TEXT_MUTED);
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, obj) in objects.iter().enumerate() {
                node_row(ui, obj, &format!("root/{}{}", obj.object_name, i), &[i], selected_path, expanded);
            }
        });
}

fn node_row(ui: &mut Ui, obj: &ObjectState, path: &str, index_path: &[usize], selected_path: &mut Option<ObjectPath>, expanded: &mut HashSet<String>) {
    let has_children = !obj.children.is_empty();
    let is_selected = selected_path.as_deref() == Some(index_path);
    let is_expanded = expanded.contains(path);
    let depth = index_path.len() - 1;

    let (row, toggled) = widgets::tree_row(ui, path, depth, is_selected, has_children.then_some(is_expanded), |ui| {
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
        if !expanded.remove(path) {
            expanded.insert(path.to_string());
        }
    } else if row.clicked() {
        *selected_path = if is_selected { None } else { Some(index_path.to_vec()) };
    }

    if is_expanded {
        for (i, child) in obj.children.iter().enumerate() {
            let mut child_index_path = index_path.to_vec();
            child_index_path.push(i);
            node_row(ui, child, &format!("{path}/{}{i}", child.object_name), &child_index_path, selected_path, expanded);
        }
    }
}
