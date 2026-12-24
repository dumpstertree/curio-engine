//! The composition editor: a viewport drawn from what plugins make of the facets (`crate::scene`), with the move/rotate/scale
//! gizmo (`prefab_gizmo.rs`), grid and selection drawn over it, and the tree + component/field inspector.

use crate::design::AssetLink;
use crate::fs_ops;
use crate::icons::Icon;
use crate::pane::Pane;
use crate::panels::{asset_tab, left_panel, placeholder, widgets};
use crate::prefab_gizmo::{self, GizmoTarget};
use crate::prefab_preview;
use crate::prefab_resolver;
use crate::prefab_state::{GizmoMode, GizmoSpace, PrefabAction};
use crate::prefab_transforms::{self, RendererKind};
use crate::prefab_types::{self, EntryType, FieldDescriptor, PrefabComponentRaw, PrefabGameObjectRaw};
use crate::preview::PREVIEW_REPORT;
use crate::scene::composition_objects;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, Key, Modifiers, RichText, Ui};
use glam::Vec3;

// ─────────────────────────────────────────────────────────────────────────────
// Viewport (3D scene)
// ─────────────────────────────────────────────────────────────────────────────

pub fn show_viewport(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let project_root = state.project_path.clone();
    state.prefab.ensure_loaded(&project_root, path);

    if let Some(err) = &state.prefab.load_error {
        placeholder::message(ui, &format!("The composition failed to load: {err}"), theme::RED);
        return;
    }
    undo_keys(ui, state, &project_root);

    let Some(resolved) = &state.prefab.resolved else {
        placeholder::message(ui, "Loading", theme::TEXT_MUTED);
        return;
    };

    let full_raw = prefab_resolver::resolved_to_raw_full(resolved);

    // `has_local_transform`/`next_comp_index`/`effective` describe the
    // COMMITTED state — needed to decide (at drag start) whether a local
    // `Transform3D` override needs adding, and what to seed it with.
    // `world_matrix`/`parent_world_matrix` describe where the object
    // actually IS *this frame* — computed further down from `preview_raw`
    // (which bakes in any live drag value), not from `full_raw` — otherwise
    // the gizmo's drawn position stays frozen at the pre-drag location
    // while the mesh itself visibly moves, since `full_raw` never reflects
    // an in-progress (uncommitted) drag.
    let selected_path = state.prefab.selected_path.clone();
    let local_info = selected_path.as_ref().and_then(|sel_path| {
        let raw_root = state.prefab.raw.as_ref()?;
        let local_node = prefab_types::get_node_at_path(raw_root, sel_path)?;
        let has_local_transform = local_node
            .components
            .iter()
            .any(|c| c.kind == "Transform3D");
        let next_comp_index = local_node
            .components
            .iter()
            .position(|c| c.kind == "Transform3D")
            .unwrap_or(local_node.components.len());

        let full_node = prefab_types::get_node_at_path(&full_raw, sel_path);
        let effective = full_node
            .and_then(|n| n.components.iter().find(|c| c.kind == "Transform3D"))
            .map(prefab_types::read_transform_fields)
            .unwrap_or_default();

        Some((effective, has_local_transform, next_comp_index))
    });

    let mut gizmo_mode = state.prefab.gizmo_mode;
    let mut gizmo_space = state.prefab.gizmo_space;
    let mut gizmo_drag = state.prefab.gizmo_drag.take();
    if local_info.is_none() {
        gizmo_drag = None;
    }

    // W/E/R switch gizmo mode — standard convention, matching most 3D
    // editors. Guarded on nothing currently having keyboard focus so
    // typing "w"/"e"/"r" into a rename box or a text field elsewhere in
    // the inspector doesn't accidentally change modes out from under you.
    if ui.ctx().memory(|m| m.focused().is_none()) {
        ui.ctx().input(|i| {
            if i.key_pressed(egui::Key::W) {
                gizmo_mode = GizmoMode::Translate;
            } else if i.key_pressed(egui::Key::E) {
                gizmo_mode = GizmoMode::Rotate;
            } else if i.key_pressed(egui::Key::R) {
                gizmo_mode = GizmoMode::Scale;
            }
        });
    }

    let preview_raw = match (&gizmo_drag, &selected_path) {
        (Some(drag), Some(sel_path)) if &drag.path == sel_path => {
            let mode = mode_of_drag(drag);
            let mut tree = full_raw.clone();
            if let Some(node) = prefab_types::get_node_at_path_mut(&mut tree, sel_path) {
                if let Some(comp) = node.components.iter_mut().find(|c| c.kind == "Transform3D") {
                    let mut fields = prefab_types::read_transform_fields(comp);
                    match mode {
                        GizmoMode::Translate => fields.position = drag.current_value,
                        GizmoMode::Rotate => fields.rotation = drag.current_value,
                        GizmoMode::Scale => fields.scale = drag.current_value,
                    }
                    *comp = prefab_types::write_transform_fields(comp, fields);
                } else {
                    let mut fields = prefab_types::TransformFields::default();
                    match mode {
                        GizmoMode::Translate => fields.position = drag.current_value,
                        GizmoMode::Rotate => fields.rotation = drag.current_value,
                        GizmoMode::Scale => fields.scale = drag.current_value,
                    }
                    node.components
                        .push(prefab_types::write_transform_fields(&prefab_types::default_component("Transform3D"), fields));
                }
            }
            tree
        }
        _ => full_raw.clone(),
    };

    // Now that `preview_raw` exists (reflecting any live drag), compute the
    // gizmo's actual draw position from it — this is the fix for "the
    // gizmo doesn't follow the object while dragging."
    let gizmo_target_info = selected_path
        .as_ref()
        .zip(local_info)
        .map(|(sel_path, (effective, has_local_transform, next_comp_index))| {
            let (world_matrix, parent_world_matrix) = prefab_transforms::world_matrices_for_path(&preview_raw, sel_path);
            (sel_path.clone(), world_matrix, parent_world_matrix, effective, has_local_transform, next_comp_index)
        });

    // ui nodes are laid out in screen pixels by the ui overlay, where the 3D gizmo means nothing
    let selected_is_ui = selected_path
        .as_ref()
        .and_then(|p| prefab_types::get_node_at_path(&preview_raw, p))
        .is_some_and(|n| n.components.iter().any(|c| c.kind == "UiNode"));

    let entries = prefab_transforms::collect_render_entries(&project_root, &preview_raw);
    let tree = prefab_preview::with_asset_paths(&project_root, &preview_raw);
    let objects = composition_objects(&tree);
    let facets: Vec<String> = objects.iter().map(|x| x.facet.clone()).collect();
    let drawn = state.plugins.draw(objects, None);
    let old_preview = facets
        .iter()
        .any(|x| prefab_preview::DRAWN_BY_PREVIEW.contains(&x.as_str()) && !drawn.facets.contains(x));
    let plugins_ready = !state.plugins.is_building();
    if state.prefab.camera_reset_requested {
        state.preview.reset_camera();
        state.prefab.camera_reset_requested = false;
    }

    // Collected inside the closure below and applied to `state.prefab` after it
    // ends, so the closure only borrows the preview and the picker.
    let mut pending_select: Option<Option<Vec<usize>>> = None;
    let mut gizmo_actions: Vec<PrefabAction> = Vec::new();
    let mut reload_assets = false;
    let (can_undo, can_redo) = (state.prefab.can_undo(), state.prefab.can_redo());
    let (mut undo, mut redo) = (false, false);
    let focused = state.focused == Pane::Center;
    let link = state.prefab.link.clone();
    let preview = &mut state.preview;

    ui.vertical(|ui| {
        widgets::header(ui, focused, |ui| {
            if let Some(link) = &link {
                ui.add_space(4.0);
                widgets::link_mark(ui, link.gone);
                let name = path.rsplit('/').next().unwrap_or(path);
                widgets::title(ui, &format!("{name} (read only)"));
            }
            for (mode, icon, tooltip) in [(GizmoMode::Translate, Icon::Move, "Move (W)"), (GizmoMode::Rotate, Icon::Rotate, "Rotate (E)"), (GizmoMode::Scale, Icon::Scale, "Scale (R)")]
                .into_iter()
                .filter(|_| link.is_none())
            {
                if widgets::icon_toggle(ui, icon, tooltip, gizmo_mode == mode).clicked() {
                    gizmo_mode = mode;
                }
            }
            ui.add_space(4.0);
            for (space, label) in [(GizmoSpace::Global, "Global"), (GizmoSpace::Local, "Local")]
                .into_iter()
                .filter(|_| link.is_none())
            {
                if widgets::tab(ui, label, gizmo_space == space).clicked() {
                    gizmo_space = space;
                }
            }
            widgets::right(ui, |ui| {
                if widgets::icon_button(ui, Icon::Reload, "Read the project's assets from disk again").clicked() {
                    reload_assets = true;
                }
                if widgets::icon_button(ui, Icon::Camera, "Reset the camera").clicked() {
                    preview.reset_camera();
                }
                if link.is_none() {
                    ui.add_space(4.0);
                    redo = history_button(ui, Icon::Redo, "Redo (Ctrl+Shift+Z)", can_redo);
                    undo = history_button(ui, Icon::Undo, "Undo (Ctrl+Z)", can_undo);
                }
            });
        });

        let (rect, response) = if old_preview {
            preview.show(ui, &project_root, prefab_preview::composition_scene(tree, &drawn.facets), path, false)
        } else {
            preview.show_drawn(ui, &drawn, path, plugins_ready)
        };
        let view_proj = preview.view_proj(rect);
        let camera_eye = preview.camera.eye();
        draw_grid(ui, rect, view_proj);

        let (ui_boxes, ui_viewport) = if old_preview {
            let report = PREVIEW_REPORT.lock();
            (report.ui_boxes.clone(), report.viewport)
        } else {
            (vec![], [0.0; 2])
        };
        let ui_to_screen = |p: [f32; 2]| egui::pos2(rect.min.x + p[0] / ui_viewport[0].max(1.0) * rect.width(), rect.min.y + p[1] / ui_viewport[1].max(1.0) * rect.height());
        if let Some(selected) = &selected_path {
            if let Some(ui_box) = ui_boxes.iter().find(|b| &b.path == selected) {
                let points: Vec<egui::Pos2> = ui_box.corners.iter().map(|c| ui_to_screen(*c)).collect();
                ui.painter_at(rect)
                    .add(egui::Shape::closed_line(points, egui::Stroke::new(1.5f32, theme::ACCENT)));
            }
        }

        // Gizmo takes priority over camera-drag/ray-pick when it's
        // actively involved (hovering close enough to start a drag, or
        // continuing one already in progress) — it reports back via the
        // `Some(..)` return whether it owns this frame's input.
        let mut gizmo_owns_input = false;
        if let (false, Some((gpath, world_matrix, parent_world_matrix, effective, has_local_transform, next_comp_index))) = (selected_is_ui || link.is_some(), &gizmo_target_info) {
            let target = GizmoTarget {
                path: gpath,
                world_matrix: *world_matrix,
                parent_world_matrix: *parent_world_matrix,
                effective: *effective,
                has_local_transform: *has_local_transform,
                next_comp_index: *next_comp_index,
            };
            if prefab_gizmo::interact(ui, rect, view_proj, camera_eye, gizmo_mode, gizmo_space, &target, &mut gizmo_drag, &mut gizmo_actions).is_some() {
                gizmo_owns_input = true;
            }
        }

        // Spine (RendererDynamic) objects have no triangles to pick, so each gets a clickable marker
        let mut marker_click: Option<Vec<usize>> = None;
        for entry in entries
            .iter()
            .filter(|e| e.renderer_kind == RendererKind::Dynamic)
        {
            let world_pos = entry.world_matrix.transform_point3(Vec3::ZERO);
            if let Some(screen_pos) = world_to_screen(world_pos, view_proj, rect) {
                let is_selected = selected_path.as_deref() == Some(entry.path.as_slice());
                let color = if is_selected { theme::ACCENT } else { theme::CREAM };
                ui.painter().circle_filled(screen_pos, 5.0, color);
                ui.painter()
                    .text(screen_pos + egui::vec2(8.0, -4.0), egui::Align2::LEFT_CENTER, &entry.name, egui::FontId::proportional(11.0), color);
                let marker_rect = egui::Rect::from_center_size(screen_pos, egui::vec2(14.0, 14.0));
                if !gizmo_owns_input && ui.rect_contains_pointer(marker_rect) && ui.input(|i| i.pointer.primary_clicked()) {
                    marker_click = Some(entry.path.clone());
                }
            }
        }

        if !gizmo_owns_input {
            preview.orbit(ui, &response);

            if let Some(path) = marker_click {
                pending_select = Some(Some(path));
            } else if response.clicked() && !response.dragged() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let local = pointer - rect.min;
                    // the ui overlay paints over the 3D scene, so its boxes are hit first, topmost first
                    let ui_x = local.x / rect.width() * ui_viewport[0];
                    let ui_y = local.y / rect.height() * ui_viewport[1];
                    let ui_hit = ui_boxes
                        .iter()
                        .filter(|b| b.contains(ui_x, ui_y))
                        .max_by(|a, b| {
                            a.depth
                                .total_cmp(&b.depth)
                                .then(a.path.len().cmp(&b.path.len()))
                        })
                        .map(|b| b.path.clone());
                    if let Some(path) = ui_hit {
                        pending_select = Some(Some(path));
                    } else if let Some((origin, dir)) = screen_to_ray(local, rect.size(), view_proj) {
                        pending_select = Some(drawn.pick(origin, dir));
                    }
                }
            }
        }
    });

    if reload_assets {
        state.preview.reload_assets();
        state.plugins.forget_assets();
    }
    state.prefab.gizmo_mode = gizmo_mode;
    state.prefab.gizmo_space = gizmo_space;
    state.prefab.gizmo_drag = gizmo_drag;

    if let Some(new_selection) = pending_select {
        state
            .prefab
            .apply(PrefabAction::Select(new_selection), &project_root);
    }
    state.prefab.apply_all(gizmo_actions, &project_root);
    if undo {
        state.prefab.undo(&project_root);
    }
    if redo {
        state.prefab.redo(&project_root);
    }
}

