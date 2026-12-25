use crate::Standing;
use crate::maths::length;
use std::collections::HashMap;

// the things of one spacing, by the bucket they stand in
struct Grid {
    spacing: f32,
    bucket: f32,
    all: Vec<usize>,
    buckets: HashMap<(i32, i32), Vec<usize>>,
}

/// Who stands where, for quick spacing checks. One grid for each spacing, so a few large things do not slow down many small.
pub struct Taken {
    grids: Vec<Grid>,
    square: f32,
}

impl Taken {
    pub fn new(square: f32) -> Taken {
        Taken { grids: vec![], square }
    }

    pub fn add(&mut self, standing: &[Standing], index: usize) {
        let new = &standing[index];
        let at = match self.grids.iter().position(|x| x.spacing == new.spacing) {
            Some(i) => i,
            None => {
                self.grids.push(Grid {
                    spacing: new.spacing,
                    bucket: new.spacing.max(self.square),
                    all: vec![],
                    buckets: HashMap::new(),
                });
                self.grids.len() - 1
            }
        };
        let grid = &mut self.grids[at];
        grid.all.push(index);
        let key = new.at.map(|x| (x / grid.bucket).floor() as i32);
        grid.buckets
            .entry((key[0], key[1]))
            .or_default()
            .push(index);
    }

    /// The thing that is most in the way of one with `spacing` at `at`, other than `except`: which, how far and how far
    /// it should be.
    pub fn crowded(&self, standing: &[Standing], at: [f32; 2], spacing: f32, except: Option<usize>) -> Option<(usize, f32, f32)> {
        let mut worst: Option<(usize, f32, f32)> = None;
        for grid in &self.grids {
            let wanted = (spacing + grid.spacing) / 2.0;
            let mut look = |list: &[usize]| {
                for &i in list.iter().filter(|x| Some(**x) != except) {
                    let other = &standing[i];
                    let d = length(other.at[0] - at[0], other.at[1] - at[1]);
                    if d < wanted && worst.is_none_or(|w| wanted - d > w.2 - w.1) {
                        worst = Some((i, d, wanted));
                    }
                }
            };
            let range = |x: f32| ((x - wanted) / grid.bucket).floor() as i32..=((x + wanted) / grid.bucket).floor() as i32;
            let (across, along) = (range(at[0]), range(at[1]));
            let buckets = (across.end().abs_diff(*across.start()) as u64 + 1) * (along.end().abs_diff(*along.start()) as u64 + 1);
            if buckets > grid.all.len() as u64 {
                look(&grid.all);
                continue;
            }
            for v in along {
                for u in across.clone() {
                    if let Some(list) = grid.buckets.get(&(u, v)) {
                        look(list);
                    }
                }
            }
        }
        worst
    }
}
