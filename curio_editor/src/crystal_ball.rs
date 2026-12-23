//! A crystal ball in the dark, dithered in the editor's two accents: the picture behind everything while no game runs.

use crate::theme;
use eframe::egui::{Color32, ColorImage};

// drawn on a 512 unit square, with y down
const CENTER: (f32, f32) = (256.0, 211.0);
const RADIUS: f32 = 195.0;
// centre, then half its width and height
const STARS: [[f32; 4]; 3] = [[343.0, 147.0, 48.0, 64.0], [404.0, 222.0, 36.0, 48.0], [305.0, 286.0, 48.0, 64.0]];

/// The picture at `width` by `height`, with the ball in the bottom right corner.
pub fn image([width, height]: [usize; 2]) -> ColorImage {
    const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    // sized by the shorter side, so a narrow window does not crop the ball
    let size = (height as f32).min(width as f32 * 1.05);
    let unit = size * 0.00104;
    let origin = (width as f32 - size * 0.525, height as f32 - size * 0.565);

    let mut image = ColorImage::new([width, height], theme::BG_PRIMARY);
    for y in 0..height {
        for x in 0..width {
            let (light, color) = shade((x as f32 - origin.0) / unit, (y as f32 - origin.1) / unit);
            if light > (BAYER[y % 4 * 4 + x % 4] + 0.5) / 16.0 {
                image[(x, y)] = color;
            }
        }
    }
    image
}

/// How bright the picture is at a point, from 0 to 1, and in which colour.
fn shade(x: f32, y: f32) -> (f32, Color32) {
    let (dx, dy) = (x - CENTER.0, y - CENTER.1);
    let from_center = dx.hypot(dy);
    if from_center <= RADIUS {
        return glass(x, y, from_center);
    }
    // the lip of the stand catches the light under the ball
    if on_stand(x, y) {
        let lip = (RADIUS + 5.0..RADIUS + 15.0).contains(&from_center);
        return (if lip { 1.0 } else { 0.0 }, theme::CREAM);
    }
    // a dark gap keeps the glow behind from running into the glass
    if from_center < RADIUS + 9.0 {
        return (0.0, theme::CREAM);
    }
    let glow = if y > 492.0 {
        // the shelf it stands on
        0.24 - dx.abs() * 0.0008 - (y - 492.0) * 0.004
    } else {
        0.2 - (from_center - RADIUS) * 0.00078
    };
    (glow, theme::CREAM)
}

fn glass(x: f32, y: f32, from_center: f32) -> (f32, Color32) {
    // the power below 1 pulls the sides in to four points
    let in_star = |[cx, cy, w, h]: [f32; 4]| ((x - cx).abs() / w).powf(0.55) + ((y - cy).abs() / h).powf(0.55) < 1.0;
    if STARS.into_iter().any(in_star) {
        return (1.0, theme::CREAM);
    }
    // the window's reflection: an oval leaning along the glass, fading downwards
    let (hx, hy) = (x - 160.0, y - 108.0);
    let (along, across) = ((hx - hy) * 0.707, (hx + hy) * 0.707);
    if (along / 66.0).powi(2) + (across / 29.0).powi(2) < 1.0 {
        return (0.95 - (y - 60.0) * 0.0062, theme::CREAM);
    }
    let inside = 0.86 - (x - 178.0).hypot(y - 300.0) * 0.0042;
    let rim = ((from_center / RADIUS - 0.86) / 0.14).max(0.0).powi(2);
    let rim = rim * if x > CENTER.0 { 0.75 } else { 0.5 };
    (inside.max(0.03) + rim, theme::ACCENT)
}

fn on_stand(x: f32, y: f32) -> bool {
    let half = match y {
        366.0..440.0 => 109.0 + (y - 366.0) * 0.3,
        440.0..496.0 => 131.0 * (1.0 - ((y - 440.0) / 56.0).powi(2)).sqrt(),
        _ => return false,
    };
    (x - CENTER.0).abs() < half
}
