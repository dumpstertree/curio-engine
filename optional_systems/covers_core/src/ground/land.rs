use crate::ground::reach::Reach;
use crate::{Fix, Ground};
use design_core::maths::{UP, V3, norm};
use placement_core::{Filler, PlacementFile, Space};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A cover's ground, its maps worked out.
#[derive(Debug, Clone)]
pub struct Land {
    pub space: Option<Space>,
    maps: BTreeMap<String, Arc<Vec<f32>>>,
}

impl Land {
    /// Works out the maps `names` has and no others. `own` holds the cover's, which come before the placement's and the
    /// space's of the same name.
    pub fn new(ground: &Ground, own: &PlacementFile, names: &[&str], seed: u64, fixes: &mut Vec<Fix>) -> Land {
        let Some(space) = &ground.space else { return Land { space: None, maps: BTreeMap::new() } };
        let (space, wrong) = space.checked();
        fixes.extend(wrong.into_iter().map(|x| Fix::new(&x.at, x.what)));
        let mut maps: BTreeMap<String, Arc<Vec<f32>>> = space
            .maps
            .iter()
            .filter(|x| names.contains(&x.0.as_str()))
            .map(|(name, x)| (name.clone(), Arc::new(x.clone())))
            .collect();
        let placed = ground.placed.as_deref();
        let mut filler = Filler::default();
        if let Some(file) = &ground.placement {
            maps.extend(filler.maps_over(file, &space, ground.map_seed.unwrap_or(seed), names, placed));
        }
        maps.extend(filler.maps_over(own, &space, ground.map_seed.unwrap_or(seed), names, placed));
        for (name, trace) in placed.iter().flat_map(|x| &x.traces) {
            if trace.len() == space.squares() {
                maps.entry(name.clone()).or_insert(trace.clone());
            }
        }
        Land { space: Some(space.into_owned()), maps }
    }

    pub fn map(&self, name: &str) -> Option<Arc<Vec<f32>>> {
        self.maps.get(name).cloned()
    }

    /// The map's value at `at`, smooth between the squares' middles.
    pub fn sample(&self, map: &[f32], at: [f32; 2]) -> f32 {
        let Some(space) = self.space.as_ref().filter(|x| x.squares() > 0) else { return 0.0 };
        let axis = |i: usize, count: usize| {
            let x = ((at[i] - space.origin[i]) / space.square - 0.5).clamp(0.0, (count - 1) as f32);
            let low = x as usize;
            (low, (low + 1).min(count - 1), x - low as f32)
        };
        let ((u0, u1, s), (v0, v1, t)) = (axis(0, space.width), axis(1, space.depth));
        let get = |u: usize, v: usize| map.get(v * space.width + u).copied().unwrap_or(0.0);
        let row = |v: usize| get(u0, v) + (get(u1, v) - get(u0, v)) * s;
        row(v0) + (row(v1) - row(v0)) * t
    }

    pub fn height(&self, at: [f32; 2]) -> f32 {
        self.space.as_ref().map_or(0.0, |x| x.height_at(at))
    }

    /// The way the ground faces.
    pub fn normal(&self, at: [f32; 2]) -> V3 {
        let Some(space) = self.space.as_ref().filter(|x| x.height.is_some()) else { return UP };
        let e = space.square * 0.5;
        let rise = |dx: f32, dz: f32| (space.height_at([at[0] + dx, at[1] + dz]) - space.height_at([at[0] - dx, at[1] - dz])) / (e * 2.0);
        norm([-rise(e, 0.0), 1.0, -rise(0.0, e)])
    }

    /// How far inside the open ground `at` is, up to `most`; 0 where it is closed or outside.
    pub fn inside(&self, at: [f32; 2], most: f32, closed: &Reach) -> f32 {
        let Some(space) = &self.space else { return most };
        let Some(here) = space.square_at(at) else { return 0.0 };
        if !space.is_open(here) {
            return 0.0;
        }
        if !closed.has(here) {
            return most;
        }
        let [w, d] = space.size();
        let p = [at[0] - space.origin[0], at[1] - space.origin[1]];
        let mut nearest = most.min(p[0]).min(p[1]).min(w - p[0]).min(d - p[1]);
        let r = (most / space.square).ceil() as i64;
        let (u, v) = ((here % space.width) as i64, (here / space.width) as i64);
        for j in (v - r).max(0)..=(v + r).min(space.depth as i64 - 1) {
            for i in (u - r).max(0)..=(u + r).min(space.width as i64 - 1) {
                if space.is_open(j as usize * space.width + i as usize) {
                    continue;
                }
                let gap = |x: f32, k: i64| {
                    (k as f32 * space.square - x)
                        .max(x - (k + 1) as f32 * space.square)
                        .max(0.0)
                };
                let (dx, dz) = (gap(p[0], i), gap(p[1], j));
                nearest = nearest.min((dx * dx + dz * dz).sqrt());
            }
        }
        nearest.max(0.0)
    }
}
