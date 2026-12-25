use curio_editor_api::egui::{self, Ui, Vec2};
use curio_editor_api::{AssetView, Drawing, ViewOptions, ViewResponse};

/// The editor's view, keeping what it was asked to draw, standing where it is put. It shows the world from over its
/// front right, `scale` pixels to a metre, whatever it looks at in the middle.
pub struct View {
    pub drawn: Vec<(Drawing, ViewOptions)>,
    pub lowest: f32,
    pub scale: f32,
    /// The camera, and the middle of the view on the screen.
    pub camera: ([f32; 3], [f32; 3]),
    pub middle: egui::Pos2,
}

impl Default for View {
    fn default() -> View {
        View {
            drawn: vec![],
            lowest: 0.0,
            scale: 60.0,
            camera: ([4.0, 1.65, 6.6], [1.6, 0.85, 1.2]),
            middle: egui::Pos2::ZERO,
        }
    }
}

impl View {
    /// Where a place is on the screen.
    pub fn on_screen(&self, p: [f32; 3]) -> egui::Pos2 {
        place(self.middle, self.camera.1, self.scale, p)
    }
}

// without any depth, from a way that sees the floor and walls that look along +x and +z
fn place(middle: egui::Pos2, target: [f32; 3], scale: f32, p: [f32; 3]) -> egui::Pos2 {
    let [x, y, z] = [p[0] - target[0], p[1] - target[1], p[2] - target[2]];
    middle + egui::vec2(x * 0.8 - z * 0.6, -y * 0.8 + (x * 0.6 + z * 0.8) * 0.6) * scale
}

impl AssetView for View {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.lowest = self.lowest.max(rect.bottom());
        self.drawn.push((drawing.clone(), options.clone()));
        let picked = None;
        let mut camera = options.look.unwrap_or(self.camera);
        if !options.still {
            self.camera = camera;
            self.middle = rect.center();
        } else if options.look.is_none() {
            camera = self.camera;
        }
        let (middle, target, scale) = (rect.center(), camera.1, self.scale);
        ViewResponse {
            response,
            camera,
            picked,
            to_screen: Box::new(move |p| Some(place(middle, target, scale, p))),
        }
    }
}
