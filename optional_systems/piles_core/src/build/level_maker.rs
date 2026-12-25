use crate::build::paint::Paint;
use crate::build::palette::SHADES;
use crate::settle::seat::Seat;
use crate::settle::settler::Settler;
use crate::shape::face::NO_PART;
use crate::shape::make::make;
use crate::shape::solid::Solid;
use crate::{BuiltLevel, Colour, Level, NOT_A_PIECE, Palette, PileVertex, Setting};
use design_core::maths::{V3, add, cross, dot, lerp, norm, norm_or, sub};
use design_core::noise::noise;
use design_core::rng::hash;

// how many steps the foot fades into the ground in
const FADES: f32 = 5.0;

/// Makes the mesh of each detail level from the pieces where they lie.
pub struct LevelMaker<'a> {
    pub settler: &'a Settler<'a>,
    pub palette: &'a mut Palette,
    pub tint: Option<(Colour, f32)>,
    // each design's own paint, then its parts'
    paints: Vec<(Paint, Vec<Paint>)>,
    core_paint: Paint,
    ground: Option<(Colour, f32)>,
    under_dark: f32,
    reach: f32,
}

impl<'a> LevelMaker<'a> {
    pub fn new(settler: &'a Settler<'a>, palette: &'a mut Palette, tint: Option<(Colour, f32)>) -> LevelMaker<'a> {
        let pile = settler.pile;
        let paints = pile
            .pieces
            .iter()
            .map(|piece| {
                let parts = piece
                    .parts
                    .iter()
                    .map(|part| Paint::new(pile, Some(piece), Some(part)))
                    .collect();
                (Paint::new(pile, Some(piece), None), parts)
            })
            .collect();
        let blend = pile.number("ground_blend") * settler.scale;
        LevelMaker {
            paints,
            core_paint: Paint::new(pile, None, None),
            ground: match pile.get("ground_colour") {
                Setting::Colour(Some(x)) if blend > 0.0 => Some((x, blend)),
                _ => None,
            },
            under_dark: pile.number("under_dark"),
            // how far off a neighbour shades it
            reach: (settler.heap.half[1] * 0.18)
                .min(1.0)
                .max(settler.grid.cell * 2.0),
            settler,
            palette,
            tint,
        }
    }

    /// The level with the pieces `kept`, by their places in `seats`.
    pub fn level(&mut self, level: &Level, kept: &[usize], detail: f32) -> BuiltLevel {
        let mut out = BuiltLevel {
            from: level.from,
            casts_shadows: level.casts_shadows,
            pieces: kept.len(),
            piece_triangles: vec![0; self.settler.pile.pieces.len()],
            ..Default::default()
        };
        if let Some(core) = &self.settler.core {
            let paint = self.core_paint.clone();
            self.solid(&mut out, &core.solid, None, 1.0, &paint, &[], |p| p);
        }
        let settler = self.settler;
        for index in kept {
            let seat = &settler.seats[*index];
            let before = out.mesh.triangles();
            let (paint, parts) = self.paints[seat.piece].clone();
            // each piece one shade lighter or darker than the next
            let vary = settler
                .pile
                .colour_setting(&settler.pile.pieces[seat.piece], None, "vary")
                .number();
            let shade = if seat.rolls.still { 1.0 } else { 1.0 + vary * seat.rolls.rng("shade").signed() };
            if detail >= 1.0 || seat.model.is_some() {
                self.solid(&mut out, &seat.solid, Some((*index, seat)), shade, &paint, &parts, |p| seat.place(p));
            } else {
                let (solid, _) = make(&settler.pile.pieces[seat.piece], &seat.rolls, detail, settler.models);
                self.solid(&mut out, &solid, Some((*index, seat)), shade, &paint, &parts, |p| seat.place(p));
            }
            out.piece_triangles[seat.piece] += out.mesh.triangles() - before;
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn solid(&mut self, out: &mut BuiltLevel, solid: &Solid, piece: Option<(usize, &Seat)>, shade: f32, paint: &Paint, parts: &[Paint], place: impl Fn(V3) -> V3) {
        let settler = self.settler;
        let around = settler.surroundings;
        let points: Vec<V3> = solid
            .points
            .iter()
            .map(|p| self.kept_inside(place(*p), piece.is_some()))
            .collect();
        let dark: Vec<f32> = points
            .iter()
            .map(|p| settler.grid.darkness(*p, self.reach) * self.under_dark)
            .collect();
        let ground: Vec<f32> = points
            .iter()
            .map(|p| p[1] - around.ground_at(p[0], p[2]))
            .collect();
        let smooth = smooth_normals(solid, &points);
        let (low, high) = piece.map_or((0.0, settler.heap.height), |(_, seat)| (seat.low[1], seat.high[1]));
        let height = (high - low).max(1e-4);
        let seed = piece.map_or(hash("core"), |(_, seat)| seat.rolls.key);
        // which of its pairs it is, the same for its paint and each part's
        let picked = piece.map_or(0, |(_, seat)| if seat.rolls.still { 0 } else { seat.rolls.rng("pair").next() as usize });
        for face in &solid.faces {
            let corners = face.corners.map(|c| c as usize);
            // wholly under the ground it is never seen
            if corners.iter().all(|c| ground[*c] < -1e-4) {
                continue;
            }
            let p = corners.map(|c| points[c]);
            let normal = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            if dot(normal, normal) < 1e-16 {
                continue;
            }
            let normal = norm(normal);
            let paint = parts.get(face.part as usize).unwrap_or(paint);
            let middle = [0, 1, 2].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.0);
            let covered = paint.cover > 0.0 && {
                let ragged = noise(middle.map(|x| x / height * 2.0), seed ^ 0xc0);
                dot(normal, paint.cover_side) + 0.35 * ragged > 1.0 - 1.7 * paint.cover
            };
            let fade = self.ground.map_or(0.0, |(_, blend)| {
                let up = corners.iter().map(|c| ground[*c].max(0.0)).sum::<f32>() / 3.0;
                ((1.0 - up / blend).clamp(0.0, 1.0) * FADES).round() / FADES
            });
            let shaded = |c: usize, edges: f32| shade * (1.0 - dark[c]) * (1.0 + edges * 0.7 * solid.edge[c]);
            let model = face
                .picture
                .filter(|_| !covered)
                .and_then(|n| self.model_picture(piece?.1, n, fade, shade * (1.0 - (dark[corners[0]] + dark[corners[1]] + dark[corners[2]]) / 3.0)));
            let uvs = match model {
                Some([l, t, r, b]) => {
                    let uv = corners.map(|c| solid.uv.get(c).copied().unwrap_or_default());
                    // a picture that repeats is taken from its first copy
                    let from = [0, 1].map(|i| uv.iter().map(|x| x[i]).fold(f32::MAX, f32::min).floor());
                    uv.map(|x| {
                        let at = [0, 1].map(|i| if x[i] - from[i] > 1.0 { (x[i] - from[i]).fract() } else { x[i] - from[i] });
                        [l + (r - l) * at[0], t + (b - t) * at[1]]
                    })
                }
                None => {
                    let pair = if covered { paint.cover_pair } else { paint.pairs[picked % paint.pairs.len()] };
                    let pair = pair.map(|x| leaned(self.tint, self.ground, x, fade));
                    let [l, t, r, b] = self.palette.pair(pair);
                    corners.map(|c| {
                        let up = ((points[c][1] - low) / height).clamp(0.0, 1.0);
                        let light = ((shaded(c, if covered { 0.0 } else { paint.edges }) - SHADES.0) / (SHADES.1 - SHADES.0)).clamp(0.0, 1.0);
                        [l + (r - l) * up, t + (b - t) * light]
                    })
                }
            };
            let corner = |k: usize| PileVertex {
                position: p[k],
                normal: if face.smooth { smooth.get(corners[k]).copied().unwrap_or(normal) } else { normal },
                uv: uvs[k],
                piece: piece.map_or(NOT_A_PIECE, |x| x.0 as u32),
                part: if face.part == NO_PART { u16::MAX } else { face.part },
            };
            let shape = [0, 1, 2].map(corner);
            match around.bounds {
                Some((lo, _)) if shape.iter().any(|v| v.position[1] < lo[1]) => {
                    let above = above(&shape, lo[1]);
                    for k in 2..above.len() {
                        out.mesh.push([above[0], above[k - 1], above[k]]);
                    }
                }
                _ => out.mesh.push(shape),
            }
        }
    }

    // a model's own picture, in one of a few shades
    fn model_picture(&mut self, seat: &Seat, number: u16, fade: f32, shade: f32) -> Option<[f32; 4]> {
        let name = seat.model.as_ref()?;
        let (_, model) = self.settler.models.iter().find(|x| x.0 == *name)?;
        let picture = model.pictures.get(number as usize)?;
        let shade = (shade * 5.0).round().max(1.0) / 5.0;
        // the same model leaned another way is another cell
        let key = hash(&format!("{name} {number} {fade} {shade} {:?} {:?}", self.tint, self.ground));
        let (tint, ground) = (self.tint, self.ground);
        Some(
            self.palette
                .picture(key, picture, |c| leaned(tint, ground, c, fade).shade(shade)),
        )
    }

    // a coarser shape than the one that was settled may reach a little further, and what is under the floor is cut off
    fn kept_inside(&self, p: V3, is_piece: bool) -> V3 {
        let around = self.settler.surroundings;
        let mut p = p;
        if !is_piece {
            return p;
        }
        for wall in &around.walls {
            let [a, b, front] = wall.coords(p);
            let [u, v] = wall.size();
            // a wall stands in the ground, so it goes on under it
            let beside = (0.0..=u).contains(&a) && b <= v && (b >= 0.0 || p[1] < around.ground_at(p[0], p[2]));
            if front < 0.0 && beside {
                let n = wall.normal();
                p = [0, 1, 2].map(|i| p[i] - n[i] * front);
            }
        }
        if let Some((lo, hi)) = around.bounds {
            for i in 0..3 {
                p[i] = p[i].min(hi[i]);
                // the floor cuts pieces off instead: see `above`
                if i != 1 {
                    p[i] = p[i].max(lo[i]);
                }
            }
        }
        p
    }
}

// what of `shape` is over the height `floor`, its corners in order
fn above(shape: &[PileVertex; 3], floor: f32) -> Vec<PileVertex> {
    let mut out = vec![];
    for (k, a) in shape.iter().enumerate() {
        let b = &shape[(k + 1) % 3];
        let (up, next) = (a.position[1] - floor, b.position[1] - floor);
        if up >= 0.0 {
            out.push(*a);
        }
        if (up >= 0.0) != (next >= 0.0) {
            let t = up / (up - next);
            let mut cut = PileVertex {
                position: lerp(a.position, b.position, t),
                normal: norm(lerp(a.normal, b.normal, t)),
                uv: [0, 1].map(|i| a.uv[i] + (b.uv[i] - a.uv[i]) * t),
                ..*a
            };
            cut.position[1] = floor;
            out.push(cut);
        }
    }
    out
}

// `colour` leaned to the game's tint, and `fade` of the way to the ground's colour
fn leaned(tint: Option<(Colour, f32)>, ground: Option<(Colour, f32)>, colour: Colour, fade: f32) -> Colour {
    let tinted = tint.map_or(colour, |(tint, amount)| colour.mix(tint, amount));
    ground.map_or(tinted, |(ground, _)| tinted.mix(ground, fade))
}

fn smooth_normals(solid: &Solid, points: &[V3]) -> Vec<V3> {
    if !solid.faces.iter().any(|f| f.smooth) {
        return vec![];
    }
    let mut out = vec![[0.0; 3]; points.len()];
    for face in &solid.faces {
        let [a, b, c] = face.corners.map(|x| points[x as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        for corner in face.corners {
            out[corner as usize] = add(out[corner as usize], normal);
        }
    }
    out.into_iter()
        .map(|x| norm_or(x, [0.0, 1.0, 0.0]))
        .collect()
}