fn history_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| widgets::icon_button(ui, icon, tooltip).clicked())
        .inner
}

/// Ctrl+Z and Ctrl+Shift+Z or Ctrl+Y, unless a text field has the keyboard and undoes its own typing.
fn undo_keys(ui: &Ui, state: &mut EditorState, project_root: &str) {
    if ui.memory(|m| m.focused().is_some()) {
        return;
    }
    let redo = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y));
    if redo {
        state.prefab.redo(project_root);
    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
        state.prefab.undo(project_root);
    }
}

fn mode_of_drag(drag: &crate::prefab_state::GizmoDrag) -> GizmoMode {
    match &drag.kind {
        crate::prefab_state::GizmoDragKind::Translate { .. } => GizmoMode::Translate,
        crate::prefab_state::GizmoDragKind::Rotate { .. } => GizmoMode::Rotate,
        crate::prefab_state::GizmoDragKind::Scale { .. } => GizmoMode::Scale,
    }
}

// A faint ground grid on y = 0 under the engine's frame, for orientation. It is not depth-tested.
fn draw_grid(ui: &Ui, rect: egui::Rect, view_proj: glam::Mat4) {
    const HALF: i32 = 10;
    let painter = ui.painter_at(rect);
    for i in -HALF..=HALF {
        let color = if i == 0 { egui::Color32::from_white_alpha(40) } else { egui::Color32::from_white_alpha(14) };
        let f = i as f32;
        let h = HALF as f32;
        for (a, b) in [(Vec3::new(-h, 0.0, f), Vec3::new(h, 0.0, f)), (Vec3::new(f, 0.0, -h), Vec3::new(f, 0.0, h))] {
            if let (Some(a), Some(b)) = (world_to_screen(a, view_proj, rect), world_to_screen(b, view_proj, rect)) {
                painter.line_segment([a, b], egui::Stroke::new(1.0f32, color));
            }
        }
    }
}

