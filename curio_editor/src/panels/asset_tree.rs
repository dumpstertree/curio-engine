use crate::asset_state::{AssetState, TreeAction, TreeNode};
use crate::fs_ops;
use crate::panels::tree_row_state::TreeRowState;
use crate::panels::widgets;
use crate::theme;
use eframe::egui::{self, Ui};

/// Renders the tree, or the files matching the filter. Selecting a supported file updates
/// `asset.selected_path`, which `asset_tab.rs` reads each frame to decide
/// what to preview — same single source of truth the original React version
/// used (`selectedEntry` drove both the tree highlight and the viewport).
///
/// Drag-and-drop uses egui's built-in `DragAndDrop` plugin/`dnd_*` `Response`
/// methods rather than hand-rolled `Sense::drag()` + `.hovered()` tracking.
/// That first attempt looked reasonable but was fundamentally broken:
/// `Response::hovered()` is *always false* for a widget other than the one
/// currently owning an active drag (see egui's own doc comment on
/// `hovered()`), so a target row's hover check could never actually fire
/// while genuinely dragging from a different row — the only thing that
/// "worked" was dragging an item onto itself, because that's the one case
/// where the widget being checked *is* the one owning the drag. The `dnd_*`
/// methods use `Response::contains_pointer()` instead, which — per its own
/// doc comment — stays accurate for other widgets specifically so it can be
/// used for drag-and-drop targets.
/// Files in `unsaved` are marked with a dot; those with an extension in `more` can be opened besides the editor's own.
pub fn show(ui: &mut Ui, asset: &mut AssetState, project_root: &str, unsaved: &[String], more: &[String]) {
    asset.ensure_roots(project_root);
    asset.poll_import(project_root);

    let mut actions = Vec::new();
    // The dragged item's path, if any — this is now owned entirely by
    // egui's `DragAndDrop` plugin (set via `dnd_set_drag_payload` below)
    // rather than tracked by hand; reading it here is always this frame's
    // live value, no staleness to worry about.
    let dragging: Option<String> = egui::DragAndDrop::payload::<String>(ui.ctx()).map(|s| (*s).clone());

    let root_path = fs_ops::assets_root(project_root);
    let is_dragging = dragging.is_some();

    // Top root drop bar — always on screen (not dependent on leftover blank
    // space below the tree, which a tall list — the common case — doesn't
    // have) so root is reachable without having to scroll.
    if is_dragging {
        root_drop_bar(ui, &root_path, &mut actions);
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(err) = &asset.load_error {
                widgets::note(ui, err, theme::RED);
                return;
            }
            if asset.roots.is_empty() {
                widgets::note(ui, "Empty folder", theme::TEXT_MUTED);
                return;
            }

            // Two-pass: collect a read-only snapshot of what's rendered, since
            // we need `asset` immutably (selected_path, drop state, etc.) while
            // also building the list of nodes to walk. `AssetState`'s fields
            // besides `roots` are cheap Options/Strings — clone the bits the row
            // renderer needs to compare against, rather than juggling split
            // borrows through the recursion.
            let selected_path = asset.selected_path.clone();
            let drop_target = asset.drop_target.clone();
            let renaming_path = asset.renaming_path.clone();
            let confirming_delete_path = asset.confirming_delete_path.clone();

            let filter = asset.filter.trim().to_lowercase();
            if !filter.is_empty() {
                asset.roots.iter_mut().for_each(TreeNode::load_all);
            }
            let row = TreeRowState {
                selected_path: &selected_path,
                dragging: &dragging,
                drop_target: &drop_target,
                renaming_path: &renaming_path,
                rename_draft: &asset.rename_draft,
                confirming_delete_path: &confirming_delete_path,
                unsaved,
                more,
            };
            for node in &asset.roots {
                if filter.is_empty() {
                    row.show(ui, node, 0, &mut actions);
                } else {
                    row.show_matches(ui, node, &filter, &mut actions);
                }
            }

            // Bottom root drop bar — same target as the top one, but reachable
            // by dragging *past* the last item instead of back up to the top.
            // It's part of the scrollable content (not pinned below it), so
            // it's still reachable by scrolling down through a long list.
            if is_dragging {
                root_drop_bar(ui, &root_path, &mut actions);
            }
        });

    // If the pointer is over neither a drop bar nor any row this frame
    // (e.g. it's over the toolbar), clear the target rather than leaving
    // it stuck on whatever was last hovered — it only drives the row
    // highlight now, but a stale value there would still look wrong.
    if dragging.is_some() && !actions.iter().any(|a| matches!(a, TreeAction::DragOver(_))) {
        actions.push(TreeAction::DragOver(None));
    }

    for action in actions {
        asset.apply(action, project_root);
    }
}

