use crate::maths::{length, lerp};
use crate::space::{read_space, write_space};
use crate::{Fix, Shape};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Where things may go and what is already there: a flat grid of squares, seen from above or as a 2D game's screen. Every
/// name in it is the game's. Lists of squares go row by row: `index = v * width + u`.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    /// Squares across, along x.
    pub width: usize,
    /// Squares along z.
    pub depth: usize,
    /// How long a square's side is, in the game's own units. Every distance is in those.
    pub square: f32,
    /// Where the corner of the first square is.
    pub origin: [f32; 2],
    /// Whether things may go on each square.
    pub open: Vec<bool>,
    /// The height of each square's middle; none is flat.
    pub height: Option<Vec<f32>>,
    /// The squares that have each tag.
    pub tags: BTreeMap<String, Vec<bool>>,
    pub shapes: Vec<Shape>,
    /// Maps the game worked out itself, from 0 to 1 a square, for `game` maps of the same id.
    pub maps: BTreeMap<String, Vec<f32>>,
}

impl Space {
    /// The most squares a space may have; a larger one is cut.
    pub const MOST_SQUARES: usize = 4_000_000;

    /// An open, flat space with nothing in it.
    pub fn new(width: usize, depth: usize, square: f32) -> Space {
        Space {
            width,
            depth,
            square,
            origin: [0.0; 2],
            open: vec![true; width.saturating_mul(depth).min(Space::MOST_SQUARES)],
            height: None,
            tags: BTreeMap::new(),
            shapes: vec![],
            maps: BTreeMap::new(),
        }
    }

    /// Reads a `.space` file. Never fails: what cannot be read is left out or put right, and listed.
    pub fn read(text: &str) -> (Space, Vec<Fix>) {
        read_space::read(text)
    }

    /// The space as a `.space` file, which reads back the same.
    pub fn write(&self) -> String {
        write_space::write(self)
    }

    pub fn squares(&self) -> usize {
        self.width * self.depth
    }

    pub fn shape(&self, name: &str) -> Option<&Shape> {
        self.shapes.iter().find(|x| x.name == name)
    }

    /// Adds `shape`, or its points, lines and areas to the one of that name.
    pub fn add_shape(&mut self, shape: Shape) {
        match self.shapes.iter_mut().find(|x| x.name == shape.name) {
            Some(x) => {
                x.points.extend(shape.points);
                x.lines.extend(shape.lines);
                x.areas.extend(shape.areas);
            }
            None => self.shapes.push(shape),
        }
    }

    /// Gives `tag` to every square whose middle `on` picks.
    pub fn tag_where(&mut self, tag: &str, on: impl Fn([f32; 2]) -> bool) {
        let squares: Vec<bool> = (0..self.squares()).map(|i| on(self.centre(i))).collect();
        self.tags.insert(tag.to_string(), squares);
    }

    /// The middle of a square.
    pub fn centre(&self, index: usize) -> [f32; 2] {
        let (u, v) = (index % self.width, index / self.width);
        [self.origin[0] + (u as f32 + 0.5) * self.square, self.origin[1] + (v as f32 + 0.5) * self.square]
    }

    /// The square `at` is in, or none outside the space.
    pub fn square_at(&self, at: [f32; 2]) -> Option<usize> {
        let u = ((at[0] - self.origin[0]) / self.square).floor();
        let v = ((at[1] - self.origin[1]) / self.square).floor();
        (u >= 0.0 && v >= 0.0 && u < self.width as f32 && v < self.depth as f32).then(|| v as usize * self.width + u as usize)
    }

    pub fn is_open(&self, index: usize) -> bool {
        self.open.get(index).copied().unwrap_or(false)
    }

    pub fn has_tag(&self, index: usize, tag: &str) -> bool {
        self.tags
            .get(tag)
            .and_then(|x| x.get(index))
            .copied()
            .unwrap_or(false)
    }