fn world_to_screen(world: Vec3, view_proj: glam::Mat4, rect: egui::Rect) -> Option<egui::Pos2> {
    let clip = view_proj * world.extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let x = rect.min.x + (ndc.x * 0.5 + 0.5) * rect.width();
    let y = rect.min.y + (1.0 - (ndc.y * 0.5 + 0.5)) * rect.height();
    Some(egui::pos2(x, y))
}

/// Unprojects a click at `local` (pixels, relative to the viewport rect) into
/// a world-space ray, given the camera's combined `view_proj`.
fn screen_to_ray(local: egui::Vec2, size: egui::Vec2, view_proj: glam::Mat4) -> Option<(Vec3, Vec3)> {
    let ndc_x = (local.x / size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (local.y / size.y) * 2.0;
    let inv = view_proj.inverse();

    let near = inv * glam::Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
    let far = inv * glam::Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
    if near.w == 0.0 || far.w == 0.0 {
        return None;
    }
    let near = near.truncate() / near.w;
    let far = far.truncate() / far.w;
    Some((near, (far - near).normalize()))
}

// ─────────────────────────────────────────────────────────────────────────────
// Inspector (tree + component/field editing)
// ─────────────────────────────────────────────────────────────────────────────

pub fn show_inspector(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let project_root = state.project_path.clone();
    state.prefab.ensure_loaded(&project_root, path);

    widgets::header(ui, state.focused == Pane::Right, |ui| {
        widgets::title(ui, "Inspector");
        widgets::right(ui, |ui| {
            if widgets::icon_button(ui, Icon::Reload, "Read the composition from disk again").clicked() {
                state.prefab.reload(&project_root);
            }
        });
    });

    let mut actions = Vec::new();
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(err) = &state.prefab.load_error {
            widgets::note(ui, err, theme::RED);
            return;
        }
        let Some(root) = &state.prefab.raw else {
            widgets::note(ui, "Loading", theme::TEXT_MUTED);
            return;
        };
        // the root's facets show while nothing is selected
        let selected = state.prefab.selected_path.clone().unwrap_or_default();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                asset_tab::asset_facts(ui, state, path);
                let read_only = state.prefab.link.is_some();
                if let Some(link) = &state.prefab.link {
                    link_facts(ui, state, link);
                }
                widgets::section(ui, None, "Objects", false, |ui| {
                    if !read_only && widgets::small_icon_button(ui, Icon::Plus, "Add a child to the selected object").clicked() {
                        actions.push(PrefabAction::AddChild(selected.clone()));
                    }
                });
                object_rows(ui, state, root, &[], &mut actions);
                if let Some(node) = prefab_types::get_node_at_path(root, &selected) {
                    ui.add_space(4.0);
                    widgets::rule(ui);
                    if read_only {
                        facts(ui, node, &project_root);
                    } else {
                        facets(ui, node, &selected, &mut actions, &project_root);
                    }
                }
            });
    });

    state.prefab.apply_all(actions, &project_root);
    if !ui.input(|i| i.pointer.any_down()) {
        state.prefab.end_drag();
    }
}

