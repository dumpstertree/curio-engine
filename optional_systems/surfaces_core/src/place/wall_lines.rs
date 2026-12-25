use std::collections::HashMap;

/// Where walls and columns meet the floor, found by where one is.
#[derive(Debug, Clone, Default)]
pub struct WallLines {
    reach: f32,
    // each with whether it is a wall's and not a column's
    lines: Vec<([f32; 2], [f32; 2], bool)>,
    cells: HashMap<[i32; 2], Vec<u32>>,
}

impl WallLines {
    /// Those within `reach` can be told; further is all the same.
    pub fn new(lines: Vec<([f32; 2], [f32; 2], bool)>, reach: f32) -> WallLines {
        // no finer than is worth it
        let size = reach.max(0.5);
        let mut cells: HashMap<[i32; 2], Vec<u32>> = HashMap::new();
        for (n, (a, b, _)) in lines.iter().enumerate() {
            let cell = |x: f32| (x / size).floor() as i32;
            let (lo, hi) = ([0, 1].map(|i| cell(a[i].min(b[i]) - reach)), [0, 1].map(|i| cell(a[i].max(b[i]) + reach)));
            for z in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    // a long slanting one passes few of the cells of its box
                    let middle = [(x as f32 + 0.5) * size, (z as f32 + 0.5) * size];
                    if distance(*a, *b, middle) <= reach + size * 0.75 {
                        cells.entry([x, z]).or_default().push(n as u32);
                    }
                }
            }
        }
        WallLines { reach: size, lines, cells }
    }

    /// How far the nearest wall is, and the nearest of walls and columns; endless out of reach.
    pub fn nearest(&self, at: [f32; 2]) -> [f32; 2] {
        let mut out = [f32::INFINITY; 2];
        if self.lines.is_empty() {
            return out;
        }
        for n in self
            .cells
            .get(&at.map(|x| (x / self.reach).floor() as i32))
            .into_iter()
            .flatten()
        {
            let (a, b, is_wall) = self.lines[*n as usize];
            let far = distance(a, b, at);
            out[1] = out[1].min(far);
            if is_wall {
                out[0] = out[0].min(far);
            }
        }
        out
    }
}

fn distance(a: [f32; 2], b: [f32; 2], at: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l <= 0.0 { 0.0 } else { (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) };
    (at[0] - a[0] - d[0] * t).hypot(at[1] - a[1] - d[1] * t)
}
