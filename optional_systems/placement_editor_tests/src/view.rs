use curio_editor_api::egui::{self, Ui, Vec2};
use curio_editor_api::{AssetView, Drawing, ViewOptions, ViewResponse};

/// The editor's 3D view, keeping what it was asked to draw and clicking where it is told
#[derive(Default)]
pub struct View {
    pub drawn: Vec<Drawing>,
    pub click: Option<usize>,
}

impl AssetView for View {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, _: &ViewOptions) -> ViewResponse {
        let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.drawn.push(drawing.clone());
        ViewResponse {
            camera: ([0.0; 3], [0.0; 3]),
            response,
            picked: self.click.take(),
            to_screen: Box::new(|p| Some(egui::pos2(p[0], p[2]))),
        }
    }
}