fn object_rows(ui: &mut Ui, state: &EditorState, node: &PrefabGameObjectRaw, path: &[usize], actions: &mut Vec<PrefabAction>) {
    let is_selected = state.prefab.selected_path.as_deref() == Some(path);
    // open unless closed by hand, so a new child is visible at once
    let closed_key = format!("closed:{path:?}");
    let is_open = !state.prefab.expanded_nodes.contains(&closed_key);
    let has_children = !node.children.is_empty();

    let (row, toggled) = widgets::tree_row(ui, ("prefab_object", path), path.len(), is_selected, has_children.then_some(is_open), |ui| {
        let mut enabled = node.enabled;
        if ui
            .add_enabled(state.prefab.link.is_none(), egui::Checkbox::without_text(&mut enabled))
            .on_hover_text("Enabled")
            .changed()
        {
            actions.push(PrefabAction::SetEnabled(path.to_vec(), enabled));
        }
        widgets::row_label(ui, &node.name, if is_selected { theme::ACCENT } else { theme::TEXT_PRIMARY });
    });
    if toggled {
        actions.push(PrefabAction::ToggleExpand(closed_key));
    } else if row.clicked() {
        actions.push(PrefabAction::Select(if is_selected { None } else { Some(path.to_vec()) }));
    }
    if !path.is_empty() && state.prefab.link.is_none() && row.contains_pointer() {
        widgets::row_actions(ui, row.rect, is_selected, 2, |ui| {
            if widgets::small_icon_button(ui, Icon::Bin, "Delete").clicked() {
                actions.push(PrefabAction::RemoveChild(path.to_vec()));
            }
            if widgets::small_icon_button(ui, Icon::Copy, "Duplicate").clicked() {
                actions.push(PrefabAction::DuplicateChild(path.to_vec()));
            }
        });
    }

    if is_open {
        for (i, child) in node.children.iter().enumerate() {
            let mut child_path = path.to_vec();
            child_path.push(i);
            object_rows(ui, state, child, &child_path, actions);
        }
    }
}

