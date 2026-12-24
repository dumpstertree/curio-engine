//! The Asset tab: the file tree (`asset_tree.rs`/`asset_state.rs`) and a preview of the selected file.
//! Plugins show most types; `.anim` is drawn by the preview engine (`crate::preview`), PNGs by `png_viewer.rs`.

use crate::fs_ops;
use crate::icons::Icon;
use crate::pane::Pane;
use crate::panels::{asset_tree, left_panel, placeholder, plugin_tab, prefab_tab, text_tab, widgets};
use crate::preview::{PreviewScene, PREVIEW_REPORT};
use crate::scene::asset_object;
use crate::state::EditorState;
use crate::theme;
use curio_editor_api::AssetPreview;
use eframe::egui::{self, Ui};

pub fn show_tree(ui: &mut Ui, state: &mut EditorState) {
    let project_path = state.project_path.clone();
    widgets::header(ui, state.focused == Pane::Left, |ui| {
        widgets::title(ui, "Assets");
        widgets::right(ui, |ui| {
            widgets::icon_menu(ui, Icon::Plus, "Import or create", |ui| {
                asset_tree::root_creation_menu(ui, &mut state.asset, &project_path);
            });
            if widgets::icon_button(ui, Icon::Link, "Linked Figma and Penpot designs").clicked() {
                state.design.window_open = !state.design.window_open;
            }
            fetch_button(ui, state);
        });
    });
    widgets::header(ui, false, |ui| {
        widgets::icon(ui, Icon::Search, theme::TEXT_MUTED);
        if !state.asset.filter.is_empty() {
            widgets::right(ui, |ui| {
                if widgets::small_icon_button(ui, Icon::Cross, "Clear the filter").clicked() {
                    state.asset.filter.clear();
                }
                filter_field(ui, &mut state.asset.filter);
            });
        } else {
            filter_field(ui, &mut state.asset.filter);
        }
    });
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let unsaved = state.files.unsaved();
        let more = state.plugins.extensions();
        asset_tree::show(ui, &mut state.asset, &project_path, &unsaved, &more);
        for (from, to) in state.asset.moved.drain(..) {
            state.files.moved(&from, to.as_deref());
        }
    });
}

/// Brings every linked design up to date. Only there once something is linked.
fn fetch_button(ui: &mut Ui, state: &mut EditorState) {
    if state.design.sources.designs.is_empty() {
        return;
    }
    if state.design.is_fetching() {
        ui.add(egui::Spinner::new().size(14.0))
            .on_hover_text(&state.design.progress);
        return;
    }
    if widgets::icon_button(ui, Icon::Pull, "Fetch the linked designs").clicked() {
        state.fetch_designs(None);
    }
}

fn filter_field(ui: &mut Ui, filter: &mut String) {
    // a fixed id: the field moves when the clear button appears, and would lose focus mid-word
    ui.add(
        egui::TextEdit::singleline(filter)
            .id(egui::Id::new("asset_filter"))
            .hint_text(egui::RichText::new("Filter").color(theme::TEXT_MUTED))
            .frame(false)
            .desired_width(ui.available_width()),
    );
}

pub fn show_viewport(ui: &mut Ui, state: &mut EditorState) {
    let Some(path) = state.asset.selected_path.clone() else {
        widgets::header(ui, state.focused == Pane::Center, |ui| widgets::title(ui, "Preview"));
        placeholder::message(ui, "Select an asset to preview", theme::TEXT_MUTED);
        return;
    };

    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let ext = fs_ops::file_ext(&name);

    match ext.as_str() {
        ".png" => png_viewport(ui, state, &path),
        ".anim" => anim_viewport(ui, state, &path),
        ".comp" => prefab_tab::show_viewport(ui, state, &path),
        _ if fs_ops::is_yaml(&name) => text_tab::show(ui, state, &path),
        _ if state.plugins.asset_editor(&ext).is_some() => plugin_tab::show(ui, state, &path, &ext),
        _ => {
            if let Some(preview) = state.plugins.preview(&ext) {
                drawn_viewport(ui, state, &path, &preview);
                return;
            }
            file_header(ui, state, &name, false);
            let message = if state.plugins.is_building() {
                "Loading the editor's plugins".to_string()
            } else {
                format!("No plugin that is switched on can show {name}. The menu lists them under Plugins")
            };
            placeholder::message(ui, &message, theme::TEXT_MUTED);
        }
    }
}

/// Called from `app.rs`'s right-side panel routing — `.comp` gets the
/// prefab tree/component inspector instead of the generic meta-info panel
/// every other asset type uses.
pub fn show_inspector_for_selected(ui: &mut Ui, state: &mut EditorState) {
    let Some(path) = state.asset.selected_path.clone() else {
        show_inspector(ui, state);
        return;
    };
    let name = path.rsplit('/').next().unwrap_or(&path);
    if fs_ops::file_ext(name) == ".comp" {
        prefab_tab::show_inspector(ui, state, &path);
    } else {
        show_inspector(ui, state);
    }
}

/// The header over a preview: the file's name, and the camera buttons when the preview engine draws it.
fn file_header(ui: &mut Ui, state: &mut EditorState, name: &str, has_camera: bool) {
    widgets::header(ui, state.focused == Pane::Center, |ui| {
        widgets::right(ui, |ui| {
            if has_camera {
                preview_buttons(ui, state);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::title(ui, name));
        });
    });
}

