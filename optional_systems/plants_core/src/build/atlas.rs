use crate::Picture;

const WIDTH: u32 = 512;
const MAX_HEIGHT: u32 = 2048;

/// The plant's own picture, cut into cells: one for each bark colour, leaf, cluster picture and petal it uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub picture: Picture,
    // key, kind, a colour to find the nearest by when full, and the cell's uvs
    cells: Vec<(u64, u32, [f32; 3], [f32; 4])>,
    shelf: (u32, u32, u32),
    pub full: bool,
}

impl Default for Atlas {
    fn default() -> Atlas {
        Atlas {
            picture: Picture::new(WIDTH, 64),
            cells: vec![],
            shelf: (0, 0, 0),
            full: false,
        }
    }
}

impl Atlas {
    /// The uvs (left, top, right, bottom) of the cell `key`, painted by `paint` into a `w` by `h` square the first time.
    pub fn cell(&mut self, key: u64, kind: u32, hint: [f32; 3], w: u32, h: u32, paint: impl FnOnce(&mut Picture, u32, u32, u32, u32)) -> [f32; 4] {
        if let Some(cell) = self.cells.iter().find(|x| x.0 == key) {
            return cell.3;
        }
        let (w, h) = (w.clamp(2, WIDTH - 2), h.clamp(2, 512));
        let (pw, ph) = (w + 2, h + 2);
        let (mut x, mut y, mut row) = self.shelf;
        if x + pw > WIDTH {
            (x, y, row) = (0, y + row, 0);
        }
        if y + ph > MAX_HEIGHT {
            self.full = true;
            let nearest = self
                .cells
                .iter()
                .filter(|c| c.1 == kind)
                .min_by(|a, b| distance(a.2, hint).total_cmp(&distance(b.2, hint)));
            return nearest.map_or([0.0, 0.0, 1.0 / WIDTH as f32, 1.0 / 64.0], |c| c.3);
        }
        while self.picture.height < y + ph {
            self.picture.grow_to(self.picture.height * 2);
        }
        paint(&mut self.picture, x + 1, y + 1, w, h);
        // the border repeats the cell's edge, so filtering does not bleed in its neighbours
        for i in 0..pw {
            let cx = (x + i).clamp(x + 1, x + w);
            self.picture.set(x + i, y, self.picture.get(cx, y + 1));
            self.picture
                .set(x + i, y + h + 1, self.picture.get(cx, y + h));
        }
        for j in 0..ph {
            let cy = (y + j).clamp(y + 1, y + h);
            self.picture.set(x, y + j, self.picture.get(x + 1, cy));
            self.picture
                .set(x + w + 1, y + j, self.picture.get(x + w, cy));
        }
        self.shelf = (x + pw, y, row.max(ph));
        let uv = [(x + 1) as f32, (y + 1) as f32, (x + 1 + w) as f32, (y + 1 + h) as f32];
        let uv = [uv[0] / WIDTH as f32, uv[1], uv[2] / WIDTH as f32, uv[3]];
        self.cells.push((key, kind, hint, uv));
        uv
    }

    /// The point `x`, `y` (0 to 1) of a cell. Its v is in pixels, as the picture may still grow taller: `finish_v` makes it 0 to 1.
    pub fn uv(&self, cell: [f32; 4], x: f32, y: f32) -> [f32; 2] {
        let inset = 0.5 / WIDTH as f32;
        [cell[0] + inset + (cell[2] - cell[0] - 2.0 * inset) * x.clamp(0.0, 1.0), cell[1] + 0.5 + (cell[3] - cell[1] - 1.0) * y.clamp(0.0, 1.0)]
    }

    pub fn finish_v(&self, v: f32) -> f32 {
        v / self.picture.height as f32
    }

    pub fn cells(&self) -> usize {
        self.cells.len()
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}
