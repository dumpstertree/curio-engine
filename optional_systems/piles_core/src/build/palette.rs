use crate::{Colour, Picture};
use std::collections::HashMap;

const CELL: (u32, u32) = (6, 12);
/// The darkest and the palest a cell goes, as multiples of its colours.
pub const SHADES: (f32, f32) = (0.2, 1.6);

/// A picture that piles are coloured from, cut into cells: one for each colour pair or model picture used. Many piles
/// built with one palette share its picture, so their meshes can be merged and drawn at once.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub picture: Picture,
    // the cell's uvs: left, top, right, bottom
    cells: HashMap<u64, [f32; 4]>,
    pairs: Vec<([Colour; 2], [f32; 4])>,
    // the row being filled: x, y and height
    shelf: (u32, u32, u32),
    /// Something found no room, and took the nearest colour there was.
    pub full: bool,
}

impl Default for Palette {
    fn default() -> Palette {
        Palette::new(512, 512)
    }
}

impl Palette {
    /// Its picture never changes size, so meshes built with it stay right as more is added.
    pub fn new(width: u32, height: u32) -> Palette {
        Palette {
            picture: Picture::new(width.max(16), height.max(16)),
            cells: HashMap::new(),
            pairs: vec![],
            shelf: (0, 0, 0),
            full: false,
        }
    }

    // a free place `w` by `h`, with a border of one all round
    fn room(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let (pw, ph) = (w + 2, h + 2);
        let (mut x, mut y, mut row) = self.shelf;
        if x + pw > self.picture.width {
            (x, y, row) = (0, y + row, 0);
        }
        if pw > self.picture.width || y + ph > self.picture.height {
            self.full = true;
            return None;
        }
        self.shelf = (x + pw, y, row.max(ph));
        Some((x + 1, y + 1))
    }

    fn paint(&mut self, (x, y): (u32, u32), (w, h): (u32, u32), colour: impl Fn(f32, f32) -> [u8; 3]) -> [f32; 4] {
        // the border repeats the cell's edge, so filtering does not bleed in its neighbours
        for j in 0..h + 2 {
            for i in 0..w + 2 {
                let at = |k: u32, n: u32| (k.clamp(1, n) - 1) as f32 / (n - 1).max(1) as f32;
                let [r, g, b] = colour(at(i, w), at(j, h));
                self.picture.set(x + i - 1, y + j - 1, [r, g, b, 255]);
            }
        }
        // from the middle of the first pixel to the middle of the last
        let (pw, ph) = (self.picture.width as f32, self.picture.height as f32);
        [(x as f32 + 0.5) / pw, (y as f32 + 0.5) / ph, ((x + w) as f32 - 0.5) / pw, ((y + h) as f32 - 0.5) / ph]
    }

    /// The uvs of the cell that goes from the first to the second colour across, and from dark to pale down.
    pub fn pair(&mut self, pair: [Colour; 2]) -> [f32; 4] {
        let [a, b] = pair.map(|x| x.bytes());
        let key = a.iter().chain(&b).fold(1u64, |key, x| key << 8 | *x as u64);
        if let Some(cell) = self.cells.get(&key) {
            return *cell;
        }
        let Some(at) = self.room(CELL.0, CELL.1) else {
            let far = |x: &[Colour; 2]| -> f32 {
                (0..2)
                    .flat_map(|i| (0..3).map(move |k| (i, k)))
                    .map(|(i, k)| (x[i].rgb[k] - pair[i].rgb[k]).abs())
                    .sum()
            };
            return self
                .pairs
                .iter()
                .min_by(|x, y| far(&x.0).total_cmp(&far(&y.0)))
                .map_or([0.0; 4], |x| x.1);
        };
        let cell = self.paint(at, CELL, |u, v| {
            pair[0]
                .mix(pair[1], u)
                .shade(SHADES.0 + (SHADES.1 - SHADES.0) * v)
                .bytes()
        });
        self.cells.insert(key, cell);
        self.pairs.push((pair, cell));
        cell
    }

    /// The uvs of `picture` made at most 64 pixels a side, its colours put through `change`. `key` names both.
    pub fn picture(&mut self, key: u64, picture: &Picture, change: impl Fn(Colour) -> Colour) -> [f32; 4] {
        // clear of the pairs' keys, which are under 1 << 49
        let key = key | 1 << 63;
        if let Some(cell) = self.cells.get(&key) {
            return *cell;
        }
        let (w, h) = (picture.width.clamp(1, 64), picture.height.clamp(1, 64));
        let at = |u: f32, v: f32| {
            let [r, g, b, _] = picture.sample([u, v]);
            change(Colour::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0))
        };
        let cell = match self.room(w, h) {
            Some(room) => self.paint(room, (w, h), |u, v| at(u, v).bytes()),
            None => {
                // its middle colour alone, half way up the shades of a pair's cell
                let middle = at(0.5, 0.5);
                let [l, t, _, b] = self.pair([middle, middle]);
                let plain = t + (b - t) * (1.0 - SHADES.0) / (SHADES.1 - SHADES.0);
                [l, plain, l, plain]
            }
        };
        self.cells.insert(key, cell);
        cell
    }
}
