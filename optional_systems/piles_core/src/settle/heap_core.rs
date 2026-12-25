use crate::shape::solid::Solid;
use crate::{HeapShape, Surroundings};

const ROUND: usize = 18;
// how much of the heap's height the mound fills, leaving the rest to the pieces on it
const FILLS: f32 = 0.7;

/// The plain mound inside a tall pile, where it lies.
#[derive(Debug, Clone)]
pub struct HeapCore {
    pub solid: Solid,
}

impl HeapCore {
    pub fn new(heap: &HeapShape, surroundings: &Surroundings) -> HeapCore {
        let mut solid = Solid::default();
        // from edge to edge over the crest, or from the middle out
        let steps: Vec<f32> = if heap.is_banked() { vec![-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0] } else { vec![0.0, 0.25, 0.5, 0.75, 1.0] };
        let mut rows: Vec<Vec<u32>> = vec![];
        for s in &steps {
            let row = (0..=ROUND)
                .map(|k| {
                    let round = k as f32 / ROUND as f32;
                    let mut at = heap.place(s.abs(), round, if *s < 0.0 { -1.0 } else { 1.0 });
                    for wall in &surroundings.walls {
                        let normal = wall.normal();
                        let [_, _, front] = wall.coords([at[0], surroundings.ground_at(at[0], at[1]), at[1]]);
                        if front < 0.0 && normal[1].abs() < 0.5 {
                            at = [at[0] - normal[0] * front, at[1] - normal[2] * front];
                        }
                    }
                    let ground = surroundings.ground_at(at[0], at[1]);
                    let mut y = ground + if s.abs() >= 1.0 { 0.0 } else { FILLS * heap.limit(at) };
                    if let Some((lo, hi)) = surroundings.bounds {
                        at = [at[0].clamp(lo[0], hi[0].max(lo[0])), at[1].clamp(lo[2], hi[2].max(lo[2]))];
                        y = y.min(hi[1]);
                    }
                    let buried = surroundings
                        .avoid
                        .iter()
                        .any(|x| x.contains([at[0], x.centre[1], at[1]], 0.0));
                    solid.point([at[0], if buried { ground } else { y }, at[1]], 0.0)
                })
                .collect();
            rows.push(row);
        }
        for pair in rows.windows(2) {
            for k in 0..ROUND {
                let corners = [pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]];
                let middle = solid.points[corners[0] as usize];
                solid.polygon(&corners, [middle[0], middle[1] - 1000.0, middle[2]]);
            }
        }
        for face in &mut solid.faces {
            face.smooth = true;
        }
        // a flat mound is none
        let flat = solid
            .points
            .iter()
            .all(|p| p[1] <= surroundings.ground_at(p[0], p[2]) + 1e-4);
        if flat {
            solid.faces.clear();
        }
        HeapCore { solid }
    }
}
