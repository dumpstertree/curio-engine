#[cfg(test)]
mod tests {
    use crate::checks::{floor, only_face, only_floor, room, starter, surface};
    use placement_core::Space;
    use surfaces_core::{Look, Place, STARTING_POINTS, Surface, SurfaceFile, SurfaceOptions};

    #[test]
    fn at_agrees_with_what_is_drawn() {
        let place = room(4.0, 3.0);
        for (name, text) in STARTING_POINTS {
            let s = Surface::new(&SurfaceFile::read(text).0, &place, &SurfaceOptions::default());
            let (drawn, wall) = (only_floor(&s, Look::Real), only_face(&s, 1, Look::Real));
            for k in 0..400u32 {
                let (x, y) = (k * 37 % drawn.width, k * 91 % drawn.height);
                let at = [(x as f32 + 0.5) / 16.0, (y as f32 + 0.5) / 16.0];
                let [r, g, b, _] = drawn.get(x, y);
                assert_eq!(s.floor_at(at).colour.bytes(), [r, g, b], "{name} at {at:?}");
                assert_eq!(s.at([at[0], 0.0, at[1]]).colour.bytes(), [r, g, b]);

                let (x, y) = (k * 37 % wall.width, k * 91 % wall.height);
                let up = 3.0 - (y as f32 + 0.5) / 16.0;
                let [r, g, b, _] = wall.get(x, y);
                let along = (x as f32 + 0.5) / 16.0;
                assert_eq!(s.face_at(1, along, up).unwrap().colour.bytes(), [r, g, b], "{name}");
                // the face from its place in the world
                if up > 0.1 {
                    assert_eq!(s.at(place.faces[1].place(along, up, 0.0)).colour.bytes(), [r, g, b], "{name}");
                }
            }
        }
    }

    #[test]
    fn it_answers_for_every_spot() {
        let s = surface(
            "age: 1\npattern: { kind: slabs }\nlayers: [{ id: gone, type: missing, amount: 0.5, size: 3, spill: 0 }, { id: wet, type: stain, amount: 0.4 }]",
            &floor(12.0),
            &SurfaceOptions::default(),
        );
        let (mut gone, mut there) = (0, 0);
        for k in 0..900 {
            let at = s.floor_at([(k % 30) as f32 * 0.4, (k / 30) as f32 * 0.4]);
            assert_eq!(at.layers.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["gone", "wet"]);
            assert_eq!(at.is_paved(), at.broken < 1.0);
            assert_eq!(at.amount("gone"), at.broken);
            if at.is_paved() {
                there += 1;
            } else {
                gone += 1;
                assert!(at.height < 0.0);
            }
        }
        assert!(gone > 100 && there > 100, "{gone} {there}");
        // nonsense is answered too
        assert!(s.floor_at([f32::NAN, f32::INFINITY]).height.is_finite());
        assert_eq!(s.floor_at([0.0; 2]).amount("nonsense"), 0.0);
    }

    #[test]
    fn a_seed_changes_everything_and_the_same_one_nothing() {
        let file = starter("Slabs");
        let make = |seed| only_floor(&Surface::new(&file, &floor(8.0), &SurfaceOptions::seed(seed)), Look::Real);
        assert_eq!(make(3), make(3));
        assert_ne!(make(3), make(4));
    }

    #[test]
    fn changing_one_layer_leaves_the_others_as_they_were() {
        let file = starter("Slabs");
        let place = floor(8.0);
        let seen = |file: &SurfaceFile, id: &str| {
            let i = file.layers.iter().position(|x| x.id == id).unwrap();
            only_floor(&Surface::new(file, &place, &SurfaceOptions::default()), Look::Layer(i))
        };
        let mut other = file.clone();
        other.layers.retain(|x| x.id != "grime");
        other.layers[1]
            .settings
            .insert("amount".to_string(), surfaces_core::Setting::Number(0.9));
        for id in ["moss", "gone", "chips"] {
            assert_eq!(seen(&file, id), seen(&other, id), "{id}");
        }
        assert_ne!(seen(&file, "cracks"), seen(&other, "cracks"));
    }

    #[test]
    fn about_as_much_is_gone_as_asked() {
        for kind in ["slabs", "tiles", "bricks", "cobbles"] {
            for amount in [0.0, 0.2, 0.5, 0.8, 1.0] {
                let s = surface(
                    &format!("age: 1\npattern: {{ kind: {kind} }}\nlayers: [{{ id: gone, type: missing, amount: {amount}, size: 4 }}]"),
                    &floor(1.0),
                    &SurfaceOptions { texels: 1.0, ..Default::default() },
                );
                let n = 100;
                let gone = (0..n * n)
                    .filter(|k| {
                        !s.floor_at([(k % n) as f32 * 1.7, (k / n) as f32 * 1.7])
                            .is_paved()
                    })
                    .count() as f32
                    / (n * n) as f32;
                assert!((gone - amount).abs() < 0.05, "{kind}: {gone} of {amount}");
            }
        }
    }

    #[test]
    fn a_large_part_is_cut_over_pictures_without_a_seam() {
        let file = starter("Bricks");
        let place = floor(24.0);
        let whole = Surface::new(&file, &place, &SurfaceOptions::default());
        let small = Surface::new(&file, &place, &SurfaceOptions { largest: 200, ..Default::default() });
        let made = small.make_all();
        assert!(made.sheets.len() > 3);
        // read back through the mesh, every texel is the one the whole has
        let drawn = only_floor(&whole, Look::Real);
        let mut seen = 0;
        for sheet in &made.sheets {
            assert!(sheet.picture.width <= 200 && sheet.picture.height <= 200);
            for quad in sheet.vertices.chunks(4) {
                let (a, c) = (quad[0], quad[2]);
                let size = [c.position[0] - a.position[0], c.position[2] - a.position[2]].map(|x| (x * 16.0).round() as u32);
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        let t = [(x as f32 + 0.5) / size[0] as f32, (y as f32 + 0.5) / size[1] as f32];
                        let uv = [0, 1].map(|i| a.uv[i] + (c.uv[i] - a.uv[i]) * t[i]);
                        let at = [(a.position[0] * 16.0).round() as u32 + x, (a.position[2] * 16.0).round() as u32 + y];
                        assert_eq!(sheet.picture.sample(uv), drawn.get(at[0], at[1]));
                        seen += 1;
                    }
                }
            }
        }
        assert_eq!(seen, 384 * 384);
    }

    #[test]
    fn it_takes_any_texel_size() {
        for texels in [0.0, 0.3, 3.3, 16.0, 40.0, f32::NAN] {
            let s = Surface::new(&starter("Slabs"), &room(1.3, 1.1), &SurfaceOptions { texels, ..Default::default() });
            assert_eq!(s.make_all().sheets.len(), 1, "{texels}");
        }
        let space = Space::new(0, 0, 1.0);
        assert!(
            Surface::new(&starter("Slabs"), &Place::of_space(space, 2.0), &SurfaceOptions::default())
                .make_all()
                .sheets
                .is_empty()
        );
    }
}