/// Where a linked composition comes from.
fn link_facts(ui: &mut Ui, state: &EditorState, link: &AssetLink) {
    let source = state
        .design
        .sources
        .designs
        .iter()
        .find(|x| x.key() == link.design);
    widgets::values(ui, 0, "design", &[source.map_or("not linked any more".to_string(), |x| x.title().to_string())]);
    if link.gone {
        widgets::note(ui, "Its board is no longer in the design. Fetching leaves this file as it is.", theme::RED);
    }
    widgets::note(ui, "Edit it in the design and fetch again. To build on it here, make it the base of another composition.", theme::TEXT_MUTED);
}

/// The base and facets of the selected object, without a way to change them.
fn facts(ui: &mut Ui, node: &PrefabGameObjectRaw, project_root: &str) {
    if let Some(base) = &node.base {
        let name = fs_ops::read_manifest(project_root)
            .into_iter()
            .find(|entry| entry.id.to_string() == *base)
            .map_or(base.clone(), |entry| entry.name);
        widgets::values(ui, 0, "base", &[name]);
    }
    for facet in &node.components {
        widgets::section(ui, Some(Icon::for_component(&facet.kind)), &facet.kind, false, |_| {});
        for field in &facet.fields {
            let (name, value) = prefab_types::split_field(field);
            let value = value.trim();
            let parts = match value.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
                Some(inner) => inner.split(',').map(|x| x.trim().to_string()).collect(),
                None => vec![value.to_string()],
            };
            widgets::values(ui, 0, &name, &parts);
        }
    }
}

