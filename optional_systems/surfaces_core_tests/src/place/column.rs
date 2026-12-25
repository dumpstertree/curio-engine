#[cfg(test)]
mod tests {
    use crate::checks::{faces_its_normals, starter, triangles};
    use surfaces_core::{Band, Column, Place, Surface, SurfaceOptions};

    fn pillar() -> Column {
        // eight sided, a wide foot under a shaft that widens to its top
        let outline = [[0.9, 0.0], [0.77, 0.77], [0.0, 0.9], [-0.77, 0.77], [-0.9, 0.0], [-0.77, -0.77], [0.0, -0.9], [0.77, -0.77]];
        Column {
            foot: [10.0, 1.0, -4.0],
            outline: outline.to_vec(),
            bands: vec![Band { y: [0.0, 0.2], scale: [1.0, 1.0] }, Band { y: [0.2, 3.8], scale: [0.4, 0.5] }],
            ..Default::default()
        }
    }

    #[test]
    fn a_column_is_made_all_round_and_looks_outward() {
        let place = Place { columns: vec![pillar()], ..Default::default() };
        for over in [false, true] {
            let s = Surface::new(&starter("Bricks"), &place, &SurfaceOptions { over, lift: 0.02, age: Some(1.0), ..Default::default() });
            let made = s.make_all();
            faces_its_normals(&made);
            let mut quarters = [false; 4];
            for (_, t) in triangles(&made) {
                for (p, n, uv) in t {
                    let (dx, dz) = (p[0] - 10.0, p[2] + 4.0);
                    assert!((0.35..1.2).contains(&dx.hypot(dz)) && (0.999..=4.801).contains(&p[1]), "{p:?}");
                    assert!(dx * n[0] + dz * n[2] > 0.0);
                    assert!(uv.iter().all(|x| (0.0..=1.0).contains(x)));
                    quarters[(dx > 0.0) as usize + 2 * (dz > 0.0) as usize] = true;
                }
            }
            assert_eq!(quarters, [true; 4]);
        }
    }

    #[test]
    fn a_column_of_nonsense_is_left_out_and_said() {
        let bad = Column {
            bands: vec![Band { y: [1.0, f32::NAN], scale: [1.0; 2] }],
            ..pillar()
        };
        let place = Place { columns: vec![bad, pillar()], ..Default::default() };
        let s = Surface::new(&starter("Bricks"), &place, &SurfaceOptions::default());
        assert!(s.fixes.iter().any(|x| x.at == "columns/0"));
        assert!(s.column_at(0, 0.0, 1.0).is_none() && s.column_at(1, 0.0, 1.0).is_some() && s.column_at(2, 0.0, 1.0).is_none());
        assert_eq!(s.make_all().sheets.len(), 1);
    }

    #[test]
    fn a_place_on_a_column_is_found_in_the_world() {
        let place = Place { columns: vec![pillar()], ..Default::default() };
        let s = Surface::new(&starter("Bricks"), &place, &SurfaceOptions::default());
        // the middle of the side toward +x, half way up the shaft
        let shaft = 0.9 * 0.45;
        let here = s.at([10.0 + shaft, 3.0, -4.0 + 0.001]);
        assert!(here.piece.is_none_or(|x| x.middle[1] > 1.5), "{here:?}");
        assert_ne!(here, s.floor_at([10.0 + shaft, -4.0]));
    }
}