pub fn preview_buttons(ui: &mut Ui, state: &mut EditorState) {
    if widgets::icon_button(ui, Icon::Reload, "Read the project's assets from disk again").clicked() {
        state.preview.reload_assets();
        state.plugins.forget_assets();
    }
    if widgets::icon_button(ui, Icon::Camera, "Reset the camera").clicked() {
        state.preview.reset_camera();
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

// ── PNG ──────────────────────────────────────────────────────────────────────

fn png_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    file_header(ui, state, file_name(path), false);
    let ctx = ui.ctx().clone();
    state.ensure_png_preview(&ctx, path);

    if let Some(err) = &state.png_preview_error {
        placeholder::message(ui, &format!("PNG preview failed: {err}"), theme::RED);
        return;
    }
    let Some(preview) = &state.png_preview else {
        placeholder::message(ui, "Loading", theme::TEXT_MUTED);
        return;
    };

    let area = ui.available_rect_before_wrap();
    let size = egui::vec2(preview.width as f32, preview.height.max(1) as f32);
    let scale = (area.width() / size.x).min(area.height() / size.y);
    egui::Image::new(&preview.texture).paint_at(ui, egui::Rect::from_center_size(area.center(), size * scale));
}

// ── 3D: drawn by plugins, and Spine by the preview engine (`crate::preview`) ──

/// A file some plugin shows as an object in 3D.
fn drawn_viewport(ui: &mut Ui, state: &mut EditorState, path: &str, preview: &AssetPreview) {
    file_header(ui, state, file_name(path), true);
    let uri = project_uri(&state.project_path, path);
    let scene = state
        .plugins
        .draw(vec![asset_object(preview, &uri)], Some(&uri));
    let (_, response) = state.preview.show_drawn(ui, &scene, path, true);
    state.preview.orbit(ui, &response);
    state.drawn_asset = Some((path.to_string(), scene.meshes.len(), scene.triangles()));
}

fn anim_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let uri = project_uri(&state.project_path, path);
    if state.spine_animation.0 != path {
        state.spine_animation = (path.to_string(), String::new());
    }
    let report = PREVIEW_REPORT.lock().clone();
    widgets::header(ui, state.focused == Pane::Center, |ui| {
        widgets::right(ui, |ui| {
            preview_buttons(ui, state);
            egui::ComboBox::from_id_salt("anim_selector")
                .selected_text(if report.animation.is_empty() { "(none)" } else { &report.animation })
                .icon(left_panel::chevron)
                .show_ui(ui, |ui| {
                    for name in &report.animations {
                        if ui
                            .selectable_label(*name == report.animation, name)
                            .clicked()
                        {
                            state.spine_animation.1 = name.clone();
                        }
                    }
                });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::title(ui, file_name(path)));
        });
    });
    let project_root = state.project_path.clone();
    let scene = PreviewScene::Spine { uri, animation: state.spine_animation.1.clone() };
    let (_, response) = state.preview.show(ui, &project_root, scene, path, true);
    state.preview.orbit(ui, &response);
}

/// The asset's path from the project root, the name `asset.manifest` lists it under.
fn project_uri(project_root: &str, path: &str) -> String {
    let root = format!("{}/", project_root.trim_end_matches('/'));
    path.strip_prefix(&root).unwrap_or(path).to_string()
}

/// The `.anim` info comes from the preview engine's report on the scene it is showing.
pub fn show_inspector(ui: &mut Ui, state: &mut EditorState) {
    widgets::header(ui, state.focused == Pane::Right, |ui| widgets::title(ui, "Inspector"));
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let Some(path) = state.asset.selected_path.clone() else {
            widgets::note(ui, "No asset selected", theme::TEXT_MUTED);
            return;
        };
        asset_facts(ui, state, &path);

        if fs_ops::is_yaml(file_name(&path)) {
            widgets::note(ui, "Saved changes reach the game the next time it is built.", theme::TEXT_MUTED);
        }
        let ext = fs_ops::file_ext(file_name(&path));
        if !fs_ops::SUPPORTED_EXTS.contains(&ext.as_str()) {
            plugin_tab::show_inspector(ui, state, &path, &ext);
            return;
        }
        let (title, rows) = match fs_ops::file_ext(file_name(&path)).as_str() {
            ".png" => {
                let Some(preview) = state.png_preview.as_ref().filter(|p| p.path == path) else { return };
                ("Image", vec![("width", format!("{} px", preview.width)), ("height", format!("{} px", preview.height))])
            }
            ".anim" => {
                let report = PREVIEW_REPORT.lock().clone();
                if !state.preview_is_showing(&path) || report.error.is_some() {
                    return;
                }
                ("Skeleton", vec![("bones", report.bone_count.to_string()), ("slots", report.slot_count.to_string()), ("animations", report.animations.len().to_string())])
            }
            _ => match &state.drawn_asset {
                Some((drawn, meshes, triangles)) if *drawn == path => ("Mesh", vec![("meshes", meshes.to_string()), ("triangles", triangles.to_string())]),
                _ => return,
            },
        };
        widgets::section(ui, None, title, false, |_| {});
        for (name, value) in rows {
            widgets::values(ui, 0, name, &[value]);
        }
    });
}

/// The rows every asset's inspector starts with: its name and id.
pub fn asset_facts(ui: &mut Ui, state: &EditorState, path: &str) {
    widgets::row(ui, |ui| widgets::row_label(ui, file_name(path), theme::TEXT_PRIMARY));
    if let Some(meta) = find_meta(&state.asset.roots, path) {
        widgets::values(ui, 0, "id", &[meta.id.to_string()]);
    }
}

fn find_meta<'a>(nodes: &'a [crate::asset_state::TreeNode], path: &str) -> Option<&'a fs_ops::MetaFile> {
    for node in nodes {
        if node.entry.path == path {
            return node.meta.as_ref();
        }
        if let Some(found) = find_meta(&node.children, path) {
            return Some(found);
        }
    }
    None
}
