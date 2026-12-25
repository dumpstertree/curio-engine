#[cfg(test)]
mod tests {
    use crate::checks::{faces_its_normals, starter, triangles};
    use placement_core::{Space, sample_space};
    use surfaces_core::{End, Face, Place, Surface, SurfaceOptions};

    #[test]
    fn walls_go_round_open_ground_and_look_at_it() {
        for space in [sample_space("Connected rooms").unwrap(), sample_space("Street").unwrap()] {
            let faces = Face::round_space(&space, 3.0);
            let open = |p: [f32; 3]| {
                space
                    .square_at([p[0], p[2]])
                    .is_some_and(|x| space.is_open(x))
            };
            for face in &faces {
                for k in 0..4 {
                    let along = face.width * (k as f32 + 0.5) / 4.0;
                    assert!(open(face.place(along, 0.0, 0.1)) && !open(face.place(along, 0.0, -0.1)), "{face:?}");
                }
                // round an inside corner is another wall, and past an outside one is open ground
                for (end, along) in [(face.ends[0], -0.1), (face.ends[1], face.width + 0.1)] {
                    match end {
                        End::Corner => assert!(!open(face.place(along, 0.0, 0.1))),
                        End::Turns => assert!(open(face.place(along, 0.0, 0.1)) && open(face.place(along, 0.0, -0.1))),
                        other => panic!("{other:?}"),
                    }
                }
            }
            // as long as the sides of the open squares
            let long: f32 = faces.iter().map(|x| x.width).sum();
            let sides = (0..space.squares())
                .filter(|i| space.is_open(*i))
                .map(|i| {
                    let [x, z] = space.centre(i);
                    [[0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]]
                        .iter()
                        .filter(|d| !open([x + d[0] * space.square * 1.1, 0.0, z + d[1] * space.square * 1.1]))
                        .count()
                })
                .sum::<usize>();
            assert!((long - sides as f32 * space.square).abs() < 0.01);
        }
    }

    #[test]
    fn faces_looking_every_way_come_out_facing_the_room() {
        for along in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [0.6, 0.8], [-0.8, 0.6]] {
            let face = Face::new([3.0, 0.5, 2.0], along, 4.0, 3.0);
            let out = face.out();
            let place = Place { faces: vec![face], ..Default::default() };
            let s = Surface::new(&starter("Bricks"), &place, &SurfaceOptions { lift: 0.1, ..Default::default() });
            let made = s.make_all();
            faces_its_normals(&made);
            for (_, t) in triangles(&made) {
                for (p, n, _) in t {
                    assert_eq!([n[0], n[2]], out);
                    let off = (p[0] - 3.0) * out[0] + (p[2] - 2.0) * out[1];
                    assert!((off - 0.1).abs() < 1e-4 && (0.499..=3.501).contains(&p[1]));
                }
            }
        }
    }

    #[test]
    fn a_face_of_nonsense_is_left_out_and_said() {
        let bad = [Face::new([f32::NAN, 0.0, 0.0], [1.0, 0.0], 1.0, 1.0), Face::new([0.0; 3], [3.0, 0.0], 1.0, 1.0), Face::new([0.0; 3], [1.0, 0.0], -1.0, 1.0)];
        let place = Place { faces: bad.to_vec(), ..Default::default() };
        let s = Surface::new(&starter("Bricks"), &place, &SurfaceOptions::default());
        assert_eq!(s.fixes.len(), 3);
        assert!(s.make_all().sheets.is_empty() && s.face_at(1, 0.0, 0.0).is_none());
        assert!(Face::round_space(&Space::new(0, 0, 1.0), 2.0).is_empty());
    }
}
