use crate::preview::{OrbitCamera, PreviewScene, PREVIEW_REPORT, PREVIEW_REQUEST};
use crate::runner::capture::take_preview_frame;
use crate::theme;
use eframe::egui::{self, Ui};
use glam::{Mat4, Vec3};

/// The UI half of the preview: sends what to show to the runner, paints its frames and drives the orbit camera.
pub struct PreviewView {
    texture: Option<egui::TextureHandle>,
    pub camera: OrbitCamera,
    /// what the camera was last framed for; a new key frames the next scene once it has loaded
    frame_key: String,
    frame_front: bool,
    frame_pending: bool,
}

impl PreviewView {
    pub fn new() -> PreviewView {
        PreviewView {
            texture: None,
            camera: OrbitCamera::framing(Vec3::ZERO, 2.0),
            frame_key: String::new(),
            frame_front: false,
            frame_pending: false,
        }
    }

    /// Shows `scene` in the rest of `ui`. `frame_key` names what is being looked at (a file path, say): when it changes
    /// the camera frames the new scene, front-on when `front` is set. Returns the viewport rect and its response.
    pub fn show(&mut self, ui: &mut Ui, project_root: &str, scene: PreviewScene, frame_key: &str, front: bool) -> (egui::Rect, egui::Response) {
        if frame_key != self.frame_key {
            self.frame_key = frame_key.to_string();
            self.frame_front = front;
            self.frame_pending = true;
        }

        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(egui::vec2(1.0, 1.0)), egui::Sense::click_and_drag());
        let pixels_per_point = ui.ctx().pixels_per_point();
        let width = (rect.width() * pixels_per_point).round().max(1.0) as u32;
        let height = (rect.height() * pixels_per_point).round().max(1.0) as u32;

        let generation = {
            let mut request = PREVIEW_REQUEST.lock();
            request.project_root = project_root.to_string();
            request.set_scene(scene);
            request.width = width;
            request.height = height;
            request.eye = self.camera.eye().to_array();
            request.target = self.camera.target.to_array();
            request.mark_shown();
            request.generation
        };
        self.frame_when_ready(generation);

        if let Some(frame) = take_preview_frame() {
            let image = egui::ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &frame.rgba);
            match &mut self.texture {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.texture = Some(
                        ui.ctx()
                            .load_texture("curio_preview", image, egui::TextureOptions::LINEAR),
                    )
                }
            }
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::BG_PRIMARY);
        if let Some(texture) = &self.texture {
            painter.image(texture.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }

        let report = PREVIEW_REPORT.lock();
        let message = report
            .gpu_error
            .clone()
            .or_else(|| if report.generation == generation { report.error.clone() } else { None });
        drop(report);
        if let Some(message) = message {
            painter.text(rect.left_top() + egui::vec2(10.0, 10.0), egui::Align2::LEFT_TOP, message, egui::FontId::proportional(12.0), theme::RED);
        }

        // frames arrive from the runner thread on their own clock
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
        (rect, response)
    }

    /// Drag to orbit, scroll to zoom.
    pub fn orbit(&mut self, ui: &Ui, response: &egui::Response) {
        if response.dragged() {
            self.camera.apply_input(response.drag_delta(), 0.0);
        }
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if response.hovered() && scroll != 0.0 {
            self.camera.apply_input(egui::Vec2::ZERO, scroll);
        }
    }

    pub fn reset_camera(&mut self) {
        self.frame_pending = true;
    }

    /// The camera's view-projection for a viewport `rect`, matching the frame the engine draws.
    pub fn view_proj(&self, rect: egui::Rect) -> Mat4 {
        self.camera.view_proj(rect.width() / rect.height().max(1.0))
    }

    /// Rereads every asset from disk on the next frame.
    pub fn reload_assets(&self) {
        PREVIEW_REQUEST.lock().reload_assets();
    }

    fn frame_when_ready(&mut self, generation: u64) {
        if !self.frame_pending {
            return;
        }
        let report = PREVIEW_REPORT.lock();
        if report.generation != generation || !report.ready {
            return;
        }
        self.frame_pending = false;
        // nothing to fit (an empty scene, a ui-only composition): keep the camera where it is
        let Some((min, max)) = report.bounds else { return };
        let (min, max) = (Vec3::from(min), Vec3::from(max));
        let center = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        self.camera = if self.frame_front { OrbitCamera::framing_front(center, radius) } else { OrbitCamera::framing(center, radius) };
    }
}