/// The menu behind the add button in the pane's header, creating in the `assets/` folder itself.
pub fn root_creation_menu(ui: &mut Ui, asset: &mut AssetState, project_root: &str) {
    let mut actions = Vec::new();
    creation_menu(ui, &fs_ops::assets_root(project_root), &mut actions);
    for action in actions {
        asset.apply(action, project_root);
    }
}

/// Shared by the header's add button and each row's right-click menu, which creates in the row's folder
/// (or beside it, for a file).
pub(crate) fn creation_menu(ui: &mut Ui, target_dir: &str, actions: &mut Vec<TreeAction>) {
    if ui.button("Import...").clicked() {
        actions.push(TreeAction::Import(target_dir.to_string()));
        ui.close_menu();
    }
    if ui.button("New Folder").clicked() {
        actions.push(TreeAction::NewFolder(target_dir.to_string()));
        ui.close_menu();
    }
    if ui.button("New Comp").clicked() {
        actions.push(TreeAction::NewComp(target_dir.to_string()));
        ui.close_menu();
    }
    let starters: Vec<(String, Vec<(String, String)>)> = ui.data(|d| d.get_temp(starters_id())).unwrap_or_default();
    for (extension, files) in starters {
        let mut kind = extension.clone();
        if let Some(first) = kind.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        ui.menu_button(format!("New {kind}"), |ui| {
            for (name, text) in files {
                if ui.button(&name).clicked() {
                    let file = format!("{}.{extension}", name.to_lowercase().replace(' ', "_"));
                    actions.push(TreeAction::NewFile(target_dir.to_string(), file, text));
                    ui.close_menu();
                }
            }
        });
    }
}

/// Where the Asset tab leaves the starting points plugins offer, for the New menus this frame.
pub(crate) fn starters_id() -> egui::Id {
    egui::Id::new("asset_tree_starters")
}

/// A row's right-click menu: `creation_menu` plus rename and delete.
pub(crate) fn row_context_menu(ui: &mut Ui, entry: &fs_ops::DirEntry, target_dir: &str, actions: &mut Vec<TreeAction>) {
    creation_menu(ui, target_dir, actions);
    ui.separator();
    if ui.button("Rename").clicked() {
        actions.push(TreeAction::StartRename(entry.path.clone(), entry.name.clone()));
        ui.close_menu();
    }
    if ui.button("Delete").clicked() {
        actions.push(TreeAction::RequestDelete(entry.path.clone()));
        ui.close_menu();
    }
}

/// A thin horizontal line, live-highlighted while a drag is hovering it,
/// that drops the dragged item at `root_path`. Used both above and below
/// the tree so root is reachable by dragging to either end of the list,
/// not just the top.
fn root_drop_bar(ui: &mut Ui, root_path: &str, actions: &mut Vec<TreeAction>) {
    let size = egui::vec2(ui.available_width(), 8.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let hovered = resp.dnd_hover_payload::<String>().is_some();

    let line_height = if hovered { 3.0 } else { 2.0 };
    let color = if hovered { theme::ACCENT } else { theme::TEXT_MUTED.gamma_multiply(0.5) };
    let line_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), line_height));
    ui.painter().rect_filled(line_rect, 1.0, color);

    if hovered {
        actions.push(TreeAction::DragOver(Some(root_path.to_string())));
    }
    if let Some(source) = resp.dnd_release_payload::<String>() {
        actions.push(TreeAction::Drop {
            source: (*source).clone(),
            target: root_path.to_string(),
        });
    }
}