    /// The height at `at`, smooth between the squares' middles.
    pub fn height_at(&self, at: [f32; 2]) -> f32 {
        let Some(height) = self.height.as_ref().filter(|x| !x.is_empty()) else { return 0.0 };
        let axis = |i: usize, count: usize| {
            let x = ((at[i] - self.origin[i]) / self.square - 0.5).clamp(0.0, (count - 1) as f32);
            let low = x.floor() as usize;
            (low, (low + 1).min(count - 1), x - low as f32)
        };
        let ((u0, u1, s), (v0, v1, t)) = (axis(0, self.width), axis(1, self.depth));
        let get = |u: usize, v: usize| height[v * self.width + u];
        lerp(lerp(get(u0, v0), get(u1, v0), s), lerp(get(u0, v1), get(u1, v1), s), t)
    }

    /// The value at `at` of a map of this space, smooth between the squares' middles.
    #[inline]
    pub fn sample(&self, map: &[f32], at: [f32; 2]) -> f32 {
        if self.squares() == 0 {
            return 0.0;
        }
        let axis = |i: usize, count: usize| {
            let x = ((at[i] - self.origin[i]) / self.square - 0.5).clamp(0.0, (count - 1) as f32);
            let low = x as usize;
            (low, (low + 1).min(count - 1), x - low as f32)
        };
        let ((u0, u1, s), (v0, v1, t)) = (axis(0, self.width), axis(1, self.depth));
        let get = |u: usize, v: usize| map.get(v * self.width + u).copied().unwrap_or(0.0);
        let row = |v: usize| get(u0, v) + (get(u1, v) - get(u0, v)) * s;
        row(v0) + (row(v1) - row(v0)) * t
    }

    /// How much the height rises for each unit along x and z.
    pub fn rise(&self, index: usize) -> [f32; 2] {
        let Some(height) = &self.height else { return [0.0; 2] };
        let (u, v) = (index % self.width, index / self.width);
        let (u0, u1) = (u.saturating_sub(1), (u + 1).min(self.width - 1));
        let (v0, v1) = (v.saturating_sub(1), (v + 1).min(self.depth - 1));
        let along = |a: usize, b: usize, steps: usize| if steps == 0 { 0.0 } else { (height[b] - height[a]) / (steps as f32 * self.square) };
        [along(v * self.width + u0, v * self.width + u1, u1 - u0), along(v0 * self.width + u, v1 * self.width + u, v1 - v0)]
    }

