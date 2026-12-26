//! Painting the cells of a plant's picture.
use crate::grow::noise::noise;
use crate::grow::rng::Rng;
use crate::{Colour, Picture};

fn rgba(c: Colour, alpha: u8) -> [u8; 4] {
    let [r, g, b] = c.bytes();
    [r, g, b, alpha]
}

/// Half the width of a leaf of `outline` at `y` along it (0 base, 1 tip), as a share of its width.
pub fn leaf_half_width(outline: &str, widest: f32, y: f32) -> f32 {
    let widest = widest.clamp(0.05, 0.95);
    let shaped = if y < widest { 0.5 * y / widest } else { 0.5 + 0.5 * (y - widest) / (1.0 - widest) };
    let pi = std::f32::consts::PI;
    let oval = (pi * shaped).sin().max(0.0);
    let w = match outline {
        "round" => (1.0 - (2.0 * shaped - 1.0).powi(2)).max(0.0).sqrt(),
        "spear" => (if y < widest { y / widest } else { (1.0 - y) / (1.0 - widest) })
            .max(0.0)
            .powf(0.8),
        "heart" => oval.powf(0.7) * (1.0 + 0.25 * (1.0 - y)),
        "needle" => 0.3 * (1.0 - y * 0.8),
        "lobed" => oval * (0.7 + 0.3 * (y * 6.0 * pi).cos().abs()),
        "whole" => 1.0,
        _ => oval,
    };
    0.5 * w.min(1.0)
}

fn inside_leaf(outline: &str, widest: f32, x: f32, y: f32) -> bool {
    if !(0.0..=1.0).contains(&y) {
        return false;
    }
    let half = leaf_half_width(outline, widest, y);
    // a heart's notch at its base
    if outline == "heart" && y < 0.2 && (x - 0.5).abs() < (0.2 - y) * 0.6 {
        return false;
    }
    (x - 0.5).abs() <= half
}

