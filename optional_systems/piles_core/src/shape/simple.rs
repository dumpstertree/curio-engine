//! The made shapes: each about 1 along x, `tall` along y and `wide` along z.
use crate::PieceFile;
use crate::shape::face::{Face, NO_PART};
use crate::shape::rolls::Rolls;
use crate::shape::solid::Solid;
use design_core::maths::{V3, add, dot, len, mul, norm, sub};
use design_core::noise::noise;
use std::collections::BTreeMap;
use std::sync::OnceLock;

type Ball = (Vec<V3>, Vec<[u32; 3]>);

// an octahedron, an icosahedron, then that with each face cut in four, over and over
fn balls() -> &'static Vec<Ball> {
    static BALLS: OnceLock<Vec<Ball>> = OnceLock::new();
    BALLS.get_or_init(|| {
        let eight = (
            vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]],
            vec![[2, 4, 0], [2, 1, 4], [2, 5, 1], [2, 0, 5], [3, 0, 4], [3, 4, 1], [3, 1, 5], [3, 5, 0]],
        );
        let t = (1.0 + 5f32.sqrt()) / 2.0;
        let points = [
            [-1.0, t, 0.0],
            [1.0, t, 0.0],
            [-1.0, -t, 0.0],
            [1.0, -t, 0.0],
            [0.0, -1.0, t],
            [0.0, 1.0, t],
            [0.0, -1.0, -t],
            [0.0, 1.0, -t],
            [t, 0.0, -1.0],
            [t, 0.0, 1.0],
            [-t, 0.0, -1.0],
            [-t, 0.0, 1.0],
        ];
        let faces = vec![
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        let mut out = vec![eight, (points.map(norm).to_vec(), faces)];
        for _ in 0..3 {
            let next = finer(out.last().unwrap());
            out.push(next);
        }
        out
    })
}

fn finer((points, faces): &Ball) -> Ball {
    let mut points = points.clone();
    let mut middles: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut half = |a: u32, b: u32| {
        *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
            points.push(norm(add(points[a as usize], points[b as usize])));
            points.len() as u32 - 1
        })
    };
    let mut out = vec![];
    for &[a, b, c] in faces {
        let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
        out.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    (points, out)
}

pub fn stone(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let steps = (piece.number("detail") * detail + 1e-3) as usize;
    let (points, faces) = &balls()[if detail < 0.2 { steps } else { steps + 1 }];
    let rough = rolls.value(piece, "rough");
    let mut rng = rolls.rng("stone");
    let seed = rng.next();
    let mut lumpy: Vec<V3> = points
        .iter()
        .map(|p| {
            let big = noise(mul(*p, 1.3), seed);
            let small = noise(mul(*p, 3.7), seed ^ 0x77);
            mul(*p, 1.0 + rough * (0.55 * big + 0.3 * small))
        })
        .collect();
    let mean = lumpy.iter().map(|p| len(*p)).sum::<f32>() / lumpy.len() as f32;
    let edge: Vec<f32> = lumpy
        .iter()
        .map(|p| ((len(*p) / mean - 0.95) * 4.0).clamp(0.0, 1.0))
        .collect();
    for _ in 0..piece.number("cuts") as usize {
        let way = norm([rng.signed(), rng.signed(), rng.signed()]);
        let far = rng.range(0.55, 0.85) * mean;
        for p in &mut lumpy {
            let over = dot(*p, way) - far;
            if over > 0.0 {
                *p = sub(*p, mul(way, over));
            }
        }
    }
    let faces = faces
        .iter()
        .map(|corners| Face {
            corners: *corners,
            part: NO_PART,
            smooth: false,
            picture: None,
        })
        .collect();
    let mut solid = Solid { points: lumpy, edge, faces, ..Default::default() };
    // to exactly the size it was given, whatever the lumps and cuts took off
    let (lo, hi) = solid.bounds();
    let wanted = [1.0, rolls.value(piece, "tall"), rolls.value(piece, "wide")];
    solid.stretch([0, 1, 2].map(|i| wanted[i] / (hi[i] - lo[i]).max(1e-4)));
    solid
}

