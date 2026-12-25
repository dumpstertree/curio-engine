//! Colours that stay apart for colour-blind users.
use curio_editor_api::egui::{Color32, RichText};
use placement_core::Stop;

// Okabe and Ito's palette, without its black
const PALETTE: [[u8; 3]; 8] = [[230, 159, 0], [86, 180, 233], [0, 158, 115], [240, 228, 66], [204, 121, 167], [213, 94, 0], [60, 130, 220], [190, 190, 190]];
// from dark to bright, each step also lighter than the last
const HEAT: [[f32; 3]; 5] = [[52.0, 10.0, 78.0], [59.0, 82.0, 139.0], [33.0, 145.0, 140.0], [122.0, 209.0, 81.0], [253.0, 231.0, 37.0]];

pub const MARKED: Color32 = Color32::from_rgb(235, 200, 120);
pub const WARNING: Color32 = Color32::from_rgb(230, 110, 90);
pub const FIXED: Color32 = Color32::from_rgb(230, 190, 100);

/// A title. In its own colour, as the editor's theme draws `strong` text nearly black.
pub fn heading(text: impl Into<String>) -> RichText {
    RichText::new(text).color(Color32::from_rgb(255, 248, 203))
}

pub fn nth(index: usize) -> Color32 {
    let [r, g, b] = PALETTE[index % PALETTE.len()];
    // the second time round is darker, so it is not taken for the first
    let dim = |x: u8| if (index / PALETTE.len()) % 2 == 1 { (x as f32 * 0.6) as u8 } else { x };
    Color32::from_rgb(dim(r), dim(g), dim(b))
}

/// 0 is dark and 1 bright.
pub fn heat(t: f32) -> Color32 {
    let x = t.clamp(0.0, 1.0) * (HEAT.len() - 1) as f32;
    let i = (x as usize).min(HEAT.len() - 2);
    let [r, g, b] = [0, 1, 2].map(|k| (HEAT[i][k] + (HEAT[i + 1][k] - HEAT[i][k]) * (x - i as f32)) as u8);
    Color32::from_rgb(r, g, b)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn stop(stop: Stop) -> Color32 {
    match stop {
        Stop::Closed => Color32::from_rgb(20, 20, 24),
        Stop::OffLine => Color32::from_rgb(48, 48, 56),
        Stop::Tags => Color32::from_rgb(110, 80, 60),
        Stop::Area => Color32::from_rgb(140, 70, 130),
        Stop::Needs => Color32::from_rgb(0, 90, 150),
        Stop::Chance => Color32::from_rgb(120, 125, 135),
        Stop::Max => Color32::from_rgb(200, 200, 205),
        Stop::Clearance => Color32::from_rgb(213, 94, 0),
        Stop::Spacing => Color32::from_rgb(230, 159, 0),
        Stop::Apart => Color32::from_rgb(240, 228, 66),
        Stop::Placed => Color32::from_rgb(0, 200, 140),
    }
}
