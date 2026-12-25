use crate::preview::PreviewView;
use crate::scene::DrawnScene;
use crate::theme;
use curio_editor_api::{AssetView, Drawing, ViewOptions, ViewResponse};
use eframe::egui::{self, Ui, Vec2};
use egui_wgpu::RenderState;
use glam::{Mat4, Vec3, Vec4};
use std::collections::HashMap;

// views not shown for this many frames are let go
const KEPT_FOR: u64 = 600;

/// The 3D views asset editors show in their own pages, one for each key they name.
pub struct PluginViews {
    gpu: Option<RenderState>,
    views: HashMap<String, (PreviewView, u64)>,
    frame: u64,
}

impl PluginViews {
    pub fn new(gpu: Option<RenderState>) -> PluginViews {
        PluginViews { gpu, views: HashMap::new(), frame: 0 }
    }

    /// Lets go of the views no editor showed for a while; once a frame.
    pub fn end_frame(&mut self) {
        let now = self.frame;
        self.views.retain(|_, (_, used)| *used + KEPT_FOR > now);
        self.frame += 1;
    }

    pub fn has_gpu(&self) -> bool {
        self.gpu.is_some()
    }
}

impl AssetView for PluginViews {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse {
        let gpu = self.gpu.clone();
        let (view, used) = self
            .views
            .entry(options.key.clone())
            .or_insert_with(|| (PreviewView::new(gpu), 0));
        *used = self.frame;
        let scene = DrawnScene::from_drawing(drawing);
        if options.frame {
            view.reset_camera();
        }
        if let Some(distance) = options.distance {
            view.camera.distance = distance.max(0.1);
        }
        if let Some((eye, target)) = options.look {
            view.look_from(&options.key, Vec3::from(eye), Vec3::from(target));
        }
        if options.turntable {
            view.camera.yaw += ui.input(|i| i.stable_dt).min(0.1) * 0.5;
            ui.ctx().request_repaint();
        }
        view.set_light(options.light);
        view.set_wind(options.wind);
        let (rect, response) = view.show_drawn_sized(ui, &scene, &options.key, false, true, size, options.lines);
        let mut picked = None;
        if !options.still {
            if !response.dragged_by(egui::PointerButton::Secondary) {
                view.orbit(ui, &response);
            } else {
                let delta = response.drag_delta();
                let camera = &mut view.camera;
                let forward = (camera.target - camera.eye()).normalize_or_zero();
                let right = forward.cross(Vec3::Y).normalize_or_zero();
                let up = right.cross(forward);
                camera.target += (-right * delta.x + up * delta.y) * camera.distance * 0.002;
            }
            if response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let view_proj = view.view_proj(rect);
                    if let Some((origin, direction)) = ray(pointer - rect.min, rect.size(), view_proj) {
                        picked = scene
                            .pick(origin, direction)
                            .and_then(|path| path.first().copied());
                    }
                }
            }
        }
        let view_proj = view.view_proj(rect);
        if options.wireframe {
            wireframe(ui, rect, view_proj, &scene);
        }
        ViewResponse {
            response,
            camera: (view.camera.eye().to_array(), view.camera.target.to_array()),
            picked,
            to_screen: Box::new(move |p| to_screen(Vec3::from(p), rect, view_proj)),
        }
    }
}

fn to_screen(p: Vec3, rect: egui::Rect, view_proj: Mat4) -> Option<egui::Pos2> {
    let clip = view_proj * Vec4::new(p.x, p.y, p.z, 1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some(egui::pos2(rect.min.x + (ndc.x * 0.5 + 0.5) * rect.width(), rect.min.y + (0.5 - ndc.y * 0.5) * rect.height()))
}

fn ray(local: Vec2, size: Vec2, view_proj: Mat4) -> Option<(Vec3, Vec3)> {
    let (x, y) = ((local.x / size.x) * 2.0 - 1.0, 1.0 - (local.y / size.y) * 2.0);
    let inverse = view_proj.inverse();
    let (near, far) = (inverse * Vec4::new(x, y, 0.0, 1.0), inverse * Vec4::new(x, y, 1.0, 1.0));
    if near.w == 0.0 || far.w == 0.0 {
        return None;
    }
    let (near, far) = (near.truncate() / near.w, far.truncate() / far.w);
    Some((near, (far - near).normalize()))
}

fn wireframe(ui: &Ui, rect: egui::Rect, view_proj: Mat4, scene: &DrawnScene) {
    let painter = ui.painter_at(rect);
    let stroke = egui::Stroke::new(1.0, theme::CREAM.gamma_multiply(0.5));
    for drawn in &scene.meshes {
        let matrix = Mat4::from_cols_array_2d(&drawn.matrix);
        let point = |i: u32| {
            drawn
                .mesh
                .vertices
                .get(i as usize)
                .and_then(|v| to_screen(matrix.transform_point3(Vec3::from(v.position)), rect, view_proj))
        };
        for tri in drawn.mesh.indices.chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (point(tri[0]), point(tri[1]), point(tri[2])) else { continue };
            painter.line_segment([a, b], stroke);
            painter.line_segment([b, c], stroke);
            painter.line_segment([c, a], stroke);
        }
    }
}
