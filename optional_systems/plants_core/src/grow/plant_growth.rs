use crate::build::foliage;
use crate::grow::maths::{V3, add, mul};
use crate::{Builder, Fix, GrowOptions, Grower, Grown, GrownLevel, LayerType, Level, PlantFile, Setting};
use std::time::Instant;

/// Grows the plant `options` picks from a design: the same file, seed and surroundings always give the same plant.
pub fn grow(plant: &PlantFile, options: &GrowOptions) -> Grown {
    let started = Instant::now();
    let grower = Grower::new(plant, options);
    let layers = grower.layers.clone();
    let (moss, health, seed) = (grower.moss, grower.health, grower.seed);
    let pairs = match plant.get("leaf.colours") {
        Setting::Pairs(x) => x.len().max(1),
        _ => 1,
    };
    let leaf_pairs = (0..pairs as u64).map(|i| grower.leaf_colours(i)).collect();
    let bounds = options.surroundings.bounds;
    let (skeleton, mut fixes, scale, _) = grower.grow();
    let mut builder = Builder::new(plant, &layers, &skeleton, &options.pictures, leaf_pairs, seed, moss, health);
    let mut levels: Vec<GrownLevel> = vec![];
    // a plant made in code may have no levels
    let usual = Level::defaults();
    let wanted = if plant.levels.is_empty() { &usual[..] } else { &plant.levels[..] };
    let wanted = if options.quick { &wanted[..1] } else { wanted };
    for level in wanted {
        levels.push(builder.level(level, scale));
    }
    if let (Setting::Maybe(Some(from)), false, Some(full)) = (plant.get("flat_from"), options.quick, levels.first()) {
        let flat = builder.flat(full, from);
        levels.push(flat);
    }
    if builder.atlas.full {
        fixes.push(Fix::new("", "the plant uses more colours than its picture holds; some leaves share the nearest colour"));
    }
    let mut points = skeleton.points.clone();
    let mut models = skeleton.models.clone();
    let scaled = |p: V3| mul(p, scale);
    for level in &mut levels {
        for v in level
            .bark
            .vertices
            .iter_mut()
            .chain(level.leaves.vertices.iter_mut())
        {
            v.position = scaled(v.position);
            v.wind[2] = (v.wind[2] * scale).min(1.0);
            v.uv[1] = builder.atlas.finish_v(v.uv[1]);
        }
    }
    for p in &mut points {
        p.position = scaled(p.position);
    }
    for m in &mut models {
        m.position = scaled(m.position);
        m.axes = m.axes.map(scaled);
    }
    in_front(&mut levels, &options.surroundings.surfaces);
    if let Some((lo, hi)) = bounds {
        fit(&mut levels, &mut points, &mut models, lo, hi, &mut fixes);
    }
    if let Some(clear) = options.surroundings.clear_below {
        // a stem's side or a leaf's edge may still dip under it
        let free: Vec<bool> = plant
            .all_layers()
            .iter()
            .map(|(x, depth)| *depth == 0 || x.kind == LayerType::Root)
            .collect();
        for level in levels.iter_mut().filter(|x| !x.flat) {
            for v in level
                .bark
                .vertices
                .iter_mut()
                .chain(level.leaves.vertices.iter_mut())
            {
                if !free[v.layer as usize] {
                    v.position[1] = v.position[1].max(clear);
                }
            }
        }
    }
    let full = levels.first();
    let all = || {
        full.into_iter()
            .flat_map(|l| l.bark.vertices.iter().chain(&l.leaves.vertices))
    };
    let leaves = || full.into_iter().flat_map(|l| l.leaves.vertices.iter());
    let height = all().map(|v| v.position[1]).fold(0.0f32, f32::max);
    let crown_radius = leaves()
        .chain(all().filter(|_| full.is_some_and(|l| l.leaves.vertices.is_empty())))
        .map(|v| v.position[0].hypot(v.position[2]))
        .fold(0.0f32, f32::max);
    let crown_base = leaves().map(|v| v.position[1]).fold(f32::MAX, f32::min);
    let trunk_radius = skeleton
        .stems
        .iter()
        .filter(|s| s.depth == 0)
        .map(|s| s.base_radius() * scale)
        .fold(0.0f32, f32::max);
    if let Some(full) = full {
        let budget = plant.number("max_triangles") as usize;
        if full.stats.triangles > budget {
            fixes.push(Fix::new("max_triangles", format!("the full plant has {} triangles, over its budget of {budget}", full.stats.triangles)));
        }
    }
    Grown {
        levels,
        picture: builder.atlas.picture.clone(),
        trunk_radius,
        crown_radius,
        height,
        crown_base: if crown_base == f32::MAX { height } else { crown_base },
        points,
        models,
        fixes,
        layers: layers.iter().map(|x| x.id.clone()).collect(),
        foliage: layers
            .iter()
            .map(|x| foliage::leaves(plant, x, scale))
            .collect(),
        bark: foliage::bark(plant),
        level_fade: plant.number("level_fade"),
        seconds: started.elapsed().as_secs_f32(),
    }
}

/// Whatever ended up just behind a wall, floor or ceiling, as a stem's side at a corner, is moved out in front of it.
fn in_front(levels: &mut [GrownLevel], surfaces: &[crate::Surface]) {
    for level in levels {
        for v in level
            .bark
            .vertices
            .iter_mut()
            .chain(level.leaves.vertices.iter_mut())
        {
            for s in surfaces {
                let out = s.coords(v.position)[2];
                if out < 0.0 && out > -0.5 && s.covers(v.position) {
                    v.position = add(v.position, mul(s.normal(), 1e-3 - out));
                }
            }
        }
    }
}

/// A plant that would leave its box is grown smaller about its root, then anything still out is pulled in.
fn fit(levels: &mut [GrownLevel], points: &mut [crate::MarkedPoint], models: &mut [crate::ModelPlacement], lo: V3, hi: V3, fixes: &mut Vec<Fix>) {
    let mut factor = 1.0f32;
    let vertices = levels
        .iter()
        .flat_map(|l| l.bark.vertices.iter().chain(&l.leaves.vertices))
        .map(|v| v.position);
    for p in vertices.chain(points.iter().map(|p| p.position)) {
        for a in 0..3 {
            if p[a] > hi[a] && hi[a] > 0.0 {
                factor = factor.min(hi[a] / p[a]);
            }
            if p[a] < lo[a] && lo[a] < 0.0 {
                factor = factor.min(lo[a] / p[a]);
            }
        }
    }
    let clamp = |p: V3| [0, 1, 2].map(|a| p[a].clamp(lo[a].min(hi[a]), hi[a].max(lo[a])));
    if factor < 0.999 {
        fixes.push(Fix::new("box", format!("the plant did not fit in its box, so it grew {:.0}% smaller", (1.0 - factor) * 100.0)));
    }
    for level in levels {
        for v in level
            .bark
            .vertices
            .iter_mut()
            .chain(level.leaves.vertices.iter_mut())
        {
            v.position = clamp(mul(v.position, factor));
            v.wind[2] *= factor;
        }
    }
    for p in points {
        p.position = clamp(mul(p.position, factor));
    }
    for m in models {
        m.position = clamp(mul(m.position, factor));
        m.axes = m.axes.map(|x| mul(x, factor));
    }
}
