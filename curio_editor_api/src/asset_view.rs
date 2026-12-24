use crate::{Drawing, ViewOptions, ViewResponse};
use egui::{Ui, Vec2};

/// A 3D view an `AssetEditor` shows inside its own page, of what it draws from the file as it is being edited. Drag
/// to orbit, right drag to move, scroll to zoom.
pub trait AssetView {
    fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse;
}
