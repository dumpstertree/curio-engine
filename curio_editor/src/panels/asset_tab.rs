//! The Asset tab: the file tree (`asset_tree.rs`/`asset_state.rs`) and a preview of the selected file.
//! Plugins show most types; PNGs are shown by `png_viewer.rs`.

use crate::fs_ops;
use crate::icons::Icon;
use crate::pane::Pane;
use crate::panels::{asset_tree, left_panel, placeholder, plugin_tab, prefab_tab, text_tab, widgets};
use crate::scene::asset_object;
use crate::state::EditorState;
use crate::theme;
use curio_editor_api::AssetPreview;
use eframe::egui::{self, Ui};

pub fn show_tree(ui: &mut Ui, state: &mut EditorState) {
    let project_path = state.project_path.clone();
    let starters = state.plugins.starting_points();
    ui.data_mut(|d| d.insert_temp(asset_tree::starters_id(), starters));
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
        ".comp" => prefab_tab::show_viewport(ui, state, &path),
        _ if fs_ops::is_yaml(&name) => text_tab::show(ui, state, &path),
        _ if state.plugins.asset_editor(&ext).is_some() => plugin_tab::show(ui, state, &path, &ext),
        _ => {
            if let Some(preview) = state.plugins.preview(&ext) {
                drawn_viewport(ui, state, &path, &preview);
                return;
            }
            file_header(ui, state, &name);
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

/// The header over a file: its name.
fn file_header(ui: &mut Ui, state: &EditorState, name: &str) {
    widgets::header(ui, state.focused == Pane::Center, |ui| {
        widgets::title(ui, name);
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
    file_header(ui, state, file_name(path));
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

// ── 3D ───────────────────────────────────────────────────────────────────────

/// A file some plugin shows as an object in 3D, with what can be picked for it in the header.
fn drawn_viewport(ui: &mut Ui, state: &mut EditorState, path: &str, preview: &AssetPreview) {
    let uri = project_uri(&state.project_path, path);
    let mut object = asset_object(preview, &uri);
    let description = state.plugins.describe(&object, Some(&uri));
    if state.picked.0 != path {
        state.picked = (path.to_string(), vec![]);
    }
    let mut chosen = vec![];
    for (field, values) in &description.choices {
        let picked = state
            .picked
            .1
            .iter()
            .find(|(x, value)| x == field && values.contains(value));
        if let Some(value) = picked.map(|(_, value)| value).or(values.first()) {
            chosen.push((field.clone(), value.clone()));
        }
    }
    widgets::header(ui, state.focused == Pane::Center, |ui| {
        widgets::right(ui, |ui| {
            preview_buttons(ui, state);
            for (field, value) in &mut chosen {
                let values = description.choices.iter().find(|(x, _)| x == field);
                egui::ComboBox::from_id_salt(("preview_choice", &*field))
                    .selected_text(value.as_str())
                    .icon(left_panel::chevron)
                    .show_ui(ui, |ui| {
                        for name in values.iter().flat_map(|(_, x)| x) {
                            ui.selectable_value(value, name.clone(), name);
                        }
                    })
                    .response
                    .on_hover_text(field.as_str());
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::title(ui, file_name(path)));
        });
    });
    state.picked.1 = chosen.clone();
    object.fields.extend(chosen);
    let time = ui.input(|i| i.time);
    let scene = state.plugins.draw(vec![object], time, Some(&uri));
    let (_, response) = state
        .preview
        .show_drawn(ui, &scene, path, preview.front, true);
    state.preview.orbit(ui, &response);
    state.drawn_asset = Some((path.to_string(), description));
}

/// The asset's path from the project root, the name `asset.manifest` lists it under.
fn project_uri(project_root: &str, path: &str) -> String {
    let root = format!("{}/", project_root.trim_end_matches('/'));
    path.strip_prefix(&root).unwrap_or(path).to_string()
}

/// What a plugin says about the file it shows comes from the last frame.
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
                ("Image", vec![("width".to_string(), format!("{} px", preview.width)), ("height".to_string(), format!("{} px", preview.height))])
            }
            _ => match &state.drawn_asset {
                Some((drawn, description)) if *drawn == path && !description.facts.is_empty() => (description.title.as_str(), description.facts.clone()),
                _ => return,
            },
        };
        widgets::section(ui, None, title, false, |_| {});
        for (name, value) in rows {
            widgets::values(ui, 0, &name, &[value]);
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
