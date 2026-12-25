use curio_editor_api::egui::{Color32, RichText};

// Okabe and Ito's palette, which stays apart for colour-blind users, without its black
const PALETTE: [[f32; 3]; 8] = [[0.9, 0.62, 0.0], [0.34, 0.71, 0.91], [0.0, 0.62, 0.45], [0.94, 0.89, 0.26], [0.8, 0.47, 0.65], [0.84, 0.37, 0.0], [0.24, 0.51, 0.86], [0.75, 0.75, 0.75]];

pub const MARKED: Color32 = Color32::from_rgb(235, 200, 120);
pub const WARNING: Color32 = Color32::from_rgb(230, 110, 90);
pub const FIXED: Color32 = Color32::from_rgb(230, 190, 100);

/// A title. In its own colour, as the editor's theme draws `strong` text nearly black.
pub fn heading(text: impl Into<String>) -> RichText {
    RichText::new(text).color(Color32::from_rgb(255, 248, 203))
}

pub fn nth(index: usize) -> [f32; 3] {
    PALETTE[index % PALETTE.len()]
}

/// How well held a piece is by the share of its underside that touches, from red to green.
pub fn held(touching: f32, shaky: bool) -> [f32; 3] {
    if shaky {
        [0.85, 0.15, 0.1]
    } else if touching < 0.12 {
        [0.95, 0.75, 0.2]
    } else {
        [0.25, 0.65, 0.45]
    }
}
