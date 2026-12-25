//! Climbers: stems that walk over the surfaces they are given, round their corners, instead of growing through the air.
use crate::grow::maths::{DOWN, V3, add, dot, flatten, len, mul, norm, norm_or, sub};
use crate::grow::noise::noise;
use crate::grow::rng::{Rng, hash};
use crate::{Fix, Grower, Hold, MarkedPoint, Stem, StemPoint, Surface};
use std::collections::HashSet;

const NEAR_ROOT: f32 = 1.0;
const EDGE: f32 = 0.02;

type Cover = HashSet<(usize, i32, i32)>;

pub fn grow_climber(g: &mut Grower, li: usize) {
    let layer = g.layers[li];
    let at = format!("layers/{}", layer.id);
    let root = [0.0, g.ground(0.0, 0.0), 0.0];
    let nearest = (0..g.surfaces.len())
        .map(|s| {
            let surface = g.surfaces[s];
            let [su, sv] = surface.size();
            let [a, b, _] = surface.coords(root);
            let (a, b) = (a.clamp(0.0, su), b.clamp(0.0, sv));
            (s, a, b, len(sub(surface.point(a, b, 0.0), root)))
        })
        .min_by(|x, y| x.3.total_cmp(&y.3));
    let Some((s, a, b, _)) = nearest.filter(|x| x.3 <= NEAR_ROOT / g.scale.max(0.01)) else {
        g.fixes
            .push(Fix::new(&at, "a climber needs a wall, floor or ceiling within a metre of its root; it grew nothing"));
        return;
    };
    let reseed = layer.number("reseed") as u64;
    let mut rng = Rng::new(&[g.seed, hash(&layer.id), reseed]);
    let length = layer.value("length").varied(rng.signed(), false) * (0.3 + 0.7 * g.age) * g.growth(0);
    let width = layer.value("width").varied(rng.signed(), false) * 0.5 * (0.2 + 0.8 * g.age);
    let reach = layer.value("reach").varied(rng.signed(), false);
    let levels = layer.number("shoot_levels") as usize;
    let surface = g.surfaces[s];
    let start = up_on(&surface);
    let key = rng.next();
    let mut cover = Cover::new();
    walk(g, li, (s, a, b), start, length, width, key, levels, 0, root, reach, &mut cover);
}

/// Which way is up on `surface`, in metres along its `u` and `v`; along `u` where up is straight out of it.
fn up_on(surface: &Surface) -> [f32; 2] {
    let (u, v) = (norm(surface.u), norm(surface.v));
    let up = [dot([0.0, 1.0, 0.0], u), dot([0.0, 1.0, 0.0], v)];
    if up[0].hypot(up[1]) < 1e-3 { [1.0, 0.0] } else { norm2(up) }
}

fn norm2(d: [f32; 2]) -> [f32; 2] {
    let l = d[0].hypot(d[1]);
    if l > 1e-6 { [d[0] / l, d[1] / l] } else { [1.0, 0.0] }
}

