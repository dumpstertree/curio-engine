use curio_editor_api::egui::{Color32, RichText};

// Okabe and Ito's palette, which stays apart for colour-blind users, without its black
const PALETTE: [[f32; 3]; 8] = [[0.9, 0.62, 0.0], [0.34, 0.71, 0.91], [0.0, 0.62, 0.45], [0.94, 0.89, 0.26], [0.8, 0.47, 0.65], [0.84, 0.37, 0.0], [0.24, 0.51, 0.86], [0.75, 0.75, 0.75]];

pub const MARKED: Color32 = Color32::from_rgb(235, 200, 120);
pub const WARNING: Color32 = Color32::from_rgb(230, 110, 90);
pub const FIXED: Color32 = Color32::from_rgb(230, 190, 100);
pub const FOLLOWS: Color32 = Color32::from_rgb(130, 200, 220);

/// A title. In its own colour, as the editor's theme draws `strong` text nearly black.
pub fn heading(text: impl Into<String>) -> RichText {
    RichText::new(text).color(Color32::from_rgb(255, 248, 203))
}

pub fn nth(index: usize) -> [f32; 3] {
    PALETTE[index % PALETTE.len()]
}

/// A heat map's colour, from dark blue at 0 through green to pale yellow at 1: ever lighter, so it reads without colour.
pub fn heat(x: f32) -> [u8; 3] {
    const RAMP: [[f32; 3]; 5] = [[38.0, 28.0, 82.0], [42.0, 82.0, 134.0], [42.0, 140.0, 128.0], [134.0, 196.0, 88.0], [250.0, 232.0, 112.0]];
    let at = x.clamp(0.0, 1.0) * (RAMP.len() - 1) as f32;
    let low = (at as usize).min(RAMP.len() - 2);
    [0, 1, 2].map(|i| (RAMP[low][i] + (RAMP[low + 1][i] - RAMP[low][i]) * (at - low as f32)) as u8)
}
