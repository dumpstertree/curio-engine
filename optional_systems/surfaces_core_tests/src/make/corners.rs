#[cfg(test)]
mod tests {
    use crate::checks::{apart, only_face, room};
    use surfaces_core::{End, Face, Look, Picture, Place, STARTING_POINTS, Surface, SurfaceFile, SurfaceOptions};

    // how much more two columns of texels differ than columns side by side elsewhere usually do
    fn seam(a: &Picture, x: u32, b: &Picture, y: u32) -> f32 {
        let differ = |a: &Picture, x: u32, b: &Picture, y: u32| {
            (0..a.height)
                .map(|v| apart(a.get(x, v), b.get(y, v)) as f32)
                .sum::<f32>()
                / a.height as f32
        };
        let usual: f32 = (0..a.width - 1)
            .map(|x| differ(a, x, a, x + 1))
            .sum::<f32>()
            / (a.width - 1) as f32;
        // a joint that happens to run there is no seam: it is the most any two columns differ
        let most: f32 = (0..a.width - 1)
            .map(|x| differ(a, x, a, x + 1))
            .fold(0.0, f32::max);
        let here = differ(a, x, b, y);
        if here <= most { (here / usual.max(1.0)).min(3.0) } else { here / most.max(1.0) * 10.0 }
    }

    #[test]
    fn walls_run_on_round_an_inside_corner() {
        // rooms at odd places and sizes, straight and turned, so no corner falls on a joint
        for (name, text) in STARTING_POINTS {
            let mut sum = 0.0;
            for k in 0..6 {
                let mut place = room(4.0 + k as f32 * 0.0625 * 7.0, 3.0);
                let on = [k as f32 * 3.4375, k as f32 * 1.1875];
                for face in &mut place.faces {
                    face.foot[0] += on[0];
                    face.foot[2] += on[1];
                }
                let s = Surface::new(&SurfaceFile::read(text).0, &place, &SurfaceOptions { age: Some(1.0), ..Default::default() });
                let faces: Vec<Picture> = (0..4).map(|i| only_face(&s, i, Look::Real)).collect();
                for i in 0..4 {
                    let (a, b) = (&faces[i], &faces[(i + 1) % 4]);
                    // the way `u` runs decides which side of the picture is the wall's left
                    let right = |i: usize| if i < 2 { true } else { false };
                    let (x, y) = (if right(i) { a.width - 1 } else { 0 }, if right((i + 1) % 4) { 0 } else { b.width - 1 });
                    let seam = seam(a, x, b, y);
                    assert!(seam < 10.0, "{name}: corner {i} of room {k}: {seam}");
                    sum += seam;
                }
            }
            assert!(sum / 24.0 < 1.5, "{name}: {}", sum / 24.0);
        }
    }

    #[test]
    fn a_piece_that_goes_round_a_corner_is_one_piece() {
        for turn in [0.0f32, 0.5, 2.0] {
            let (sin, cos) = turn.sin_cos();
            let spin = |p: [f32; 2]| [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos];
            let mut place = room(5.3, 3.0);
            for face in &mut place.faces {
                let foot = spin([face.foot[0], face.foot[2]]);
                (face.foot[0], face.foot[2]) = (foot[0], foot[1]);
                face.along = spin(face.along);
            }
            let file = SurfaceFile::read("age: 1\npattern: { kind: slabs, size: [1.1, 0.6] }\nlayers: [{ id: gone, type: missing, amount: 0.4, size: 1 }]").0;
            let s = Surface::new(&file, &place, &SurfaceOptions { texels: 64.0, ..Default::default() });
            let (mut same, mut all) = (0, 0);
            for i in 0..4 {
                for k in 0..40 {
                    let up = 0.05 + k as f32 * 0.07;
                    let a = s.face_at(i, 5.3 - 0.02, up).unwrap();
                    let b = s.face_at((i + 1) % 4, 0.02, up).unwrap();
                    all += 1;
                    same += match (&a.piece, &b.piece) {
                        (Some(a), Some(b)) => (a.key == b.key || (a.edge.abs() < 0.1 && b.edge.abs() < 0.1)) as i32,
                        (None, None) => 1,
                        // one of each only where they are two pieces
                        _ => (a.colour.mix(b.colour, 0.5) != a.colour && turn > 0.0 && k % 9 == 0) as i32,
                    };
                }
            }
            assert!(same * 100 >= all * 93, "turned {turn}: {same} of {all}");
        }
    }

    #[test]
    fn faces_side_by_side_are_one_wall_whichever_is_made() {
        for (name, text) in STARTING_POINTS {
            let file = SurfaceFile::read(text).0;
            let options = SurfaceOptions { age: Some(0.8), ..Default::default() };
            let whole = Place {
                faces: vec![Face::new([0.0; 3], [1.0, 0.0], 8.0, 3.0)],
                ..Default::default()
            };
            let halves = Place {
                faces: vec![Face::new([0.0; 3], [1.0, 0.0], 3.4375, 3.0), Face::new([3.4375, 0.0, 0.0], [1.0, 0.0], 8.0 - 3.4375, 3.0)],
                ..Default::default()
            };
            let whole = only_face(&Surface::new(&file, &whole, &options), 0, Look::Real);
            let s = Surface::new(&file, &halves, &options);
            let (a, b) = (only_face(&s, 0, Look::Real), only_face(&s, 1, Look::Real));
            for y in 0..whole.height {
                for x in 0..whole.width {
                    let part = if x < a.width { a.get(x, y) } else { b.get(x - a.width, y) };
                    assert_eq!(whole.get(x, y), part, "{name} at {x} {y}");
                }
            }
        }
    }

    #[test]
    fn walls_that_face_each_other_are_not_alike() {
        let s = Surface::new(&crate::checks::starter("Slabs"), &room(8.0, 3.0), &SurfaceOptions { age: Some(1.0), ..Default::default() });
        let gone = |face: usize| -> Vec<bool> {
            (0..800)
                .map(|k| {
                    s.face_at(face, (k % 40) as f32 * 0.2, (k / 40) as f32 * 0.15)
                        .unwrap()
                        .is_paved()
                })
                .collect()
        };
        let walls: Vec<Vec<bool>> = (0..4).map(gone).collect();
        for i in 1..4 {
            let differ = walls[0]
                .iter()
                .zip(&walls[i])
                .filter(|x| x.0 != x.1)
                .count();
            assert!(differ > 60, "{differ}");
        }
        assert_eq!(room(1.0, 1.0).faces[0].ends, [End::Corner; 2]);
    }
}
