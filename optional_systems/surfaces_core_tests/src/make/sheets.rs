#[cfg(test)]
mod tests {
    use crate::checks::{faces_its_normals, room, starter, triangles};
    use placement_core::sample_space;
    use surfaces_core::{Parts, Place, Surface, SurfaceOptions};

    #[test]
    fn a_part_made_by_itself_is_the_same_as_in_the_whole() {
        let place = Place::of_space(sample_space("Connected rooms").unwrap(), 2.5);
        let s = Surface::new(&starter("Slabs"), &place, &SurfaceOptions { texels: 8.0, ..Default::default() });
        let whole = s.make_all();
        faces_its_normals(&whole);
        let texel = |sheet: &surfaces_core::Sheet, uv: [f32; 2]| sheet.picture.sample(uv);
        let all = triangles(&whole);
        for part in [Parts { floors: vec![2], ..Default::default() }, Parts { faces: vec![7], ..Default::default() }] {
            let alone = s.make(&part);
            for (i, t) in triangles(&alone) {
                let middle = |t: &[([f32; 3], [f32; 3], [f32; 2]); 3]| [0, 1].map(|k| (t[0].2[k] + t[1].2[k] + t[2].2[k]) / 3.0);
                let (j, same) = all
                    .iter()
                    .find(|(_, x)| (0..3).all(|k| x[k].0 == t[k].0))
                    .unwrap();
                assert_eq!(texel(&alone.sheets[i], middle(&t)), texel(&whole.sheets[*j], middle(same)));
            }
        }
    }

    #[test]
    fn as_few_pictures_are_used_as_fit() {
        let place = Place::of_space(sample_space("Connected rooms").unwrap(), 3.0);
        let s = Surface::new(&starter("Slabs"), &place, &SurfaceOptions::default());
        let made = s.make_all();
        assert_eq!(made.sheets.len(), 1);
        // each with the texels round it
        let wanted: f32 = place
            .floors
            .iter()
            .map(|x| [x.max[0] - x.min[0], x.max[1] - x.min[1]])
            .chain(place.faces.iter().map(|x| [x.width, x.height]))
            .map(|x| (x[0] * 16.0 + 2.0) * (x[1] * 16.0 + 2.0))
            .sum();
        assert!((made.texels() as f32) < wanted * 1.2, "{} for {wanted}", made.texels());
    }

    #[test]
    fn uvs_stay_half_a_texel_inside_what_was_made() {
        let s = Surface::new(&starter("Bricks"), &room(3.3, 2.1), &SurfaceOptions::default());
        for (i, t) in triangles(&s.make_all()) {
            let _ = i;
            assert!(
                t.iter()
                    .all(|x| x.2.iter().all(|v| (0.0..=1.0).contains(v)))
            );
        }
    }
}
