use crate::make::stand::Stand;
use crate::{Column, End, Face};
use design_core::maths::V3;

/// How a floor, a face or a column is laid out flat: `u` along it and `v` down it, or on a floor x and z. It is worked out
/// from where it stands alone, so faces that go on from each other are laid out as one, round square corners too.
#[derive(Debug, Clone)]
pub enum Chart {
    Floor,
    Wall {
        face: Face,
        out: [f32; 2],
        /// `u` at its left end, and whether `u` goes up or down to the right.
        start: f32,
        rate: f32,
        /// The way the wall round each corner goes away from it; none where it ends or runs on.
        round: [Option<[f32; 2]>; 2],
        /// Whether `u` turns back there.
        folds: [bool; 2],
    },
    Column {
        column: Column,
        girth: f32,
        /// How far round it each corner of its outline is.
        corners: Vec<f32>,
        /// A number of its own, as every column is laid out alike.
        key: u64,
    },
}

// x and z of a world place along the two ways a square building's walls can run, added up: it goes on evenly round any of
// its corners
fn along_walls(p: [f32; 2], along: [f32; 2]) -> f32 {
    let sum = both_ways(along);
    p[0] * sum[0] + p[1] * sum[1]
}

fn both_ways(along: [f32; 2]) -> [f32; 2] {
    let [mut x, mut z] = along;
    // the same one of its four quarter turns, whichever of them it was
    for _ in 0..3 {
        if x > 1e-4 && z >= -1e-4 {
            break;
        }
        (x, z) = (-z, x);
    }
    [x - z, z + x]
}

impl Chart {
    pub fn wall(face: &Face) -> Chart {
        let out = face.out();
        let sum = both_ways(face.along);
        let rate = |way: [f32; 2]| if way[0] * sum[0] + way[1] * sum[1] < 0.0 { -1.0 } else { 1.0 };
        let own = rate(face.along);
        let round = face.ends.map(|end| match end {
            End::Corner => Some(out),
            End::Turns => Some(out.map(|x| -x)),
            End::Runs | End::Open => None,
        });
        Chart::Wall {
            start: along_walls([face.foot[0], face.foot[2]], face.along),
            rate: own,
            // to the left of it `u` goes the other way
            folds: [round[0].is_some_and(|x| rate(x) == own), round[1].is_some_and(|x| rate(x) != own)],
            round,
            out,
            face: face.clone(),
        }
    }

    pub fn column(column: &Column) -> Chart {
        let column = column.turned();
        let mut corners = vec![0.0];
        for i in 0..column.outline.len() {
            let (a, b) = (column.outline[i], column.outline[(i + 1) % column.outline.len()]);
            corners.push(corners[i] + (b[0] - a[0]).hypot(b[1] - a[1]));
        }
        let near = |x: f32| (x * 8.0).round() as i64 as u64;
        Chart::Column {
            girth: column.girth(),
            key: near(column.foot[0]).wrapping_mul(0x9e37_79b9) ^ near(column.foot[2]) | 1 << 63,
            corners,
            column,
        }
    }

    /// From its lowest `u` and `v` to its highest; none for the floor, which has no end.
    pub fn bounds(&self) -> Option<([f32; 2], [f32; 2])> {
        match self {
            Chart::Floor => None,
            Chart::Wall { face, start, rate, .. } => {
                let end = start + rate * face.width;
                Some(([start.min(end), -face.foot[1] - face.height], [start.max(end), -face.foot[1]]))
            }
            Chart::Column { column, girth, .. } => Some(([0.0, -column.foot[1] - column.height()], [*girth, -column.foot[1]])),
        }
    }

    /// The point of the sheet at metres along and up, or on the floor at x and z.
    pub fn sheet(&self, at: [f32; 2]) -> [f32; 2] {
        match self {
            Chart::Floor => at,
            Chart::Wall { face, start, rate, .. } => [start + rate * at[0], -face.foot[1] - at[1]],
            Chart::Column { column, .. } => [at[0], -column.foot[1] - at[1]],
        }
    }