/// The base and facets of the selected object.
fn facets(ui: &mut Ui, node: &PrefabGameObjectRaw, path: &[usize], actions: &mut Vec<PrefabAction>, project_root: &str) {
    widgets::field(ui, "base", theme::TEXT_SECONDARY, |ui| {
        if let Some(base) = asset_dropdown(ui, ("prefab_base", path), node.base.as_deref(), &[".comp"], "none", project_root) {
            actions.push(PrefabAction::SetBase(path.to_vec(), base));
        }
    });
    for (i, facet) in node.components.iter().enumerate() {
        facet_block(ui, facet, i, node.components.len(), path, actions, project_root);
    }
    ui.add_space(4.0);
    widgets::row(ui, |ui| add_facet_button(ui, path, &node.components, actions, project_root));
}

fn facet_block(ui: &mut Ui, facet: &PrefabComponentRaw, index: usize, count: usize, path: &[usize], actions: &mut Vec<PrefabAction>, project_root: &str) {
    widgets::section(ui, Some(Icon::for_component(&facet.kind)), &facet.kind, false, |ui| {
        ui.visuals_mut().override_text_color = Some(theme::TEXT_MUTED);
        if widgets::small_icon_button(ui, Icon::Bin, "Remove").clicked() {
            actions.push(PrefabAction::RemoveComponent(path.to_vec(), index));
        }
        if index + 1 < count && widgets::small_icon_button(ui, Icon::ArrowDown, "Move down").clicked() {
            actions.push(PrefabAction::MoveComponent(path.to_vec(), index, index + 1));
        }
        if index > 0 && widgets::small_icon_button(ui, Icon::ArrowUp, "Move up").clicked() {
            actions.push(PrefabAction::MoveComponent(path.to_vec(), index, index - 1));
        }
    });

    let known_fields = crate::prefab_facets::component_fields(project_root, &facet.kind);
    let extra_fields: Vec<FieldDescriptor> = facet
        .fields
        .iter()
        .map(|f| prefab_types::split_field(f).0)
        .filter(|name| !known_fields.iter().any(|known| known.name == *name))
        .map(|name| FieldDescriptor { name, kind: EntryType::Float })
        .collect();
    for field in known_fields.iter().chain(extra_fields.iter()) {
        field_row(ui, facet, field, index, path, actions, project_root);
    }
}