    /// The space as the rules can use it, and what had to be put right for that.
    pub fn checked(&self) -> (Cow<'_, Space>, Vec<Fix>) {
        let mut out = Cow::Borrowed(self);
        let mut fixes = vec![];
        if !(self.square.is_finite() && self.square > 0.0) {
            fixes.push(Fix::new("square", format!("{} is not a size; made 1", self.square)));
            out.to_mut().square = 1.0;
        }
        if !self.origin.iter().all(|x| x.is_finite()) {
            fixes.push(Fix::new("origin", "is not two numbers; made 0, 0"));
            out.to_mut().origin = [0.0; 2];
        }
        if self.width == 0 || self.depth == 0 {
            if self.width != 0 || self.depth != 0 {
                fixes.push(Fix::new("", "the space has no squares"));
            }
            let empty = out.to_mut();
            (empty.width, empty.depth) = (0, 0);
        } else if self.width.saturating_mul(self.depth) > Space::MOST_SQUARES {
            let space = out.to_mut();
            space.width = space.width.min(Space::MOST_SQUARES);
            space.depth = (Space::MOST_SQUARES / space.width).max(1).min(space.depth);
            fixes.push(Fix::new("", format!("more than {} squares; cut to {} by {}", Space::MOST_SQUARES, space.width, space.depth)));
            // rows would no longer line up with the lists
            if space.width != self.width {
                space.open = vec![true; space.squares()];
                space.height = None;
                space.tags.clear();
                space.maps.clear();
            }
        }
        let count = out.squares();
        if out.open.len() != count {
            fixes.push(Fix::new("open", format!("has {} squares and not {count}; those missing are closed", out.open.len())));
            out.to_mut().open.resize(count, false);
        }
        if out
            .height
            .as_ref()
            .is_some_and(|x| x.len() != count || x.iter().any(|x| !x.is_finite()))
        {
            fixes.push(Fix::new("height", "does not give every square a number; those are made 0"));
            fit(out.to_mut().height.get_or_insert_default(), count, |x| if x.is_finite() { x } else { 0.0 });
        }
        for (name, squares) in &self.tags {
            if out.tags.contains_key(name) && squares.len() != count {
                fixes.push(Fix::new(&format!("tags/{name}"), format!("has {} squares and not {count}; those missing are without it", squares.len())));
                if let Some(x) = out.to_mut().tags.get_mut(name) {
                    x.resize(count, false);
                }
            }
        }
        for (name, values) in &self.maps {
            if out.maps.contains_key(name) && (values.len() != count || values.iter().any(|x| !(0.0..=1.0).contains(x))) {
                fixes.push(Fix::new(&format!("maps/{name}"), "does not give every square a number from 0 to 1; those are cut to it"));
                if let Some(x) = out.to_mut().maps.get_mut(name) {
                    fit(x, count, |x| if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) });
                }
            }
        }
        if !self.shapes.iter().all(is_sound) {
            fixes.push(Fix::new("shapes", "points that are not numbers, lines of fewer than 2 corners and areas of fewer than 3 were left out"));
            for shape in &mut out.to_mut().shapes {
                shape.points.retain(|p| p.iter().all(|x| x.is_finite()));
                shape.points.iter_mut().for_each(|p| p[2] = p[2].max(0.0));
                shape.lines.retain(|x| x.len() >= 2 && finite(x));
                shape.areas.retain(|x| x.len() >= 3 && finite(x));
            }
        }
        (out, fixes)
    }

    /// The space with more or fewer squares across and along, keeping what is on those that stay. New ones are open and flat.
    pub fn resized(&self, width: usize, depth: usize) -> Space {
        let (old, _) = self.checked();
        let mut out = Space {
            shapes: old.shapes.clone(),
            origin: old.origin,
            ..Space::new(width.max(1), depth.max(1), old.square)
        };
        let from = |i: usize| {
            let (u, v) = (i % out.width, i / out.width);
            (u < old.width && v < old.depth).then(|| v * old.width + u)
        };
        let squares = 0..out.open.len();
        let marks = |list: &[bool], new: bool| -> Vec<bool> {
            squares
                .clone()
                .map(|i| from(i).map_or(new, |x| list[x]))
                .collect()
        };
        let values = |list: &[f32]| -> Vec<f32> {
            squares
                .clone()
                .map(|i| from(i).map_or(0.0, |x| list[x]))
                .collect()
        };
        let open = marks(&old.open, true);
        let height = old.height.as_ref().map(|x| values(x));
        let tags = old
            .tags
            .iter()
            .map(|(n, x)| (n.clone(), marks(x, false)))
            .collect();
        let maps = old
            .maps
            .iter()
            .map(|(n, x)| (n.clone(), values(x)))
            .collect();
        (out.open, out.height, out.tags, out.maps) = (open, height, tags, maps);
        out
    }

    /// The whole space from corner to corner.
    pub fn size(&self) -> [f32; 2] {
        [self.width as f32 * self.square, self.depth as f32 * self.square]
    }

    /// The length of the space's diagonal.
    pub fn across(&self) -> f32 {
        length(self.size()[0], self.size()[1])
    }
}

fn fit(list: &mut Vec<f32>, count: usize, put_right: impl Fn(f32) -> f32) {
    list.resize(count, 0.0);
    list.iter_mut().for_each(|x| *x = put_right(*x));
}

fn finite(corners: &[[f32; 2]]) -> bool {
    corners.iter().flatten().all(|x| x.is_finite())
}

fn is_sound(shape: &Shape) -> bool {
    shape
        .points
        .iter()
        .all(|p| p.iter().all(|x| x.is_finite()) && p[2] >= 0.0)
        && shape.lines.iter().all(|x| x.len() >= 2 && finite(x))
        && shape.areas.iter().all(|x| x.len() >= 3 && finite(x))
}
