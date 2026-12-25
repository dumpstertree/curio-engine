use curio_editor_api::egui::{self, Ui, Vec2};
use curio_editor_api::{AssetView, Drawing, ViewOptions, ViewResponse};

/// The editor's view, keeping what it was asked to draw, standing where it is put and clicking where it is told. It
/// shows x and z on the screen, `scale` pixels to a metre, whatever it looks at in the middle.
pub struct View {
    pub drawn: Vec<(Drawing, ViewOptions)>,
    pub click: Option<usize>,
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
            click: None,
            lowest: 0.0,
            scale: 20.0,
            camera: ([0.0, 1.65, -9.0], [0.0; 3]),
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

fn place(middle: egui::Pos2, target: [f32; 3], scale: f32, p: [f32; 3]) -> egui::Pos2 {
    middle + egui::vec2(p[0] - target[0] + (p[2] - target[2]) * 0.5, target[1] - p[1] + (p[2] - target[2]) * 0.3) * scale
}

impl AssetView for View {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.lowest = self.lowest.max(rect.bottom());
        self.drawn.push((drawing.clone(), options.clone()));
        let mut picked = None;
        let mut camera = options.look.unwrap_or(self.camera);
        if !options.still && !options.key.ends_with("#far") {
            self.camera = camera;
            self.middle = rect.center();
            picked = self.click.take();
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
