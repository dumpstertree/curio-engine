//! Building a pile: settling its pieces, then a mesh for each detail level.
use crate::build::level_maker::LevelMaker;
use crate::settle::seat::Seat;
use crate::settle::settler::Settler;
use crate::{Built, BuiltLevel, Fix, Hold, Level, Palette, PileFile, PileOptions, PlacedPiece, Setting, ShapeType};
use design_core::maths::{V3, mul, sub};
use design_core::rng::Rng;
use std::time::Instant;

/// Builds the pile `options` picks from `pile`, with a picture of its own. The same arguments always give the same pile.
pub fn build(pile: &PileFile, options: &PileOptions) -> Built {
    let mut palette = own_palette(pile);
    let mut built = build_with(pile, options, &mut palette);
    built.picture = palette.picture;
    built
}

/// Builds a pile coloured from `palette`, which many piles can share: their meshes can then be merged into one.
pub fn build_with(pile: &PileFile, options: &PileOptions, palette: &mut Palette) -> Built {
    run(pile, options, palette, None)
}

/// One of the pile's piece number `index` by itself: standing on the ground, unturned, of its plain size and unbroken.
pub fn build_alone(pile: &PileFile, index: usize, options: &PileOptions) -> Built {
    let mut palette = own_palette(pile);
    let mut built = run(pile, options, &mut palette, Some(index));
    built.picture = palette.picture;
    built
}

// large only where a model's own pictures go in it
fn own_palette(pile: &PileFile) -> Palette {
    if pile.pieces.iter().any(|x| x.shape == ShapeType::Model) { Palette::new(512, 512) } else { Palette::new(128, 128) }
}

fn run(pile: &PileFile, options: &PileOptions, palette: &mut Palette, alone: Option<usize>) -> Built {
    let start = Instant::now();
    let mut fixes = vec![];
    let around = sane(options, &mut fixes);
    let scale = pile.value("scale");
    let scale = match options.scale {
        Some(x) if x.is_finite() => x.clamp(0.001, 1000.0),
        Some(_) => 1.0,
        None if alone.is_some() => 1.0,
        None => scale.varied(Rng::new(&[options.seed, 0x5ca1e]).signed(), false),
    };
    for name in pile.model_names() {
        if options.models.iter().all(|x| x.0 != name || x.1.is_empty()) {
            fixes.push(Fix::new("models", format!("`{name}` could not be read; a plain block stands in where no other model can")));
        }
    }
    let mut settler = Settler::new(pile, &around.surroundings, &around.models, options.seed, scale.max(0.001));
    match alone {
        Some(index) => settler.stand_alone(index),
        None => settler.settle(),
    }
    let tint = options.tint.or(match pile.get("tint") {
        Setting::Colour(Some(x)) => Some((x, pile.number("tint_amount"))),
        _ => None,
    });
    let mut maker = LevelMaker::new(&settler, palette, tint.filter(|x| x.1 > 0.0));
    let plain = Level { from: 0.0, keep: 1.0, detail: 1.0, casts_shadows: true };
    let first = pile.levels.first().unwrap_or(&plain);
    let levels = if options.quick || pile.levels.is_empty() { std::slice::from_ref(first) } else { pile.levels.as_slice() };
    let mut made: Vec<BuiltLevel> = vec![];
    for (n, level) in levels.iter().enumerate() {
        let mut kept = kept(&settler.seats, level.keep);
        let mut detail = level.detail;
        let mut next = maker.level(level, &kept, detail);
        // the next level is always cheaper: cut its shapes coarser, then leave out more
        while n > 0 && next.mesh.triangles() >= made[n - 1].mesh.triangles() && (detail > 0.05 || kept.len() > 1) {
            if detail > 0.05 {
                detail *= 0.5;
            } else {
                kept = self::kept(&settler.seats, (kept.len() - 1) as f32 / settler.seats.len() as f32 - 1e-4);
                if kept.len() >= next.pieces {
                    break;
                }
            }
            next = maker.level(level, &kept, detail);
        }
        made.push(next);
    }
    let (low, high) = made
        .first()
        .map(|x| {
            x.mesh
                .vertices
                .iter()
                .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), v| ([0, 1, 2].map(|i| lo[i].min(v.position[i])), [0, 1, 2].map(|i| hi[i].max(v.position[i]))))
        })
        .filter(|x| x.0[0] <= x.1[0])
        .unwrap_or_default();
    // its foot is the ground, however deep its pieces sink
    let low = [low[0], low[1].max(around.surroundings.ground_height.min(high[1])), low[2]];
    Built {
        placed: settler.seats.iter().map(|x| placed(x, pile)).collect(),
        left_out: settler.left_out.clone(),
        levels: made,
        low,
        high,
        scale: settler.scale,
        fixes,
        seconds: start.elapsed().as_secs_f32(),
        ..Default::default()
    }
}

