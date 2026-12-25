#[cfg(test)]
mod tests {
    use plants_core::{GrowOptions, Picture, PlantFile, grow};

    #[test]
    fn leaves_are_cut_out_of_the_picture_and_no_leaf_is_there_twice() {
        let text = "layers:\n  - id: t\n    type: trunk\n    layers:\n      - { id: l, type: leaf, count: 3, from: 0.5, two_sided: false }\n      - { id: d, type: leaf, count: 3, from: 0.5 }\n";
        let grown = grow(&PlantFile::read(text).0, &GrowOptions::seed(1));
        let level = &grown.levels[0];
        let tris = |name: &str| level.stats.layer_triangles[grown.layers.iter().position(|x| x == name).unwrap()];
        assert_eq!(tris("d"), tris("l"));
        let sided = |name: &str| grown.foliage[grown.layers.iter().position(|x| x == name).unwrap()].two_sided;
        assert!(sided("d") && !sided("l"));
        assert!(grown.picture.rgba.chunks(4).any(|p| p[3] == 0) && grown.picture.rgba.chunks(4).any(|p| p[3] == 255));
    }

    #[test]
    fn bark_and_what_grows_on_it_sway_together() {
        let twig = "type: branch, count: 5, from: 0.2, length: 1";
        let text = format!("layers:\n  - id: t\n    type: trunk\n    length: 3\n    layers:\n      - {{ id: b, {twig}, layers: [{{ id: w, {twig}, layers: [{{ id: l, type: leaf, count: 9, stalk: 0 }}] }}] }}\n");
        let grown = grow(&PlantFile::read(&text).0, &GrowOptions::seed(1));
        let level = &grown.levels[0];
        let of = |name: &str| grown.layers.iter().position(|x| x == name).unwrap() as u16;
        let away = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        // each leaf's foot, by the bark nearest it
        let mut feet = 0;
        for leaf in level
            .leaves
            .vertices
            .iter()
            .filter(|v| v.layer == of("l") && v.wind[2] < 1e-3)
        {
            let near = level
                .bark
                .vertices
                .iter()
                .filter(|v| v.layer == of("w"))
                .min_by(|a, b| away(a.position, leaf.position).total_cmp(&away(b.position, leaf.position)))
                .unwrap();
            let gap = away(near.position, leaf.position);
            assert_eq!(near.wind[3], leaf.wind[3], "a leaf and its twig keep different time");
            assert!((near.wind[1] - leaf.wind[1]).abs() < 0.05 + gap, "{:?} {:?} {gap}", near.wind, leaf.wind);
            feet += 1;
        }
        assert!(feet > 20, "{feet}");
        // the trunk does not swing, so what grows from it starts still
        assert!(
            level
                .bark
                .vertices
                .iter()
                .filter(|v| v.layer == of("t"))
                .all(|v| v.wind[1] == 0.0 && (v.position[1] > 0.0 || v.wind[0] == 0.0))
        );
        assert!(
            level
                .bark
                .vertices
                .iter()
                .any(|v| v.layer == of("b") && v.wind[1] == 0.0)
        );
    }

    #[test]
    fn leaves_say_how_deep_in_the_crown_they_are_and_bark_lets_no_light_through() {
        let text = "wind: 1.4\nstiff: 0.2\nlayers:\n  - id: t\n    type: trunk\n    layers:\n      - { id: l, type: cluster, count: 60, form: card, through: 0.9, wrap: 0.1, sheen: 0.4, inner_dark: 0.7, through_tint: \"00ff00\" }\n";
        let (plant, fixes) = PlantFile::read(text);
        assert!(fixes.is_empty(), "{fixes:?}");
        let grown = grow(&plant, &GrowOptions::seed(1));
        let oak = plants_core::STARTING_POINTS[0].1;
        let inner: Vec<f32> = grow(&PlantFile::read(oak).0, &GrowOptions::seed(1)).levels[0]
            .leaves
            .vertices
            .iter()
            .map(|v| v.inner)
            .collect();
        assert!(inner.iter().all(|x| (0.0..=1.0).contains(x)));
        let (least, most) = (inner.iter().cloned().fold(1.0, f32::min), inner.iter().cloned().fold(0.0, f32::max));
        assert!(least < 0.05 && most > 0.4, "{least} to {most}");
        let l = grown.foliage[1];
        assert_eq!([l.through, l.wrap, l.sheen, l.inner_dark], [0.9, 0.1, 0.4, 0.7]);
        assert_eq!(l.through_tint.hex(), "00ff00");
        assert_eq!((grown.bark.through, grown.bark.wind, grown.bark.stiffness), (0.0, l.wind, l.stiffness));
        assert_eq!((l.wind, l.stiffness), (1.4, 0.2));
    }

    #[test]
    fn a_picture_of_the_artists_is_used_for_a_leaf() {
        let text = "layers:\n  - id: t\n    type: trunk\n    layers:\n      - { id: l, type: leaf, count: 3, from: 0.5, outline: maple.png }\n";
        let mut own = Picture::new(4, 4);
        own.rgba.fill(255);
        let options = GrowOptions {
            seed: 1,
            pictures: vec![("maple.png".to_string(), own)],
            ..Default::default()
        };
        let grown = grow(&PlantFile::read(text).0, &options);
        assert!(!grown.levels[0].leaves.is_empty());
    }

    #[test]
    fn every_layer_type_and_form_grows_something() {
        let text = r#"
crown: { outline: drawn }
moss: 0.8
ground_colour: "807060"
bark: { style: plates }
layers:
  - id: t
    type: trunk
    flare: 1
    knots: 2
    lumps: 0.5
    flat_shaded: true
    layers:
      - { id: r, type: root, count: 4, from: 0, to: 0.05, angle: 100, length: 1.5, width: 0.1, arch: 0.3 }
      - { id: f1, type: frond, count: 2, blade: whole, split: 0.5 }
      - { id: f2, type: frond, count: 2 }
      - { id: b1, type: bloom, count: 3, form: flower }
      - { id: b2, type: bloom, count: 3, form: ball }
      - { id: b3, type: bloom, count: 3, form: cone }
      - { id: b4, type: bloom, count: 3, form: bell }
      - { id: b5, type: bloom, count: 3, form: catkin }
      - { id: c1, type: cluster, count: 3, form: card }
      - { id: c2, type: cluster, count: 3, form: dome }
      - { id: c3, type: cluster, count: 3, form: facets }
      - { id: m, type: mesh, count: 2, model: lantern.glb }
      - { id: br, type: branch, count: 4, break_chance: 1, fork_chance: 1 }
"#;
        let (plant, fixes) = PlantFile::read(text);
        assert!(fixes.is_empty(), "{fixes:?}");
        let grown = grow(&plant, &GrowOptions::seed(1));
        let stats = &grown.levels[0].stats;
        for (i, id) in grown.layers.iter().enumerate() {
            if id != "m" {
                assert!(stats.layer_triangles[i] > 0, "{id} grew nothing");
            }
        }
        assert!(
            grown
                .models
                .iter()
                .any(|m| m.layer == "m" && m.model == "lantern.glb")
        );
    }
}