fn turn2(d: [f32; 2], degrees: f32) -> [f32; 2] {
    let (s, c) = degrees.to_radians().sin_cos();
    [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
}

#[allow(clippy::too_many_arguments)]
fn walk(g: &mut Grower, li: usize, (mut s, mut a, mut b): (usize, f32, f32), dir: [f32; 2], length: f32, radius: f32, key: u64, levels: usize, depth: usize, root: V3, reach: f32, cover: &mut Cover) {
    if length < 0.05 || radius <= 0.0 || g.skeleton.stems.len() > 20_000 {
        return;
    }
    let layer = g.layers[li];
    let mut rng = Rng::new(&[key, 41]);
    let [climb, wander, taper] = ["climb", "wander", "taper"].map(|x| (layer.value(x), rng.signed()));
    let wander_size = layer.number("wander_size").max(0.01);
    let cling = layer.number("cling").max(radius);
    let corners = layer.toggle("corners");
    let (floor_reach, ceiling_reach) = (layer.number("floor_reach"), layer.number("ceiling_reach"));
    let cover_share = layer.number("cover");
    let hang = layer.value("hang").varied(rng.signed(), false);
    let step = (length / 300.0).max(0.1);
    let n = ((length / step).ceil() as usize).max(1);
    let mut d = dir;
    let mut trail: Vec<(usize, f32, f32, [f32; 2])> = vec![];
    let mut points: Vec<StemPoint> = vec![];
    let mut out_over = 0.0;
    let mut hanging: Option<V3> = None;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let surface = g.surfaces[s];
        let r = (radius * taper.0.at(taper.1, false, t)).max(radius * 0.05);
        let normal = surface.normal();
        let position = surface.point(a, b, cling.max(r));
        points.push(StemPoint {
            position,
            direction: normal,
            side: normal,
            radius: r,
            t,
            swing: 0.0,
            facing: Some(normal),
        });
        trail.push((s, a, b, d));
        if i == n || len(sub(position, root)) > reach {
            break;
        }
        let up = up_on(&surface);
        let stray = noise(mul(position, 1.0 / wander_size), key) * wander.0.at(wander.1, false, t) * 90.0;
        let climbing = climb.0.at(climb.1, false, t);
        d = norm2(turn2([d[0] + up[0] * climbing * 0.35, d[1] + up[1] * climbing * 0.35], stray * 0.3));
        let free = |c: &Cover, d: [f32; 2]| !c.contains(&cell(s, a + d[0] * step, b + d[1] * step));
        if !free(cover, d)
            && rng.chance(cover_share)
            && let Some(turned) = [35.0, -35.0, 70.0, -70.0]
                .iter()
                .map(|x| turn2(d, *x))
                .find(|x| free(cover, *x))
        {
            d = turned;
        }
        let (na, nb) = (a + d[0] * step, b + d[1] * step);
        let [su, sv] = surface.size();
        if na < 0.0 || nb < 0.0 || na > su || nb > sv {
            let (ea, eb) = (na.clamp(0.0, su), nb.clamp(0.0, sv));
            let crossing = surface.point(ea, eb, 0.0);
            let world = add(mul(norm(surface.u), d[0]), mul(norm(surface.v), d[1]));
            match corners
                .then(|| next_surface(&g.surfaces, s, crossing, world))
                .flatten()
            {
                Some((next, na2, nb2, d2)) => {
                    s = next;
                    (a, b, d) = (na2, nb2, d2);
                    out_over = 0.0;
                    continue;
                }
                None => {
                    if rng.chance(hang) {
                        hanging = Some(norm(add(world, mul(normal, 0.3))));
                    }
                    break;
                }
            }
        }
        if surface.is_floor() || surface.is_ceiling() {
            out_over += step;
            if out_over > if surface.is_floor() { floor_reach } else { ceiling_reach } {
                break;
            }
        }
        let next = surface.point(na, nb, cling.max(r));
        if g.obstacles.iter().any(|o| o.contains(next, r)) {
            let clear = |d: &[f32; 2]| {
                !g.obstacles
                    .iter()
                    .any(|o| o.contains(surface.point(a + d[0] * step, b + d[1] * step, cling.max(r)), r))
            };
            let Some(round) = [40.0, -40.0, 80.0, -80.0, 120.0, -120.0]
                .iter()
                .map(|x| turn2(d, *x))
                .find(clear)
            else {
                break;
            };
            // the next step goes round it, and is checked against the surface's edges like any other
            d = round;
            continue;
        }
        cover.insert(cell(s, na, nb));
        (a, b) = (na, nb);
    }
    if let Some(out) = hanging {
        let left = length * (1.0 - points.last().map_or(0.0, |p| p.t)) * 0.5;
        let mut p = points.last().map_or(root, |x| x.position);
        let r = points.last().map_or(radius, |x| x.radius);
        for k in 1..=((left / step) as usize).min(60) {
            let sway = noise(mul(p, 2.0), key ^ 0x77) * 0.3;
            p = add(p, mul(norm(add(add(mul(out, 0.2 * (0.9f32).powi(k as i32)), DOWN), [sway, 0.0, -sway])), step));
            if g.bounds
                .is_some_and(|(lo, hi)| (0..3).any(|x| p[x] < lo[x] + r || p[x] > hi[x] - r))
            {
                break;
            }
            points.push(StemPoint {
                position: p,
                direction: DOWN,
                side: out,
                radius: r * 0.8,
                t: 1.0,
                swing: (k as f32 * step * 0.5).min(1.0),
                facing: None,
            });
        }
    }
    if points.len() < 2 {
        return;
    }
    let count = points.len();
    for i in 0..count {
        let (from, to) = if i + 1 < count { (points[i].position, points[i + 1].position) } else { (points[i - 1].position, points[i].position) };
        let dir = norm_or(sub(to, from), DOWN);
        points[i].direction = dir;
        points[i].side = norm_or(flatten(points[i].side, dir), [1.0, 0.0, 0.0]);
        points[i].t = i as f32 / (count - 1) as f32;
    }
    let walked: f32 = points
        .windows(2)
        .map(|w| len(sub(w[1].position, w[0].position)))
        .sum();
    let tip = points[count - 1];
    g.skeleton.points.push(MarkedPoint {
        layer: layer.id.clone(),
        kind: "tip".to_string(),
        position: tip.position,
        direction: tip.direction,
    });
    g.skeleton.stems.push(Stem {
        layer: li,
        depth,
        points,
        length: walked,
        key,
        broken: None,
        grounded: depth == 0,
        hold: Hold { swing: 0.0, bough: Some(key), leans: false },
    });
    let index = g.skeleton.stems.len() - 1;
    g.grow_children(index, 1.0);
    if levels == 0 {
        return;
    }
    let shoots = layer.value("shoots");
    let angle = layer.value("shoot_angle");
    let count = (shoots.varied(rng.signed(), false) * walked)
        .round()
        .clamp(0.0, 40.0) as usize;
    let trail_len = trail.len();
    for k in 0..count {
        let mut r = Rng::new(&[key, 43, k as u64]);
        let t = r.range(0.1, 0.9);
        if r.unit() >= shoots.along.at(t) {
            continue;
        }
        let (ts, ta, tb, td) = trail[((t * (trail_len - 1) as f32) as usize).min(trail_len - 1)];
        let side = if r.chance(0.5) { 1.0 } else { -1.0 };
        let d = turn2(td, side * angle.varied(r.signed(), true));
        let tr = radius * taper.0.at(taper.1, false, t) * 0.75;
        walk(g, li, (ts, ta, tb), d, length * (1.0 - t) * 0.7, tr, r.next(), levels - 1, depth + 1, root, reach, cover);
    }
}

