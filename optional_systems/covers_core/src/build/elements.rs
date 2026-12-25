//! Making the triangles of one element from its root, its sizes and how far away it is seen.
use crate::build::layer_paint::{CARD_HUES, CARD_SHADES, HUES, LayerPaint, SHADES};
use crate::build::step::LEAST;
use crate::grow::grower::across;
use crate::grow::layer_plan::LayerPlan;
use crate::{CoverMesh, CoverVertex, Form, ModelMesh, Sprig, Step};
use design_core::maths::{V3, add, cross, dot, lerp, mul, norm_or, rotate, sub};

// so what lies flat is not lost in the ground
const LIFT: f32 = 0.004;

/// Adds elements to a tile's mesh.
pub struct Elements<'a> {
    pub mesh: &'a mut CoverMesh,
    pub layer: &'a LayerPlan,
    pub paint: &'a LayerPaint,
    pub models: &'a [(String, ModelMesh)],
    pub step: Step,
    /// The tile's corner.
    pub origin: V3,
}

impl Elements<'_> {
    // uvs of the root and tip of what is coloured from bands
    fn band(&self, sprig: &Sprig) -> [[f32; 2]; 2] {
        let ground = (sprig.ground[0] as usize).min(self.paint.grounds.max(1) - 1);
        self.paint.bands[(ground * SHADES + sprig.shade as usize) * HUES + sprig.hue as usize]
    }

    fn vertex(&mut self, sprig: &Sprig, position: V3, face: V3, uv: [f32; 2], up: f32) -> u32 {
        let normal = norm_or(lerp(face, sprig.root.normal, self.layer.lit_as_ground), sprig.root.normal);
        self.mesh.vertices.push(CoverVertex {
            position: sub(position, self.origin),
            normal,
            uv,
            sway: [up, sprig.stiffness, sprig.phase, sprig.layer as f32],
            root: sub(sprig.root.place, self.origin),
        });
        self.mesh.vertices.len() as u32 - 1
    }

    // two sides that are lit alike share their corners
    fn alike(&self) -> bool {
        self.layer.lit_as_ground >= 0.999
    }

    // a flat fan seen from the side `face` points to, and from the other when `both`
    fn sheet(&mut self, sprig: &Sprig, corners: &[(V3, [f32; 2], f32)], face: V3, both: bool) {
        let fan = |first: u32, turned: bool, out: &mut Vec<u32>| {
            for k in 1..corners.len() as u32 - 1 {
                out.extend(if turned { [first, first + k + 1, first + k] } else { [first, first + k, first + k + 1] });
            }
        };
        let first = self.mesh.vertices.len() as u32;
        for (p, uv, t) in corners {
            self.vertex(sprig, *p, face, *uv, *t);
        }
        fan(first, false, &mut self.mesh.indices);
        if both {
            let mut back = first;
            if !self.alike() {
                back = self.mesh.vertices.len() as u32;
                for (p, uv, t) in corners {
                    self.vertex(sprig, *p, mul(face, -1.0), *uv, *t);
                }
            }
            fan(back, true, &mut self.mesh.indices);
        }
    }

    // a sheet whose front is the side away from the ground
    fn lying(&mut self, sprig: &Sprig, mut corners: Vec<(V3, [f32; 2], f32)>, both: bool) {
        if dot(fan_normal(&corners), sprig.root.normal) < 0.0 {
            corners.reverse();
        }
        self.sheet(sprig, &corners, fan_normal(&corners), both);
    }

    /// Adds `sprig` as it is seen at this step. False when nothing of it is left.
    pub fn add(&mut self, sprig: &Sprig) -> bool {
        let left = self.step.left(sprig.rank);
        if left < LEAST {
            return false;
        }
        let before = self.mesh.triangles();
        match sprig.form {
            Form::Strand { height, width, bend, curl, facing } => self.strand(sprig, height * left, (width * self.step.wider).max(self.step.thinnest), bend, curl, facing),
            Form::Card { size, upright } => self.card(sprig, self.wide(size, left), upright),
            Form::Chip { size, long, thick, tilt } => self.chip(sprig, self.wide(size, left), long, thick, tilt),
            Form::Model { size, tilt, which } => self.model(sprig, self.wide(size, left), tilt, which as usize),
        }
        let cost = &mut self.mesh.layers[sprig.layer as usize];
        cost.elements += 1;
        cost.triangles += self.mesh.indices.len() / 3 - before;
        true
    }

    // what lies grows and shrinks both ways, so each way takes the root of it
    fn wide(&self, size: f32, left: f32) -> f32 {
        (size * self.step.wider.sqrt()).max(self.step.thinnest * 2.0) * left.sqrt()
    }

    fn strand(&mut self, sprig: &Sprig, height: f32, width: f32, bend: f32, curl: f32, facing: f32) {
        let root = &sprig.root;
        let side = across(root, facing);
        // further off it bends in fewer pieces, down to one
        let segments = ((self.layer.segments as f32 * (1.0 - self.step.away * 3.0))
            .ceil()
            .max(1.0)) as u32;
        let [foot, tip] = self.band(sprig);
        let taper = self.layer.taper;
        let mut rows = [(root.place, root.up, 0.0f32); 7];
        let mut p = root.place;
        // measured finer than it is drawn, so its tip is where it is with more pieces
        const FINE: u32 = 3;
        let mut last = p;
        for k in 0..=segments {
            if k > 0 {
                for j in 0..FINE {
                    let t = ((k - 1) as f32 + (j as f32 + 0.5) / FINE as f32) / segments as f32;
                    let over = (bend * 130.0 * t + curl * 220.0 * t * t * t).to_radians();
                    let way = add(mul(root.up, over.cos()), mul(root.ahead, over.sin()));
                    p = add(p, mul(way, height / (segments * FINE) as f32));
                }
            }
            let along = if k == 0 { root.up } else { norm_or(sub(p, last), root.up) };
            rows[k as usize] = (p, along, k as f32 / segments as f32);
            last = p;
        }
        let rows = &rows[..=segments as usize];
        let pointed = taper >= 0.98;
        for back in [false, true] {
            let first = self.mesh.vertices.len() as u32;
            if !back || !self.alike() {
                for (p, along, t) in rows {
                    let face = norm_or(cross(side, *along), root.normal);
                    let face = if back { mul(face, -1.0) } else { face };
                    let uv = [foot[0] + (tip[0] - foot[0]) * t, foot[1] + (tip[1] - foot[1]) * t];
                    let half = mul(side, width * 0.5 * (1.0 - taper * t));
                    if pointed && *t >= 1.0 {
                        self.vertex(sprig, *p, face, uv, *t);
                    } else {
                        self.vertex(sprig, sub(*p, half), face, uv, *t);
                        self.vertex(sprig, add(*p, half), face, uv, *t);
                    }
                }
            }
            let first = if back && self.alike() { first - (rows.len() as u32 * 2 - pointed as u32) } else { first };
            let mut tri = |a: u32, b: u32, c: u32| {
                self.mesh
                    .indices
                    .extend(if back { [a, c, b] } else { [a, b, c] })
            };
            for k in 0..segments {
                let (a, b) = (first + 2 * k, first + 2 * k + 1);
                if pointed && k + 1 == segments {
                    tri(a, b, a + 2);
                } else {
                    tri(a, b, b + 2);
                    tri(a, b + 2, a + 2);
                }
            }
        }
    }

    fn card(&mut self, sprig: &Sprig, size: f32, upright: f32) {
        let root = &sprig.root;
        let shade = sprig.shade as usize * CARD_SHADES / SHADES;
        let ground = (sprig.ground[1] as usize).min(self.paint.grounds.max(1) - 1);
        let hue = (sprig.hue as usize * (CARD_HUES - 1) + (HUES - 1) / 2) / (HUES - 1);
        let [l, t, r, b] = self.paint.cells[ground * CARD_SHADES + shade][hue];
        let (s, c) = (upright * std::f32::consts::FRAC_PI_2).sin_cos();
        let way = add(mul(root.ahead, c), mul(root.up, s));
        let side = across(root, 0.0);
        let half = mul(side, size * 0.5);
        let foot = add(root.place, mul(root.normal, LIFT * (0.5 + sprig.phase)));
        let tip = add(foot, mul(way, size));
        let corners = [(sub(foot, half), [l, b], 0.0), (add(foot, half), [r, b], 0.0), (add(tip, half), [r, t], 1.0), (sub(tip, half), [l, t], 1.0)];
        // lying, only its top is ever seen
        self.lying(sprig, corners.to_vec(), s > 0.3);
    }

    fn chip(&mut self, sprig: &Sprig, size: f32, long: f32, thick: f32, tilt: f32) {
        let root = &sprig.root;
        let side = across(root, 0.0);
        // tipped about its length
        let ahead = rotate(root.ahead, side, tilt.to_degrees());
        let up = rotate(root.up, side, tilt.to_degrees());
        let most = match self.step.away {
            x if x > 0.5 => 3,
            x if x > 0.2 => 4,
            _ => self.layer.sides,
        };
        let sides = self.layer.sides.min(most);
        // fewer corners cover less, so they stand further out
        let area = |n: u32| n as f32 * (std::f32::consts::TAU / n as f32).sin();
        let size = size * (area(self.layer.sides) / area(sides)).sqrt();
        let [foot, tip] = self.band(sprig);
        let uv = |t: f32| [foot[0], foot[1] + (tip[1] - foot[1]) * t];
        let tall = size * thick;
        // its lowest corner rests on the ground
        let lift = size * 0.5 * tilt.sin().abs() + (tall * -tilt.cos()).max(0.0) + LIFT * (0.5 + sprig.phase);
        let middle = add(root.place, mul(root.normal, lift));
        let corner = |k: u32, height: f32, inset: f32| {
            // not quite regular, each in its own way
            let odd = ((k as f32 * 2.399 + sprig.phase * 40.0).sin() * 0.5 + 0.5) * 0.22;
            let (s, c) = ((k as f32 + sprig.phase) / sides as f32 * std::f32::consts::TAU).sin_cos();
            let r = size * 0.5 * (1.0 - odd) * inset;
            (add(add(middle, mul(ahead, c * r)), add(mul(side, s * r / long), mul(up, height))), c * 0.5 + 0.5)
        };
        if thick <= 0.0 {
            let corners: Vec<_> = (0..sides)
                .map(|k| corner(k, 0.0, 1.0))
                .map(|(p, t)| (p, uv(t), t))
                .collect();
            return self.lying(sprig, corners, tilt > 0.35);
        }
        let top: Vec<_> = (0..sides)
            .map(|k| corner(k, tall, 0.72))
            .map(|(p, t)| (p, uv(0.6 + 0.4 * t), 1.0))
            .collect();
        let foot: Vec<_> = (0..sides)
            .map(|k| corner(k, 0.0, 1.0))
            .map(|(p, _)| (p, uv(0.25), 0.0))
            .collect();
        let outward = |list: &[(V3, [f32; 2], f32)], way: V3| if dot(fan_normal(list), way) < 0.0 { mul(fan_normal(list), -1.0) } else { fan_normal(list) };
        self.solid_face(sprig, &top, outward(&top, up));
        for k in 0..sides as usize {
            let n = (k + 1) % sides as usize;
            let quad = [foot[k], foot[n], top[n], top[k]];
            let way = sub(lerp(foot[k].0, foot[n].0, 0.5), middle);
            self.solid_face(sprig, &quad, outward(&quad, way));
        }
        // its underside, where it does not lie on it
        if tilt > 0.6 {
            self.solid_face(sprig, &foot, outward(&foot, mul(up, -1.0)));
        }
    }

    // a face of a solid, wound to be seen from the way it faces
    fn solid_face(&mut self, sprig: &Sprig, corners: &[(V3, [f32; 2], f32)], face: V3) {
        if dot(fan_normal(corners), face) < 0.0 {
            let turned: Vec<_> = corners.iter().rev().copied().collect();
            return self.sheet(sprig, &turned, face, false);
        }
        self.sheet(sprig, corners, face, false);
    }

    fn model(&mut self, sprig: &Sprig, size: f32, tilt: f32, which: usize) {
        let models = self.models;
        let Some((model, cells)) = self
            .layer
            .models
            .get(which)
            .and_then(|x| models.get(x.0))
            .map(|x| &x.1)
            .zip(self.paint.cells.get(which))
        else {
            return;
        };
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &model.vertices {
            for i in 0..3 {
                lo[i] = lo[i].min(v.position[i]);
                hi[i] = hi[i].max(v.position[i]);
            }
        }
        let longest = (0..3).map(|i| hi[i] - lo[i]).fold(1e-6, f32::max);
        let scale = size / longest;
        let root = &sprig.root;
        let side = across(root, 0.0);
        let (ahead, up) = (rotate(root.ahead, side, tilt.to_degrees()), rotate(root.up, side, tilt.to_degrees()));
        // it stands on its lowest point, its middle over the root
        let place = |p: V3| {
            let q = [p[0] - (lo[0] + hi[0]) * 0.5, p[1] - lo[1], p[2] - (lo[2] + hi[2]) * 0.5].map(|x| x * scale);
            add(root.place, add(mul(side, q[0]), add(mul(up, q[1]), mul(ahead, q[2]))))
        };
        for (corners, picture) in &model.triangles {
            let Some(v) = corners
                .iter()
                .map(|i| model.vertices.get(*i as usize))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let [l, t, r, b] = cells
                .get(*picture as usize)
                .copied()
                .unwrap_or(cells.first().copied().unwrap_or_default());
            let points = [0, 1, 2].map(|i| place(v[i].position));
            let face = fan_normal(&points.map(|p| (p, [0.0; 2], 0.0)));
            let ids = [0, 1, 2].map(|i| {
                let [u, w] = v[i].uv.map(|x| x.clamp(0.0, 1.0));
                let high = (v[i].position[1] - lo[1]) / (hi[1] - lo[1]).max(1e-6);
                self.vertex(sprig, points[i], face, [l + (r - l) * u, t + (b - t) * w], high)
            });
            self.mesh.indices.extend(ids);
        }
    }
}

fn fan_normal(corners: &[(V3, [f32; 2], f32)]) -> V3 {
    norm_or(cross(sub(corners[1].0, corners[0].0), sub(corners[2].0, corners[0].0)), [0.0, 1.0, 0.0])
}