    /// Where something `half` wide to each side is taken to be: at the corner itself when it goes round one where `u` turns
    /// back, so that it is one and the same from both sides.
    pub fn middle(&self, at: [f32; 2], half: f32) -> [f32; 2] {
        if let Chart::Wall { face, start, rate, folds, .. } = self {
            for (fold, u) in folds.iter().zip([*start, start + rate * face.width]) {
                if *fold && (at[0] - u).abs() <= half {
                    return [u, at[1]];
                }
            }
        }
        at
    }

    /// Where a point of the sheet is. Past a face's end it is round the corner, where the next face would have it. Maps are
    /// read `before` metres in front of a wall.
    pub fn stand(&self, [u, v]: [f32; 2], before: f32) -> Stand {
        match self {
            Chart::Floor => Stand { place: [u, 0.0, v], ground: [u, v], along: u, up: 0.0 },
            Chart::Wall { face, out, start, rate, round, folds } => {
                let along = (u - start) * rate;
                let foot = [face.foot[0], face.foot[2]];
                let past = [(-along).max(0.0), (along - face.width).max(0.0)];
                let side = if past[0] > 0.0 { 0 } else { 1 };
                let end = [0.0, face.width][side];
                let on = |s: f32| [0, 1].map(|i| foot[i] + face.along[i] * s);
                let (p, ground) = match round[side] {
                    Some(way) if past[side] > 0.0 => {
                        let on_past = if folds[side] { 0.0 } else { past[side] };
                        // the wall round the corner looks back over this one, or on past its end
                        let ahead = if side == 0 { 1.0 } else { -1.0 };
                        let inside = face.ends[side] == End::Corner;
                        let looks = face
                            .along
                            .map(|x| if inside { x * ahead } else { -x * ahead });
                        let corner = on(end);
                        let far = if inside { on_past.max(before) } else { on_past };
                        ([0, 1].map(|i| corner[i] + way[i] * on_past), [0, 1].map(|i| corner[i] + way[i] * far + looks[i] * before))
                    }
                    _ => {
                        // near an inside corner both walls read the one place before it
                        let lo = if face.ends[0] == End::Corner { before } else { f32::NEG_INFINITY };
                        let hi = if face.ends[1] == End::Corner { face.width - before } else { f32::INFINITY };
                        let s = if lo <= hi { along.max(lo).min(hi) } else { face.width * 0.5 };
                        let front = on(s);
                        (on(along), [0, 1].map(|i| front[i] + out[i] * before))
                    }
                };
                Stand {
                    place: [p[0], -v, p[1]],
                    ground,
                    along,
                    up: -v - face.foot[1],
                }
            }
            Chart::Column { column, girth, corners, .. } => {
                let along = u.rem_euclid(*girth);
                let i = corners
                    .partition_point(|x| *x <= along)
                    .clamp(1, column.outline.len())
                    - 1;
                let (a, b) = (column.outline[i], column.outline[(i + 1) % column.outline.len()]);
                let t = (along - corners[i]) / (corners[i + 1] - corners[i]).max(1e-6);
                let p = [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
                let l = p[0].hypot(p[1]).max(1e-6);
                let foot = [column.foot[0], column.foot[2]];
                Stand {
                    place: [foot[0] + p[0], -v, foot[1] + p[1]],
                    ground: [0, 1].map(|k| foot[k] + p[k] * (1.0 + before / l)),
                    along,
                    up: -v - column.foot[1],
                }
            }
        }
    }

    /// The two ways of the sheet in the world, `u` and `v`; a column's where `along` is.
    pub fn ways(&self, along: f32) -> [V3; 2] {
        match self {
            Chart::Floor => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            Chart::Wall { face, .. } => [[face.along[0], 0.0, face.along[1]], [0.0, -1.0, 0.0]],
            Chart::Column { column, corners, .. } => {
                let i = corners
                    .partition_point(|x| *x <= along)
                    .clamp(1, column.outline.len())
                    - 1;
                let (a, b) = (column.outline[i], column.outline[(i + 1) % column.outline.len()]);
                let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
                [[(b[0] - a[0]) / l, 0.0, (b[1] - a[1]) / l], [0.0, -1.0, 0.0]]
            }
        }
    }
}
