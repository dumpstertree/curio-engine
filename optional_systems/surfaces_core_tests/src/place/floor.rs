#[cfg(test)]
mod tests {
    use crate::checks::{faces_its_normals, starter, triangles};
    use placement_core::sample_space;
    use surfaces_core::{Floor, Place, Surface, SurfaceOptions};

    #[test]
    fn all_open_ground_is_covered_once() {
        for name in ["Hills", "Connected rooms", "Street"] {
            let space = sample_space(name).unwrap();
            let floors = Floor::of_space(&space);
            for i in 0..space.squares() {
                let at = space.centre(i);
                let over = floors
                    .iter()
                    .filter(|x| (0..2).all(|k| x.min[k] < at[k] && at[k] < x.max[k]))
                    .count();
                assert_eq!(over, space.is_open(i) as usize, "{name} {at:?}");
            }
            assert!(floors.len() < space.squares() / 8, "{name}: {}", floors.len());
        }
    }

    #[test]
    fn a_floor_goes_up_and_down_with_its_space() {
        let space = sample_space("Hills").unwrap();
        let s = Surface::new(&starter("Bare earth"), &Place::of_space(space.clone(), 0.0), &SurfaceOptions { texels: 4.0, lift: 0.01, ..Default::default() });
        let made = s.make_all();
        faces_its_normals(&made);
        let mut highest = 0.0f32;
        for (_, t) in triangles(&made) {
            for (p, ..) in t {
                assert!((p[1] - 0.01 - space.height_at([p[0], p[2]])).abs() < 1e-3);
                highest = highest.max(p[1]);
            }
        }
        assert!(highest > 3.0);
    }
}
