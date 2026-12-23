use crate::asset_state::{TreeAction, TreeNode};
use crate::fs_ops::{self, SUPPORTED_EXTS};
use crate::icons::Icon;
use crate::panels::{asset_tree, widgets};
use crate::theme;
use eframe::egui::{self, Rect, Response, Ui};

/// What every row of the asset tree is drawn against: the selection, and the drag, rename or delete in progress.
pub struct TreeRowState<'a> {
    pub selected_path: &'a Option<String>,
    pub dragging: &'a Option<String>,
    pub drop_target: &'a Option<String>,
    pub renaming_path: &'a Option<String>,
    pub rename_draft: &'a str,
    pub confirming_delete_path: &'a Option<String>,
    pub unsaved: &'a [String],
    /// Extensions a plugin opens.
    pub more: &'a [String],
}

impl TreeRowState<'_> {
    pub fn show(&self, ui: &mut Ui, node: &TreeNode, depth: usize, actions: &mut Vec<TreeAction>) {
        self.row(ui, node, depth, actions);
        if node.entry.is_dir && node.expanded {
            for child in &node.children {
                self.show(ui, child, depth + 1, actions);
            }
        }
    }

    /// The files under `node` whose name contains `filter`, as a flat list.
    pub fn show_matches(&self, ui: &mut Ui, node: &TreeNode, filter: &str, actions: &mut Vec<TreeAction>) {
        if !node.entry.is_dir && node.entry.name.to_lowercase().contains(filter) {
            self.row(ui, node, 0, actions);
        }
        for child in &node.children {
            self.show_matches(ui, child, filter, actions);
        }
    }

    fn row(&self, ui: &mut Ui, node: &TreeNode, depth: usize, actions: &mut Vec<TreeAction>) {
        let entry = &node.entry;
        let is_row = |path: &Option<String>| path.as_deref() == Some(entry.path.as_str());
        let ext = fs_ops::file_ext(&entry.name);
        let is_supported = entry.is_dir || SUPPORTED_EXTS.contains(&ext.as_str()) || self.more.contains(&ext);
        let is_selected = is_row(self.selected_path);
        let is_renaming = is_row(self.renaming_path);

        if !entry.is_dir && node.meta.is_none() {
            actions.push(TreeAction::EnsureMeta(entry.path.clone()));
        }

        // what is created or dropped on this row lands inside a folder, or beside a file
        let target_dir = if entry.is_dir { entry.path.clone() } else { entry.path[..entry.path.rfind('/').unwrap_or(0)].to_string() };

        let color = if is_selected {
            theme::ACCENT
        } else if is_supported {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_MUTED
        };
        let (row, toggled) = widgets::tree_row(ui, &entry.path, depth, is_selected, entry.is_dir.then_some(node.expanded), |ui| {
            widgets::icon(ui, Icon::for_file(&entry.name, entry.is_dir), color);
            if is_renaming {
                self.rename_field(ui, &entry.path, actions);
            } else {
                widgets::row_label(ui, &entry.name, color);
                if let Some(link) = node.meta.as_ref().and_then(|meta| meta.link.as_ref()) {
                    widgets::link_mark(ui, link.gone);
                }
                if self.unsaved.contains(&entry.path) {
                    widgets::unsaved_dot(ui);
                }
            }
        });
        if (entry.is_dir && is_row(self.drop_target)) || is_row(self.dragging) {
            ui.painter()
                .rect_stroke(row.rect, 0.0, egui::Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
        }

        if toggled || (row.clicked() && entry.is_dir) {
            actions.push(TreeAction::ToggleExpand(entry.path.clone()));
        } else if row.clicked() && is_supported {
            actions.push(TreeAction::Select(entry.path.clone()));
        }
        if !is_renaming {
            row.dnd_set_drag_payload(entry.path.clone());
            if row.contains_pointer() && self.dragging.is_none() {
                row_buttons(ui, row.rect, is_selected, &entry.path, &entry.name, actions);
            }
        }
        row.context_menu(|ui| asset_tree::row_context_menu(ui, entry, &target_dir, actions));
        self.drop_target(&row, &entry.path, target_dir, actions);

        if is_row(self.confirming_delete_path) {
            confirm_delete(ui, &entry.path, &entry.name, entry.is_dir, actions);
        }
    }

    fn rename_field(&self, ui: &mut Ui, path: &str, actions: &mut Vec<TreeAction>) {
        let mut draft = self.rename_draft.to_string();
        let response = ui.add(egui::TextEdit::singleline(&mut draft).desired_width(ui.available_width()));
        if draft != self.rename_draft {
            actions.push(TreeAction::StartRename(path.to_string(), draft));
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            actions.push(TreeAction::CommitRename(path.to_string()));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(TreeAction::CancelRename);
        }
        response.request_focus();
    }

    fn drop_target(&self, row: &Response, path: &str, target_dir: String, actions: &mut Vec<TreeAction>) {
        // a folder cannot go into itself or anything below it
        let is_own_parent = self
            .dragging
            .as_deref()
            .is_some_and(|dragged| path == dragged || path.starts_with(&format!("{dragged}/")));
        if is_own_parent {
            return;
        }
        if row.dnd_hover_payload::<String>().is_some() {
            actions.push(TreeAction::DragOver(Some(target_dir.clone())));
        }
        if let Some(source) = row.dnd_release_payload::<String>() {
            actions.push(TreeAction::Drop { source: (*source).clone(), target: target_dir });
        }
    }
}

fn row_buttons(ui: &mut Ui, row: Rect, selected: bool, path: &str, name: &str, actions: &mut Vec<TreeAction>) {
    widgets::row_actions(ui, row, selected, 2, |ui| {
        if widgets::small_icon_button(ui, Icon::Bin, "Delete").clicked() {
            actions.push(TreeAction::RequestDelete(path.to_string()));
        }
        if widgets::small_icon_button(ui, Icon::Pencil, "Rename").clicked() {
            actions.push(TreeAction::StartRename(path.to_string(), name.to_string()));
        }
    });
}

fn confirm_delete(ui: &mut Ui, path: &str, name: &str, is_dir: bool, actions: &mut Vec<TreeAction>) {
    let question = if is_dir { format!("Delete {name} and everything in it?") } else { format!("Delete {name}?") };
    widgets::note(ui, &question, theme::RED);
    widgets::row(ui, |ui| {
        if ui.button("Delete").clicked() {
            actions.push(TreeAction::ConfirmDelete(path.to_string()));
        }
        if ui.button("Keep").clicked() {
            actions.push(TreeAction::CancelDelete);
        }
    });
}
