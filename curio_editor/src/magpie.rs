//! A magpie on a branch in front of the moon, dithered: the picture behind everything while no game runs.

use crate::theme;
use eframe::egui::{Color32, ColorImage};

type Point = (f32, f32);

// drawn on a grid about 100 units wide, with y down; each shape is where it starts, then cubic curves (two handles, an end)
type Shape = (Point, &'static [[f32; 6]]);

const INK: [Shape; 5] = [
    // the branch and its twig
    ((200.0, 86.0), &[[150.0, 90.0, 100.0, 92.0, 58.0, 92.0], [20.0, 93.0, -30.0, 97.0, -90.0, 108.0], [-30.0, 101.0, 20.0, 98.0, 60.0, 97.0], [100.0, 97.0, 150.0, 96.0, 200.0, 94.0]]),
    ((-12.0, 98.0), &[[-22.0, 90.0, -30.0, 78.0, -34.0, 66.0], [-26.0, 78.0, -16.0, 88.0, -4.0, 96.0]]),
    // legs
    ((50.5, 77.0), &[[51.1, 77.3, 51.7, 77.7, 52.3, 78.0], [52.0, 82.0, 51.5, 87.0, 51.0, 91.0], [50.0, 91.0, 50.0, 91.0, 49.0, 91.0]]),
    ((57.0, 79.0), &[[58.0, 79.0, 58.0, 79.0, 59.0, 79.0], [59.0, 83.0, 58.9, 87.0, 58.8, 91.0], [58.0, 91.0, 58.0, 91.0, 56.8, 91.0]]),
    // beak, crown, back, tail, belly, throat
    (
        (17.0, 27.5),
        &[
            [21.0, 24.0, 25.5, 22.0, 29.0, 18.5],
            [33.0, 10.5, 44.0, 10.0, 49.0, 17.5],
            [53.0, 25.0, 60.0, 32.0, 65.0, 41.0],
            [71.0, 52.0, 74.0, 62.0, 76.0, 72.0],
            [80.0, 89.0, 85.0, 105.0, 89.0, 122.0],
            [89.5, 127.0, 85.0, 129.0, 82.0, 125.0],
            [76.0, 110.0, 71.0, 96.0, 65.0, 81.0],
            [57.0, 84.0, 46.0, 80.0, 39.5, 70.0],
            [32.5, 59.0, 31.5, 46.0, 32.5, 36.0],
            [30.0, 32.5, 25.5, 30.5, 17.0, 27.5],
        ],
    ),
];

const LIGHT: [Shape; 3] = [
    // belly
    ((36.0, 51.0), &[[43.0, 52.0, 50.0, 60.0, 53.0, 70.0], [54.0, 75.0, 53.5, 78.0, 51.5, 78.5], [45.0, 77.0, 38.5, 69.0, 36.5, 60.0], [36.3, 57.0, 36.2, 54.0, 36.0, 51.0]]),
    // wing
    ((54.0, 37.0), &[[62.0, 43.0, 68.0, 53.0, 70.0, 64.0], [61.0, 59.0, 54.5, 49.0, 54.0, 37.0]]),
    // eye
    ((34.5, 20.0), &[[34.5, 17.3, 38.5, 17.3, 38.5, 20.0], [38.5, 22.7, 34.5, 22.7, 34.5, 20.0]]),
];

const MOON: Point = (42.0, 58.0);
const MOON_RADIUS: f32 = 72.0;

/// The picture at `width` by `height`, with the bird in the bottom right corner.
pub fn image([width, height]: [usize; 2]) -> ColorImage {
    const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    // sized by the shorter side, so a narrow window does not crop the bird
    let size = (height as f32).min(width as f32 * 1.05);
    let unit = size * 0.0036;
    let origin = (width as f32 - size * 0.455, height as f32 - size * 0.505);

    let mut image = ColorImage::new([width, height], theme::BG_PRIMARY);
    for y in 0..height {
        for x in 0..width {
            let (u, v) = ((x as f32 - origin.0) / unit, (y as f32 - origin.1) / unit);
            let from_center = (u - MOON.0).hypot(v - MOON.1);
            let light = if from_center < MOON_RADIUS {
                // brightest towards its upper right
                0.8 - (u - 64.0).hypot(v - 32.0) * 0.0046
            } else {
                0.17 - (from_center - MOON_RADIUS) * 0.0036
            };
            if light > (BAYER[y % 4 * 4 + x % 4] + 0.5) / 16.0 {
                image[(x, y)] = theme::CREAM;
            }
        }
    }
    let place = |(x, y): Point| (origin.0 + x * unit, origin.1 + y * unit);
    for (shapes, color) in [(&INK[..], theme::BG_PRIMARY), (&LIGHT[..], theme::CREAM)] {
        for (start, curves) in shapes {
            fill(&mut image, &outline(*start, curves, place), color);
        }
    }
    image
}

/// The shape's curves as points close enough together to pass for them.
fn outline(start: Point, curves: &[[f32; 6]], place: impl Fn(Point) -> Point) -> Vec<Point> {
    const STEPS: usize = 12;
    let mut points = vec![place(start)];
    let mut from = start;
    for &[ax, ay, bx, by, x, y] in curves {
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            let s = 1.0 - t;
            let mix = |p: f32, a: f32, b: f32, q: f32| s * s * s * p + 3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t * q;
            points.push(place((mix(from.0, ax, bx, x), mix(from.1, ay, by, y))));
        }
        from = (x, y);
    }
    points
}

/// Fills a closed outline row by row, between each pair of places its edges cross the row.
fn fill(image: &mut ColorImage, points: &[Point], color: Color32) {
    let [width, height] = image.size;
    let mut crossings: Vec<f32> = vec![];
    for row in 0..height {
        let y = row as f32 + 0.5;
        crossings.clear();
        for (i, &(ax, ay)) in points.iter().enumerate() {
            let (bx, by) = points[(i + 1) % points.len()];
            if (ay <= y) != (by <= y) {
                crossings.push(ax + (y - ay) / (by - ay) * (bx - ax));
            }
        }
        crossings.sort_by(f32::total_cmp);
        for pair in crossings.chunks_exact(2) {
            let clamp = |x: f32| (x - 0.5).ceil().clamp(0.0, width as f32) as usize;
            for x in clamp(pair[0])..clamp(pair[1]) {
                image[(x, row)] = color;
            }
        }
    }
}