pub fn block(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let half = [0.5, rolls.value(piece, "tall") * 0.5, rolls.value(piece, "wide") * 0.5];
    let wear = rolls.value(piece, "wear");
    let broken = rolls.chance(piece, "broken");
    let mut rng = rolls.rng("block");
    let snapped = rng.range(0.1, 0.5);
    let least = half[0].min(half[1]).min(half[2]);
    let mut solid = Solid::default();
    let bevelled = wear > 0.02 && detail > 0.7;
    // each corner's three points, on its x, y and z face
    let mut corners = [[[0.0f32; 3]; 3]; 8];
    for (i, corner) in corners.iter_mut().enumerate() {
        let side = [0, 1, 2].map(|k| if i >> k & 1 == 1 { 1.0f32 } else { -1.0 });
        let mut h = half;
        let jag = rng.unit();
        if broken && side[0] > 0.0 {
            h[0] *= 1.0 - 2.0 * (snapped + 0.25 * (jag - 0.5)).clamp(0.05, 0.9);
        }
        let worn = wear * least * (0.15 + 0.65 * rng.unit());
        for (face, point) in corner.iter_mut().enumerate() {
            for k in 0..3 {
                let back = if bevelled && k != face {
                    worn
                } else if bevelled {
                    0.0
                } else {
                    worn * 0.5
                };
                point[k] = if k == 0 && side[0] > 0.0 { h[0] - back } else { side[k] * (h[k] - back) };
            }
        }
    }
    let inside = [-0.25, 0.0, 0.0];
    let sides: [[usize; 4]; 6] = [[0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]];
    for (n, side) in sides.into_iter().enumerate() {
        let ids = side.map(|c| solid.point(corners[c][n / 2], if bevelled { 0.1 } else { 0.3 }));
        solid.polygon(&ids, inside);
    }
    if bevelled {
        for i in 0..8usize {
            let ids = corners[i].map(|p| solid.point(p, 1.0));
            solid.polygon(&ids, inside);
            for k in 0..3 {
                let j = i | 1 << k;
                if j != i {
                    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
                    let ids = [corners[i][a], corners[i][b], corners[j][b], corners[j][a]].map(|p| solid.point(p, 1.0));
                    solid.polygon(&ids, inside);
                }
            }
        }
    }
    solid
}