// the options without numbers that nothing can be built with
fn sane(options: &PileOptions, fixes: &mut Vec<Fix>) -> PileOptions {
    let mut out = options.clone();
    let around = &mut out.surroundings;
    let real = |p: &V3| p.iter().all(|x| x.is_finite());
    if around
        .bounds
        .is_some_and(|(lo, hi)| !real(&lo) || !real(&hi) || (0..3).any(|i| lo[i] >= hi[i]))
    {
        fixes.push(Fix::new("bounds", "is not a box; left out"));
        around.bounds = None;
    }
    let walls = around.walls.len();
    around
        .walls
        .retain(|w| real(&w.origin) && real(&w.u) && real(&w.v) && w.size().iter().all(|x| *x > 1e-4));
    let things = around.avoid.len();
    around.avoid.retain(|x| real(&x.centre) && real(&x.half));
    if walls != around.walls.len() || things != around.avoid.len() {
        fixes.push(Fix::new("surroundings", "a wall or thing with no size was left out"));
    }
    if !around.ground_height.is_finite() || !around.ground_slope.iter().all(|x| x.is_finite()) {
        fixes.push(Fix::new("ground", "is not a number; made level"));
        around.ground_height = 0.0;
        around.ground_slope = [0.0; 2];
    }
    out
}

fn placed(seat: &Seat, pile: &PileFile) -> PlacedPiece {
    let scale = seat.solid.scale;
    let axes = [0, 1, 2].map(|i| mul(seat.axes[i], seat.size * scale[i]));
    let origin = seat.place([0, 1, 2].map(|i| -seat.solid.offset[i] * scale[i]));
    PlacedPiece {
        id: pile.pieces[seat.piece].id.clone(),
        piece: seat.piece,
        position: origin,
        axes,
        size: seat.size,
        low: seat.low,
        high: seat.high,
        model: seat.model.clone(),
        holds: seat.holds.clone(),
        touching: seat.touching,
    }
}

// the largest `share` of the pieces, with the small ones that the outline would shrink without, or that hold up others
fn kept(seats: &[Seat], share: f32) -> Vec<usize> {
    const WAYS: [V3; 9] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.7, 0.0, 0.7], [0.7, 0.0, -0.7], [-0.7, 0.0, 0.7], [-0.7, 0.0, -0.7], [0.0, 1.0, 0.0]];
    if share >= 1.0 || seats.is_empty() {
        return (0..seats.len()).collect();
    }
    let wanted = ((share * seats.len() as f32).ceil() as usize).max(1);
    let reach = |seat: &Seat, way: &V3| -> f32 {
        (0..3)
            .map(|i| way[i] * if way[i] > 0.0 { seat.high[i] } else { seat.low[i] })
            .sum()
    };
    let far: Vec<[f32; 9]> = seats
        .iter()
        .map(|x| WAYS.each_ref().map(|way| reach(x, way)))
        .collect();
    let most = |k: usize, without: &[bool]| {
        far.iter()
            .zip(without)
            .filter(|(_, gone)| !**gone)
            .map(|(x, _)| x[k])
            .fold(f32::MIN, f32::max)
    };
    let mut gone = vec![false; seats.len()];
    let full: [f32; 9] = std::array::from_fn(|k| most(k, &gone));
    // a twentieth of its own breadth and height each way
    let slack: [f32; 9] = std::array::from_fn(|k| if k == 8 { (full[8] - seats.iter().map(|x| x.low[1]).fold(f32::MAX, f32::min)) * 0.08 } else { (full[k] + full[[1, 0, 3, 2, 7, 6, 5, 4][k]]) * 0.05 });
    let bulk = |x: &Seat| {
        let d = sub(x.high, x.low);
        d[0] * d[1] * d[2]
    };
    let mut order: Vec<usize> = (0..seats.len()).collect();
    order.sort_by(|a, b| bulk(&seats[*a]).total_cmp(&bulk(&seats[*b])).then(b.cmp(a)));
    let mut left = seats.len();
    for i in order {
        if left <= wanted {
            break;
        }
        gone[i] = true;
        let shrinks = (0..9).any(|k| far[i][k] > full[k] - slack[k] && most(k, &gone) < full[k] - slack[k]);
        let held = |x: &Seat| {
            x.holds
                .iter()
                .any(|h| !matches!(h, Hold::Piece(n) if gone[*n]))
        };
        let drops = seats
            .iter()
            .enumerate()
            .any(|(n, x)| !gone[n] && x.holds.contains(&Hold::Piece(i)) && !held(x));
        if shrinks || drops {
            gone[i] = false;
        } else {
            left -= 1;
        }
    }
    (0..seats.len()).filter(|i| !gone[*i]).collect()
}
