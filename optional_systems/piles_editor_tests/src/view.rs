use curio_editor_api::egui::{self, Ui, Vec2};
use curio_editor_api::{AssetView, Drawing, ViewOptions, ViewResponse};

/// The editor's view, keeping what it was asked to draw and clicking where it is told. It looks straight along z, a
/// metre a hundred pixels.
#[derive(Default)]
pub struct View {
    pub drawn: Vec<(Drawing, ViewOptions)>,
    pub click: Option<usize>,
    pub lowest: f32,
    /// Where the origin is on the screen.
    pub origin: egui::Pos2,
}

impl AssetView for View {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.lowest = self.lowest.max(rect.bottom());
        self.drawn.push((drawing.clone(), options.clone()));
        let origin = rect.center();
        let mut picked = None;
        if !options.still {
            self.origin = origin;
            picked = self.click.take();
        }
        ViewResponse {
            camera: ([0.0; 3], [0.0; 3]),
            response,
            picked,
            to_screen: Box::new(move |p| Some(origin + egui::vec2(p[0] * 100.0 + p[2] * 40.0, -p[1] * 100.0 + p[2] * 30.0))),
        }
    }
}