pub fn leaf(p: &mut Picture, (x0, y0, w, h): (u32, u32, u32, u32), outline: &str, widest: f32, colours: [Colour; 2], own: Option<&Picture>) {
    for j in 0..h {
        for i in 0..w {
            let (x, y) = ((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32);
            let colour = match own {
                Some(own) => {
                    let [r, g, b, a] = own.sample([x, 1.0 - y]);
                    let tint = colours[0].mix(colours[1], y);
                    let c = Colour::new(r as f32 / 255.0 * tint.rgb[0] * 1.6, g as f32 / 255.0 * tint.rgb[1] * 1.6, b as f32 / 255.0 * tint.rgb[2] * 1.6);
                    rgba(c, if a >= 128 { 255 } else { 0 })
                }
                None if inside_leaf(outline, widest, x, y) => {
                    let rib = if (x - 0.5).abs() < 0.04 { 0.85 } else { 1.0 };
                    let edge = 1.0 - 0.15 * ((x - 0.5).abs() / leaf_half_width(outline, widest, y).max(0.01)).powi(4);
                    rgba(colours[0].mix(colours[1], y).shade(rib * edge), 255)
                }
                None => [0, 0, 0, 0],
            };
            p.set(x0 + i, y0 + j, colour);
        }
    }
}

/// A bark cell: `x` goes round the stem, `y` along it. Moss covers a share `moss` round the middle of `x`.
#[allow(clippy::too_many_arguments)]
pub fn bark(p: &mut Picture, (x0, y0, w, h): (u32, u32, u32, u32), style: &str, colours: [Colour; 2], contrast: f32, moss: f32, moss_colours: [Colour; 2], own: Option<&Picture>, seed: u64) {
    let pi = std::f32::consts::PI;
    for j in 0..h {
        for i in 0..w {
            let (x, y) = ((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32);
            let n = noise([x * 6.0, y * 6.0, 0.5], seed);
            let pattern = match (own, style) {
                (Some(own), _) => {
                    let [r, g, b, _] = own.sample([x, y]);
                    (r as f32 + g as f32 + b as f32) / 765.0
                }
                (None, "ridged") => 0.5 + 0.5 * (x * 2.0 * pi * 4.0 + n * 2.0).sin(),
                (None, "plates") => {
                    let (cx, cy) = (x * 4.0, y * 3.0 + if (x * 4.0) as i32 % 2 == 0 { 0.0 } else { 0.5 });
                    let crack = (cx.fract().min(1.0 - cx.fract())).min(cy.fract().min(1.0 - cy.fract()));
                    if crack < 0.08 { 0.0 } else { 0.75 + 0.25 * n }
                }
                (None, "rings") => 0.5 + 0.5 * (y * 2.0 * pi * 3.0).sin() * 0.8 + 0.1 * n,
                (None, "peeling") => {
                    if noise([x * 3.0, y * 2.0, 4.0], seed ^ 5) > 0.15 {
                        0.95
                    } else {
                        0.35 + 0.2 * n
                    }
                }
                _ => 0.5 + 0.25 * n,
            };
            let v = (0.5 + (pattern - 0.5) * contrast * 2.0).clamp(0.0, 1.0);
            let mut c = colours[0].mix(colours[1], v);
            let edge = moss * (0.8 + 0.4 * noise([x * 8.0, y * 8.0, 9.0], seed ^ 3));
            if (x - 0.5).abs() < edge * 0.5 {
                c = moss_colours[0].mix(moss_colours[1], 0.5 + 0.5 * n);
            }
            p.set(x0 + i, y0 + j, rgba(c, 255));
        }
    }
}

/// Many leaves of `outline` seen together, for a cluster's cards; empty around them. `contrast` is how far they differ in
/// light, from 0 to 1.
#[allow(clippy::too_many_arguments)]
pub fn cluster(p: &mut Picture, (x0, y0, w, h): (u32, u32, u32, u32), outline: &str, widest: f32, pairs: &[[Colour; 2]], leaves: usize, contrast: f32, shade: f32, seed: u64) {
    for j in 0..h {
        for i in 0..w {
            p.set(x0 + i, y0 + j, [0, 0, 0, 0]);
        }
    }
    let mut r = Rng::new(&[seed, 61]);
    let size = (w.min(h) as f32 * (0.1 + 0.9 / (leaves as f32).sqrt().max(1.0))).clamp(3.0, w as f32 * 0.6);
    // exact at both ends: all of `x` at 1, only the middle at 0
    let toward = |middle: f32, x: f32| x * contrast + middle * (1.0 - contrast);
    for k in 0..leaves.max(1) {
        // later leaves lie on top and are lit
        let light = toward(0.875, 0.65 + 0.45 * k as f32 / leaves.max(1) as f32);
        let angle = r.unit() * std::f32::consts::TAU;
        let distance = r.unit().sqrt() * 0.4;
        let (cx, cy) = (0.5 + angle.cos() * distance, 0.5 + angle.sin() * distance);
        let turn = r.unit() * std::f32::consts::TAU;
        let pair = pairs[r
            .pick(pairs.len().max(1))
            .min(pairs.len().saturating_sub(1))];
        let (s, c) = turn.sin_cos();
        let half = size / 2.0;
        let (px, py) = (cx * w as f32, cy * h as f32);
        for j in (py - size).max(0.0) as u32..((py + size) as u32).min(h) {
            for i in (px - size).max(0.0) as u32..((px + size) as u32).min(w) {
                let (dx, dy) = (i as f32 + 0.5 - px, j as f32 + 0.5 - py);
                let (lx, ly) = ((dx * c + dy * s) / size + 0.5, (-dx * s + dy * c + half) / size);
                if inside_leaf(outline, widest, lx, ly) {
                    p.set(x0 + i, y0 + j, rgba(pair[0].mix(pair[1], toward(0.5, ly)).shade(light * shade), 255));
                }
            }
        }
    }
}

/// A petal from its middle (`y` 0) to its edge.
pub fn petal(p: &mut Picture, (x0, y0, w, h): (u32, u32, u32, u32), colours: [Colour; 2]) {
    for j in 0..h {
        for i in 0..w {
            let (x, y) = ((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32);
            let inside = inside_leaf("oval", 0.6, x, y);
            p.set(x0 + i, y0 + j, if inside { rgba(colours[0].mix(colours[1], y), 255) } else { [0, 0, 0, 0] });
        }
    }
}

/// Solid, from one colour at the top to the other at the bottom.
pub fn flat(p: &mut Picture, (x0, y0, w, h): (u32, u32, u32, u32), colours: [Colour; 2]) {
    for j in 0..h {
        for i in 0..w {
            p.set(x0 + i, y0 + j, rgba(colours[0].mix(colours[1], (j as f32 + 0.5) / h as f32), 255));
        }
    }
}
