use crate::maths::{lerp, slope_degrees};
use crate::place::map_context::MapContext;
use crate::place::near::near;
use crate::place::near_options::NearOptions;
use crate::place::noise::{noise, noise_map};
use crate::place::rng::{hash, join};
use crate::{ListKind, MapType, Owner, Piece, Setting};
use std::collections::HashMap;
use std::sync::Arc;

/// Maps by what they were worked out from, so one that did not change is not worked out again.
#[derive(Default)]
pub struct MapSet {
    values: HashMap<u64, (Arc<Vec<f32>>, u64)>,
    runs: u64,
}

impl MapSet {
    /// Forgets the maps that were in none of the last few runs.
    pub fn end_run(&mut self) {
        let now = self.runs;
        self.values.retain(|_, x| x.1 + 12 > now);
        self.runs += 1;
    }

    /// Changes whenever the map's values may.
    pub fn key(&self, context: &MapContext, id: &str) -> u64 {
        self.key_in(context, id, &mut vec![])
    }

    fn key_in(&self, context: &MapContext, id: &str, within: &mut Vec<String>) -> u64 {
        let Some(map) = map(context, id, within) else { return 0 };
        let mut keys = vec![context.space_key, context.seed, hash(&format!("{map:?}"))];
        match map.owner {
            Owner::Map(MapType::Trace) => keys.push(
                context
                    .traces
                    .get(map.get("trace").text())
                    .map_or(0, |x| x.0),
            ),
            Owner::Map(MapType::Mix) => {
                within.push(id.to_string());
                keys.extend(
                    map.get("maps")
                        .names()
                        .iter()
                        .map(|x| self.key_in(context, x, within)),
                );
                within.pop();
            }
            _ => {}
        }
        join(&keys)
    }

    /// The map's value on each square; 0 everywhere when there is no such map.
    pub fn get(&mut self, context: &MapContext, id: &str) -> Arc<Vec<f32>> {
        self.get_in(context, id, &mut vec![])
    }

    fn get_in(&mut self, context: &MapContext, id: &str, within: &mut Vec<String>) -> Arc<Vec<f32>> {
        let key = self.key_in(context, id, within);
        let now = self.runs;
        if let Some(kept) = self.values.get_mut(&key).filter(|_| key != 0) {
            kept.1 = now;
            return kept.0.clone();
        }
        let Some(map) = map(context, id, within) else { return Arc::new(vec![0.0; context.space.squares()]) };
        let mut values = if map.owner == Owner::Map(MapType::Mix) {
            within.push(id.to_string());
            let parts = map
                .get("maps")
                .names()
                .iter()
                .map(|x| self.get_in(context, x, within))
                .collect();
            within.pop();
            mix(context.space.squares(), parts, map.get("how").text())
        } else {
            plain(context, map)
        };
        reshape(context, map, &mut values);
        let values = Arc::new(values);
        if !(context.stopped)() {
            self.values.insert(key, (values.clone(), now));
        }
        values
    }
}

// none also for a map that is being mixed from itself
fn map<'a>(context: &MapContext<'a>, id: &str, within: &[String]) -> Option<&'a Piece> {
    context
        .file
        .find(ListKind::Maps, id)
        .filter(|_| !within.iter().any(|x| x == id))
}

fn plain(context: &MapContext, map: &Piece) -> Vec<f32> {
    let space = context.space;
    let squares = 0..space.squares();
    let Owner::Map(kind) = map.owner else { return vec![0.0; space.squares()] };
    match kind {
        MapType::Near => near(
            space,
            &NearOptions {
                shapes: space.shape(map.get("shape").text()).into_iter().collect(),
                blocked_by: map
                    .get("blocked_by")
                    .names()
                    .iter()
                    .filter_map(|x| space.shape(x))
                    .collect(),
                range: map.get("range").number(),
                around: map.get("path").text() == "around",
                add: map.get("add").toggle(),
                stopped: context.stopped,
            },
        ),
        MapType::Noise => noise_map(space, map.get("size").number(), join(&[context.seed, hash(&map.id)])),
        MapType::Tag => {
            let mut out = vec![None; space.squares()];
            for (tag, value) in map.get("values").amounts() {
                for (i, out) in out.iter_mut().enumerate() {
                    if space.has_tag(i, &tag) {
                        *out = Some(out.map_or(value, |x: f32| x.max(value)));
                    }
                }
            }
            let other = map.get("other").number();
            out.into_iter().map(|x| x.unwrap_or(other)).collect()
        }
        MapType::Height => {
            let (from, to) = (map.get("from").number(), map.get("to").number());
            let at = |h: f32| if to == from { (h >= to) as u8 as f32 } else { ((h - from) / (to - from)).clamp(0.0, 1.0) };
            squares
                .map(|i| at(space.height.as_ref().map_or(0.0, |x| x[i])))
                .collect()
        }
        MapType::Slope => {
            let steepest = map.get("steepest").number();
            squares
                .map(|i| {
                    let [x, z] = space.rise(i);
                    (slope_degrees(crate::maths::length(x, z)) / steepest).clamp(0.0, 1.0)
                })
                .collect()
        }
        MapType::Trace => context
            .traces
            .get(map.get("trace").text())
            .map_or(vec![0.0; space.squares()], |x| x.1.to_vec()),
        MapType::Game => space
            .maps
            .get(&map.id)
            .cloned()
            .unwrap_or(vec![0.0; space.squares()]),
        MapType::Mix => vec![0.0; space.squares()],
    }
}

fn mix(squares: usize, parts: Vec<Arc<Vec<f32>>>, how: &str) -> Vec<f32> {
    let Some(first) = parts.first() else { return vec![0.0; squares] };
    let mut out = first.to_vec();
    for part in &parts[1..] {
        for (out, x) in out.iter_mut().zip(part.iter()) {
            *out = match how {
                "highest" => out.max(*x),
                "sum" => (*out + x).min(1.0),
                "product" => *out * x,
                _ => out.min(*x),
            };
        }
    }
    out
}

fn reshape(context: &MapContext, map: &Piece, values: &mut [f32]) {
    let (stir, out) = (map.get("stir").number(), map.get("out").span());
    let curve = match map.get("curve") {
        Setting::Curve(x) => x,
        _ => Default::default(),
    };
    if stir == 0.0 && curve.points.is_empty() && out == [0.0, 1.0] {
        return;
    }
    // a few squares across, whatever their size
    let size = context.space.square * 4.0;
    let seed = join(&[context.seed, hash(&map.id), hash("stir")]);
    for (i, x) in values.iter_mut().enumerate() {
        if stir > 0.0 {
            let [cx, cz] = context.space.centre(i);
            *x = (*x + stir * (noise(cx / size, cz / size, seed) * 2.0 - 1.0)).clamp(0.0, 1.0);
        }
        *x = lerp(out[0], out[1], curve.at(*x));
    }
}