fn field_row(ui: &mut Ui, facet: &PrefabComponentRaw, field: &FieldDescriptor, facet_index: usize, path: &[usize], actions: &mut Vec<PrefabAction>, project_root: &str) {
    let value = facet.fields.iter().find_map(|f| {
        let (name, value) = prefab_types::split_field(f);
        (name == field.name).then_some(value)
    });
    let set = |value: &str| PrefabAction::SetComponentField(path.to_vec(), facet_index, prefab_types::join_field(&field.name, value));
    let clear = || PrefabAction::RemoveComponentField(path.to_vec(), facet_index, field.name.clone());
    let axes = match &field.kind {
        EntryType::Vector2 => 2,
        EntryType::Vector3 => 3,
        EntryType::Vector4 => 4,
        _ => 1,
    };

    let color = if value.is_some() { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED };
    widgets::field(ui, &field.name, color, |ui| {
        if let EntryType::Asset(suffix) = &field.kind {
            let id_source = ("prefab_field", path, facet_index, &field.name);
            if let Some(picked) = asset_dropdown(ui, id_source, value.as_deref().filter(|v| !v.trim().is_empty()), &[suffix.as_str()], "none", project_root) {
                actions.push(picked.map_or_else(clear, |id| set(&id)));
            }
            return;
        }

        let Some(value) = &value else {
            if ui
                .small_button("set")
                .on_hover_text("Give this field a value here")
                .clicked()
            {
                actions.push(match &field.kind {
                    EntryType::Bool => set("false"),
                    _ if axes > 1 => set(&prefab_types::format_tuple(&vec![0.0; axes])),
                    _ => set("0"),
                });
            }
            return;
        };

        ui.scope(|ui| {
            ui.visuals_mut().override_text_color = Some(theme::TEXT_MUTED);
            if widgets::small_icon_button(ui, Icon::Cross, "Clear this field").clicked() {
                actions.push(clear());
            }
        });
        match &field.kind {
            EntryType::Bool => {
                let mut checked = value == "true";
                if ui.checkbox(&mut checked, "").changed() {
                    actions.push(set(if checked { "true" } else { "false" }));
                }
            }
            EntryType::Float | EntryType::Int => {
                // fields the facet list does not know are taken for numbers, but may hold text
                let Ok(mut number) = value.trim().parse::<f64>() else {
                    let id = egui::Id::new(("prefab_text", path, facet_index, &field.name));
                    if let Some(text) = widgets::text_field(ui, id, value).filter(|t| !t.trim().is_empty()) {
                        actions.push(set(&text));
                    }
                    return;
                };
                let before = number;
                let whole = matches!(field.kind, EntryType::Int);
                let mut drag = egui::DragValue::new(&mut number)
                    .speed(if whole { 0.2 } else { 0.05 })
                    .update_while_editing(false);
                if whole {
                    drag = drag.fixed_decimals(0);
                }
                let width = ui.available_width();
                ui.add_sized(egui::vec2(width, widgets::FIELD_HEIGHT), drag);
                if number != before {
                    let number = if whole { number.round() } else { number };
                    actions.push(set(&number.to_string()));
                }
            }
            _ => {
                let mut numbers = prefab_types::parse_tuple(value);
                numbers.resize(axes, 0.0);
                let gaps = ui.spacing().item_spacing.x * (axes - 1) as f32;
                let size = egui::vec2((ui.available_width() - gaps) / axes as f32, widgets::FIELD_HEIGHT);
                ui.spacing_mut().button_padding.x = 2.0;
                ui.spacing_mut().interact_size.x = 0.0;
                let before = numbers.clone();
                for (number, axis) in numbers.iter_mut().zip(["X", "Y", "Z", "W"]).rev() {
                    let drag = egui::DragValue::new(number)
                        .speed(0.05)
                        .max_decimals(2)
                        .update_while_editing(false);
                    ui.add_sized(size, drag).on_hover_text(axis);
                }
                // not `changed()`: that is also true for a number typed over with itself
                if numbers != before {
                    actions.push(set(&prefab_types::format_tuple(&numbers)));
                }
            }
        }
    });
}

