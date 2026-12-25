use crate::preview::{OrbitCamera, PreviewScene, PREVIEW_REPORT, PREVIEW_REQUEST};
use crate::runner::capture::take_preview_frame;
use crate::scene::{DrawnScene, SceneRenderer};
use crate::theme;
use eframe::egui::{self, Ui};
use egui_wgpu::RenderState;
use glam::{Mat4, Vec3};

/// The UI half of the preview: sends what to show to the runner, paints its frames and drives the orbit camera.
pub struct PreviewView {
    texture: Option<egui::TextureHandle>,
    // draws what plugins make of a scene, without the preview engine
    scenes: Option<SceneRenderer>,
    pub camera: OrbitCamera,
    /// what the camera was last framed for; a new key frames the next scene once it has loaded
    frame_key: String,
    frame_front: bool,
    frame_pending: bool,
}

impl PreviewView {
    pub fn new(gpu: Option<RenderState>) -> PreviewView {
        PreviewView {
            texture: None,
            scenes: gpu.map(SceneRenderer::new),
            camera: OrbitCamera::framing(Vec3::ZERO, 2.0),
            frame_key: String::new(),
            frame_front: false,
            frame_pending: false,
        }
    }

    /// Shows `scene` in the rest of `ui`. `frame_key` names what is being looked at (a file path, say): when it changes
    /// the camera frames the new scene. Returns the viewport rect and its response.
    pub fn show(&mut self, ui: &mut Ui, project_root: &str, scene: PreviewScene, frame_key: &str) -> (egui::Rect, egui::Response) {
        self.look_at(frame_key, false);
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

    fn look_at(&mut self, frame_key: &str, front: bool) {
        if frame_key != self.frame_key {
            self.frame_key = frame_key.to_string();
            self.frame_front = front;
            self.frame_pending = true;
        }
    }

    /// `show` for what plugins drew, seen front-on first when `front` is set. The camera waits for `ready` when there is nothing to frame yet.
    pub fn show_drawn(&mut self, ui: &mut Ui, scene: &DrawnScene, frame_key: &str, front: bool, ready: bool) -> (egui::Rect, egui::Response) {
        let size = ui.available_size();
        self.show_drawn_sized(ui, scene, frame_key, front, ready, size, None)
    }

    /// `show_drawn` in `size` points, drawn at `lines` pixels high when given and scaled up without smoothing.
    #[allow(clippy::too_many_arguments)]
    pub fn show_drawn_sized(&mut self, ui: &mut Ui, scene: &DrawnScene, frame_key: &str, front: bool, ready: bool, size: egui::Vec2, lines: Option<u32>) -> (egui::Rect, egui::Response) {
        self.look_at(frame_key, front);
        if self.frame_pending {
            let bounds = scene.bounds();
            if let Some((min, max)) = bounds {
                self.frame(min, max);
            }
            self.frame_pending = bounds.is_none() && !ready;
        }
        let (rect, response) = ui.allocate_exact_size(size.max(egui::vec2(1.0, 1.0)), egui::Sense::click_and_drag());
        let size = match lines {
            Some(lines) => egui::vec2(lines as f32 * rect.width() / rect.height().max(1.0), lines as f32),
            None => rect.size() * ui.ctx().pixels_per_point(),
        };
        let view_proj = self.view_proj(rect);
        let painter = ui.painter_at(rect);
        if let Some(scenes) = &mut self.scenes {
            scenes.set_nearest(lines.is_some());
            let texture = scenes.draw(scene, view_proj, size.x.round() as u32, size.y.round() as u32, theme::BG_SCENE);
            painter.image(texture, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        if !ready {
            painter.text(rect.left_bottom() + egui::vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, "Loading the editor's plugins", egui::FontId::proportional(12.0), theme::CREAM);
        }
        if !scene.errors.is_empty() {
            let text = painter.layout(scene.errors.join("\n"), egui::FontId::proportional(12.0), theme::RED, (rect.width() - 20.0).max(20.0));
            painter.galley(rect.left_top() + egui::vec2(10.0, 10.0), text, theme::RED);
        }
        if scene.moving {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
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

    /// The light what plugins drew is shown in: the way to it and its colour, or the editor's own.
    pub fn set_light(&mut self, light: Option<([f32; 3], [f32; 3])>) {
        if let Some(scenes) = &mut self.scenes {
            scenes.set_light(light);
        }
    }

    /// The wind what plugins drew sways in, as `ViewOptions::wind`.
    pub fn set_wind(&mut self, wind: [[f32; 4]; 2]) {
        if let Some(scenes) = &mut self.scenes {
            scenes.set_wind(wind);
        }
    }

    /// Stands the camera at `eye` for what `frame_key` names, instead of framing it.
    pub fn look_from(&mut self, frame_key: &str, eye: Vec3, target: Vec3) {
        self.look_at(frame_key, false);
        self.camera = OrbitCamera::looking(eye, target);
        self.frame_pending = false;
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
        self.frame(Vec3::from(min), Vec3::from(max));
    }

    fn frame(&mut self, min: Vec3, max: Vec3) {
        let center = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        self.camera = if self.frame_front { OrbitCamera::framing_front(center, radius) } else { OrbitCamera::framing(center, radius) };
    }
}
