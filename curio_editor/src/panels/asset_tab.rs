//! The Asset tab: the file tree (`asset_tree.rs`/`asset_state.rs`) and a preview of the selected file.
//! `.glb`, `.anim` and `.comp` are drawn by the preview engine (`crate::preview`), PNGs by `png_viewer.rs`.

use crate::fs_ops;
use crate::preview::{PreviewScene, PREVIEW_REPORT};
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, RichText, Ui};

pub fn show_tree(ui: &mut Ui, state: &mut EditorState) {
    ui.vertical(|ui| {
        // Built manually (rather than via `theme::section_title`) because
        // it needs to sense clicks for `context_menu` to work at all —
        // `Response::context_menu` is a no-op on responses that don't
        // sense clicks, which plain labels don't by default.
        let title = ui
            .scope(|ui| {
                ui.visuals_mut().override_text_color = Some(theme::TEXT_PRIMARY);
                ui.add(egui::Label::new(RichText::new("Assets").strong()).sense(egui::Sense::click()))
            })
            .inner;
        let project_path = state.project_path.clone();
        crate::panels::asset_tree::attach_root_context_menu(title, &mut state.asset, &project_path);
        ui.separator();
        crate::panels::asset_tree::show(ui, &mut state.asset, &project_path);
    });
}

pub fn show_viewport(ui: &mut Ui, state: &mut EditorState) {
    let Some(path) = state.asset.selected_path.clone() else {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No selection").color(theme::TEXT_MUTED));
                ui.add_space(6.0);
                ui.label(RichText::new("Select an asset to preview").color(theme::TEXT_MUTED));
            });
        });
        return;
    };

    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let ext = fs_ops::file_ext(&name);

    match ext.as_str() {
        ".png" => png_viewport(ui, state, &path),
        ".glb" => glb_viewport(ui, state, &path),
        ".anim" => anim_viewport(ui, state, &path),
        ".comp" => crate::panels::prefab_tab::show_viewport(ui, state, &path),
        _ => unsupported_placeholder(ui, &name),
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
        crate::panels::prefab_tab::show_inspector(ui, state, &path);
    } else {
        show_inspector(ui, state);
    }
}

// ── PNG ──────────────────────────────────────────────────────────────────────

fn png_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let ctx = ui.ctx().clone();
    state.ensure_png_preview(&ctx, path);

    if let Some(err) = &state.png_preview_error {
        error_box(ui, "PNG", err);
        return;
    }
    let Some(preview) = &state.png_preview else {
        ui.centered_and_justified(|ui| ui.label(RichText::new("Loading...").color(theme::TEXT_MUTED)));
        return;
    };

    ui.vertical(|ui| {
        let avail = ui.available_size();
        let tex_aspect = preview.width as f32 / preview.height.max(1) as f32;
        let avail_aspect = avail.x / avail.y.max(1.0);
        let size = if avail_aspect > tex_aspect { egui::vec2(avail.y * tex_aspect, avail.y) } else { egui::vec2(avail.x, avail.x / tex_aspect) };

        ui.centered_and_justified(|ui| {
            ui.add(egui::Image::new(&preview.texture).fit_to_exact_size(size));
        });
    });
}

// ── GLB and Spine: drawn by the preview engine (`crate::preview`) ────────────

fn glb_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let uri = project_uri(&state.project_path, path);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            preview_buttons(ui, state);
        });
        let project_root = state.project_path.clone();
        let (_, response) = state
            .preview
            .show(ui, &project_root, PreviewScene::Model { uri }, path, false);
        state.preview.orbit(ui, &response);
    });
}

fn anim_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let uri = project_uri(&state.project_path, path);
    if state.spine_animation.0 != path {
        state.spine_animation = (path.to_string(), String::new());
    }
    let report = PREVIEW_REPORT.lock().clone();
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let current = report.animation.clone();
            egui::ComboBox::from_id_salt("anim_selector")
                .selected_text(if current.is_empty() { "(none)".to_string() } else { current.clone() })
                .show_ui(ui, |ui| {
                    for name in &report.animations {
                        if ui.selectable_label(*name == current, name).clicked() {
                            state.spine_animation.1 = name.clone();
                        }
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                preview_buttons(ui, state);
            });
        });
        let project_root = state.project_path.clone();
        let scene = PreviewScene::Spine { uri, animation: state.spine_animation.1.clone() };
        let (_, response) = state.preview.show(ui, &project_root, scene, path, true);
        state.preview.orbit(ui, &response);
    });
}