fn cell(s: usize, a: f32, b: f32) -> (usize, i32, i32) {
    (s, (a / 0.12).floor() as i32, (b / 0.12).floor() as i32)
}

/// The surface that carries on past `crossing` on the edge of `from`, where on it, and which way into it.
fn next_surface(surfaces: &[Surface], from: usize, crossing: V3, world_dir: V3) -> Option<(usize, f32, f32, [f32; 2])> {
    for (j, surface) in surfaces.iter().enumerate() {
        if j == from {
            continue;
        }
        let [su, sv] = surface.size();
        let [a, b, out] = surface.coords(crossing);
        let on_edge = out.abs() < EDGE && (-EDGE..=su + EDGE).contains(&a) && (-EDGE..=sv + EDGE).contains(&b) && (a.abs() < EDGE || b.abs() < EDGE || (a - su).abs() < EDGE || (b - sv).abs() < EDGE);
        if !on_edge {
            continue;
        }
        let edge = if a.abs() < EDGE || (a - su).abs() < EDGE { norm(surface.v) } else { norm(surface.u) };
        let centre = surface.point(su * 0.5, sv * 0.5, 0.0);
        let inward = norm_or(flatten(sub(centre, crossing), edge), surface.normal());
        let along = dot(world_dir, edge).clamp(-0.95, 0.95);
        let dir = add(mul(edge, along), mul(inward, (1.0 - along * along).sqrt()));
        let d = norm2([dot(dir, norm(surface.u)), dot(dir, norm(surface.v))]);
        let (a, b) = ((a + d[0] * 0.01).clamp(0.0, su), (b + d[1] * 0.01).clamp(0.0, sv));
        return Some((j, a, b, d));
    }
    None
}
