use curio_editor_api::egui::Color32;

/// How a thing is drawn in the preview.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub colour: Color32,
    /// How wide it is at scale 1.
    pub size: f32,
    /// Its outline from above; 0 is round.
    pub sides: usize,
    /// The path of a `.glb`, or empty.
    pub model: String,
}