fn preview_buttons(ui: &mut Ui, state: &mut EditorState) {
    if ui.small_button("Reset camera").clicked() {
        state.preview.reset_camera();
    }
    if ui
        .small_button("Reload")
        .on_hover_text("Read the project's assets from disk again")
        .clicked()
    {
        state.preview.reload_assets();
    }
}

/// The asset's path from the project root, the name `asset.manifest` lists it under.
fn project_uri(project_root: &str, path: &str) -> String {
    let root = format!("{}/", project_root.trim_end_matches('/'));
    path.strip_prefix(&root).unwrap_or(path).to_string()
}

// ── Stubs ────────────────────────────────────────────────────────────────────

fn error_box(ui: &mut Ui, kind: &str, message: &str) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(format!("{kind} preview failed")).color(theme::RED));
            ui.label(RichText::new(message).small().color(theme::TEXT_MUTED));
        });
    });
}

fn unsupported_placeholder(ui: &mut Ui, name: &str) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("No preview available").color(theme::TEXT_SECONDARY));
            ui.label(RichText::new(name).monospace().color(theme::BLUE));
        });
    });
}

/// The `.glb`/`.anim` info comes from the preview engine's report on the scene it is showing.
pub fn show_inspector(ui: &mut Ui, state: &mut EditorState) {
    ui.vertical(|ui| {
        theme::section_title(ui, "Inspector");
        ui.separator();

        let Some(path) = state.asset.selected_path.clone() else {
            ui.weak("No asset selected");
            return;
        };

        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        theme::strong_label(ui, &name, theme::TEXT_PRIMARY);
        ui.label(
            RichText::new(path.as_str())
                .small()
                .color(theme::TEXT_MUTED),
        );
        ui.add_space(6.0);

        // Meta info, if it's been loaded by the tree yet — mirrors what
        // AssetInspectorView.tsx showed above the type-specific fields.
        if let Some(meta) = find_meta(&state.asset.roots, &path) {
            egui::Grid::new("asset_meta_grid")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("ID").color(theme::TEXT_SECONDARY));
                    ui.label(RichText::new(meta.id.to_string()).monospace());
                    ui.end_row();
                    ui.label(RichText::new("Included").color(theme::TEXT_SECONDARY));
                    ui.label(RichText::new(meta.included.to_string()).monospace());
                    ui.end_row();
                });
            ui.add_space(6.0);
        }

        let ext = fs_ops::file_ext(&name);
        match ext.as_str() {
            ".png" => {
                if let Some(preview) = &state.png_preview {
                    if preview.path == path {
                        ui.separator();
                        theme::strong_label(ui, "Image", theme::TEXT_SECONDARY);
                        egui::Grid::new("png_info_grid")
                            .num_columns(2)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Dimensions").color(theme::TEXT_SECONDARY));
                                ui.label(RichText::new(format!("{} x {} px", preview.width, preview.height)).monospace());
                                ui.end_row();
                            });
                    }
                }
            }
            ".glb" | ".anim" => {
                let report = PREVIEW_REPORT.lock().clone();
                let showing = state.preview_is_showing(&path);
                if showing && report.error.is_none() {
                    ui.separator();
                    let rows: Vec<(&str, String)> = if ext == ".glb" {
                        theme::strong_label(ui, "Mesh", theme::TEXT_SECONDARY);
                        vec![("Meshes", report.mesh_count.to_string()), ("Triangles", report.triangle_count.to_string())]
                    } else {
                        theme::strong_label(ui, "Skeleton", theme::TEXT_SECONDARY);
                        vec![("Bones", report.bone_count.to_string()), ("Slots", report.slot_count.to_string()), ("Animations", report.animations.len().to_string())]
                    };
                    egui::Grid::new("preview_info_grid")
                        .num_columns(2)
                        .spacing([12.0, 3.0])
                        .show(ui, |ui| {
                            for (label, value) in rows {
                                ui.label(RichText::new(label).color(theme::TEXT_SECONDARY));
                                ui.label(RichText::new(value).monospace());
                                ui.end_row();
                            }
                        });
                }
            }
            _ => {}
        }
    });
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