pub fn rod(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let flat = rolls.value(piece, "flat");
    let (up, across) = (rolls.value(piece, "tall") * flat * 0.5, rolls.value(piece, "wide") * 0.5);
    let bend = rolls.value(piece, "bend").to_radians();
    let swell = rolls.value(piece, "ends");
    let broken = rolls.chance(piece, "broken");
    let mut rng = rolls.rng("rod");
    let end = if broken { 1.0 - rng.range(0.12, 0.5) } else { 1.0 };
    // where along it, and how thick there
    let mut cuts: Vec<(f32, f32)> = if swell <= 0.01 {
        vec![(0.0, 1.0), (1.0, 1.0)]
    } else if detail > 0.7 {
        let (a, b) = (1.0 + swell * 0.7, 1.0 + swell);
        vec![(0.0, a), (0.07, b), (0.19, 1.0 + swell * 0.1), (0.81, 1.0 + swell * 0.1), (0.93, b), (1.0, a)]
    } else {
        vec![(0.0, 1.0 + swell), (0.2, 1.0), (0.8, 1.0), (1.0, 1.0 + swell)]
    };
    let bends = (bend.abs().to_degrees() / 32.0 * detail.max(0.35)).ceil() as usize;
    for i in 1..bends {
        let s = i as f32 / bends as f32;
        if cuts.iter().all(|c| (c.0 - s).abs() > 0.05) {
            cuts.push((s, 1.0));
        }
    }
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    if broken {
        cuts.retain(|c| c.0 < end - 0.03);
        cuts.push((end, 1.0));
    }
    let board = flat < 0.6;
    let sides = if board { 4 } else { ((6.0 * detail).round() as usize).clamp(3, 6) };
    let mut solid = Solid::default();
    let mut rings: Vec<(Vec<u32>, V3)> = vec![];
    for (n, (s, thick)) in cuts.iter().enumerate() {
        let angle = (s - 0.5) * bend;
        let (middle, normal) = if bend.abs() < 0.02 {
            ([s - 0.5, 0.0, 0.0], [0.0, 1.0, 0.0])
        } else {
            ([angle.sin() / bend, (1.0 - angle.cos()) / bend, 0.0], [-angle.sin(), angle.cos(), 0.0])
        };
        let along = [normal[1], -normal[0], 0.0];
        let last = n + 1 == cuts.len();
        let ids = (0..sides)
            .map(|k| {
                let (y, z) = if board {
                    ([1.0, 1.0, -1.0, -1.0][k], [1.0, -1.0, -1.0, 1.0][k])
                } else {
                    let a = (k as f32 + 0.5) / sides as f32 * std::f32::consts::TAU;
                    (a.cos(), a.sin())
                };
                let jag = if broken && last { rng.range(-0.1, 0.0) } else { 0.0 };
                let p = add(add(middle, mul(normal, y * up * thick)), add([0.0, 0.0, z * across * thick], mul(along, jag)));
                solid.point(p, if n == 0 || last { 0.9 } else { 0.25 * thick.min(2.0) })
            })
            .collect();
        rings.push((ids, middle));
    }
    for pair in rings.windows(2) {
        let inside = mul(add(pair[0].1, pair[1].1), 0.5);
        for k in 0..sides {
            let l = (k + 1) % sides;
            solid.polygon(&[pair[0].0[k], pair[0].0[l], pair[1].0[l], pair[1].0[k]], inside);
        }
    }
    let (first, last) = (rings[0].clone(), rings[rings.len() - 1].clone());
    solid.polygon(&first.0, rings[1].1);
    solid.polygon(&last.0, rings[rings.len() - 2].1);
    solid.centre();
    solid
}

pub fn disc(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let tall = rolls.value(piece, "tall");
    let thick = rolls.value(piece, "thick") * tall;
    let dish = rolls.value(piece, "dish") * tall;
    let wide = rolls.value(piece, "wide");
    let sides = ((10.0 * detail).round() as usize).clamp(4, 10);
    let dished = dish > 0.01;
    // level inside this far from its middle, then rising to the rim
    let level = 0.55f32;
    let mut solid = Solid::default();
    let ring = |solid: &mut Solid, r: f32, y: f32, edge: f32| -> Vec<u32> {
        (0..sides)
            .map(|k| {
                let a = k as f32 / sides as f32 * std::f32::consts::TAU;
                solid.point([a.cos() * r * 0.5, y + dish * ((r * r - level * level) / (1.0 - level * level)).max(0.0), a.sin() * r * 0.5 * wide], edge)
            })
            .collect()
    };
    let top = ring(&mut solid, 1.0, thick * 0.5, 0.8);
    let foot = ring(&mut solid, 1.0, -thick * 0.5, 0.8);
    let rim = [0.0, dish, 0.0];
    for k in 0..sides {
        let l = (k + 1) % sides;
        solid.polygon(&[top[k], top[l], foot[l], foot[k]], rim);
    }
    // each face's polygons are turned away from a point far on its other side, which a dish does not reach
    for (outer, y, inside) in [(top, thick * 0.5, [0.0, -9.0, 0.0]), (foot, -thick * 0.5, [0.0, 9.0, 0.0])] {
        let mut middle = outer;
        if dished {
            let inner = ring(&mut solid, level, y, 0.1);
            for k in 0..sides {
                let l = (k + 1) % sides;
                solid.polygon(&[middle[k], middle[l], inner[l], inner[k]], inside);
            }
            middle = inner;
        }
        solid.polygon(&middle, inside);
    }
    solid.centre();
    solid
}
