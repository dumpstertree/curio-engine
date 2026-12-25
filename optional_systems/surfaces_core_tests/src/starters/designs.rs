//! hall_proto's floors and walls as designs: what its `paving.yaml` and `wear.yaml` say, field by field.
#[cfg(test)]
mod tests {
    use crate::checks::{file, mean, only_face, only_floor, room};
    use placement_core::Space;
    use std::sync::Arc;
    use surfaces_core::{Look, Place, Spot, Surface, SurfaceFile, SurfaceOptions};

    const PLACES: [&str; 6] = ["crypt", "chapel", "prison", "throne", "sewer", "catacombs"];

    fn design(name: &str) -> SurfaceFile {
        file(&std::fs::read_to_string(format!("{}/designs/{name}.surface", env!("CARGO_MANIFEST_DIR"))).unwrap())
    }

    // a room 16 m wide with walls 6 m high, wet along its first wall, with a lamp on its third
    fn hall() -> Place {
        let mut space = Space::new(16, 16, 1.0);
        space.maps.insert(
            "wet".to_string(),
            (0..256)
                .map(|i| if i / 16 < 4 { 1.0 } else { 0.0 })
                .collect(),
        );
        let mut place = room(16.0, 6.0);
        place.space = Some(Arc::new(space));
        place.faces[2].spots.push(Spot::new("lamp", 8.0, 2.5));
        place
    }

    #[test]
    fn its_six_floors_can_be_made() {
        for name in PLACES {
            let file = design(&format!("{name}_floor"));
            let s = Surface::new(&file, &hall(), &SurfaceOptions::default());
            assert!(s.fixes.is_empty(), "{name}: {:?}", s.fixes);
            let floor = only_floor(&s, Look::Real);
            assert!(floor.rgba.chunks(4).all(|x| x[3] == 255), "a floor has no holes");
            // `bare` and `loose`, over a floor large enough to tell
            let gone = (0..10_000)
                .filter(|k| {
                    !s.floor_at([(k % 100) as f32 * 1.3, (k / 100) as f32 * 1.3])
                        .is_paved()
                })
                .count() as f32
                / 10_000.0;
            let (bare, loose) = (file.layers[2].number("amount"), file.layers[2].number("single"));
            let wanted = bare + (1.0 - bare) * loose;
            assert!((gone - wanted).abs() < 0.08, "{name}: {gone} of {wanted}");
            // `cracks`, `grime`, `veins` and the band along the walls
            assert_eq!(mean(&only_floor(&s, Look::Layer(0))) > 0.0, name != "prison");
            assert!(mean(&only_floor(&s, Look::Layer(1))) > 0.3);
            let border = file.pattern.number("border");
            if border > 0.0 {
                let own = file.pattern.colour("border_colour").bytes();
                let same = (0..64)
                    .filter(|k| {
                        let at = s.floor_at([0.2, 2.0 + *k as f32 * 0.2]);
                        let c = at.colour.bytes();
                        at.is_paved() && (0..3).all(|i| c[i].abs_diff(own[i]) < 40)
                    })
                    .count();
                assert!(same > 10, "{name}: {same}");
            }
        }
        assert!(design("throne_floor").pattern.number("veins") > 0.0 && design("chapel_floor").pattern.get("chequer").toggle());
    }

    #[test]
    fn its_walls_can_be_made() {
        for name in PLACES {
            let file = design(&format!("{name}_walls"));
            let s = Surface::new(&file, &hall(), &SurfaceOptions { over: true, lift: 0.012, ..Default::default() });
            assert!(s.fixes.is_empty(), "{name}: {:?}", s.fixes);
            let amount = |id: &str, face: usize| {
                let i = file.layers.iter().position(|x| x.id == id).unwrap();
                only_face(&s, face, Look::Layer(i))
            };
            // damp at the foot, rain from the top, cracks, soot over the lamp and moss that likes the wet
            let damp = amount("damp", 0);
            let row = |p: &surfaces_core::Picture, y: u32| (0..p.width).map(|x| p.get(x, y)[0] as f32).sum::<f32>() / p.width as f32;
            assert!(row(&damp, damp.height - 2) > 60.0 && row(&damp, 10) == 0.0, "{name}");
            let rain = amount("rain", 1);
            assert!(row(&rain, 2) > row(&rain, rain.height / 2), "{name}");
            assert!((0..4).any(|i| mean(&amount("cracks", i)) > 0.0), "{name}");
            assert!(mean(&amount("soot", 2)) > 0.0 && mean(&amount("soot", 1)) == 0.0, "{name}");
            assert!(mean(&amount("moss", 0)) > mean(&amount("moss", 2)), "{name}");
            assert!(mean(&amount("dirt", 0)) > 0.0, "{name}");
        }
    }
}