fn add_facet_button(ui: &mut Ui, path: &[usize], existing: &[PrefabComponentRaw], actions: &mut Vec<PrefabAction>, project_root: &str) {
    ui.menu_button("+ Facet", |ui| {
        let mut any = false;
        for kind in crate::prefab_facets::all_component_types(project_root) {
            if existing.iter().any(|c| c.kind == kind) {
                continue;
            }
            any = true;
            if ui.button(&kind).clicked() {
                actions.push(PrefabAction::AddComponent(path.to_vec(), kind));
                ui.close_menu();
            }
        }
        if !any {
            ui.weak("All facets present");
        }
    });
}

// ── Asset dropdown (base / renderer-asset fields) ───────────────────────────
// Port of AssetDropdown.tsx. Returns `Some(new_value)` if the selection
// changed this frame (`Some(None)` = cleared), `None` if unchanged.
fn asset_dropdown(ui: &mut Ui, id_source: impl std::hash::Hash, value: Option<&str>, accepts: &[&str], placeholder: &str, project_root: &str) -> Option<Option<String>> {
    let entries = fs_ops::read_manifest(project_root);
    let current_id: Option<i16> = value.and_then(|v| v.trim().parse().ok());
    let current_entry = entries.iter().find(|e| Some(e.id) == current_id);
    let display = match (current_entry, current_id) {
        (Some(e), _) => e.name.clone(),
        (None, Some(id)) => format!("unknown ({id})"),
        (None, None) => placeholder.to_string(),
    };

    let mut result = None;
    egui::ComboBox::from_id_salt(id_source)
        .selected_text(display)
        .width(ui.available_width())
        .truncate()
        .icon(left_panel::chevron)
        .show_ui(ui, |ui| {
            if current_entry.is_some()
                && ui
                    .selectable_label(false, RichText::new("-- clear --").italics())
                    .clicked()
            {
                result = Some(None);
            }
            for entry in &entries {
                let ext = fs_ops::file_ext(&entry.uri);
                if !accepts.contains(&ext.as_str()) {
                    continue;
                }
                let label = format!("{}  ({})", entry.name, entry.uri.rsplit('/').next().unwrap_or(&entry.uri));
                if ui
                    .selectable_label(Some(entry.id) == current_id, label)
                    .clicked()
                {
                    result = Some(Some(entry.id.to_string()));
                }
            }
        });
    result
}
