#[cfg(test)]
mod tests {
    use plants_core::{GrowOptions, Picture, PlantFile, grow};

    #[test]
    fn leaves_are_cut_out_of_the_picture_and_two_sided_leaves_have_backs() {
        let text = "layers:\n  - id: t\n    type: trunk\n    layers:\n      - { id: l, type: leaf, count: 3, from: 0.5, two_sided: false }\n      - { id: d, type: leaf, count: 3, from: 0.5 }\n";
        let grown = grow(&PlantFile::read(text).0, &GrowOptions::seed(1));
        let level = &grown.levels[0];
        let tris = |name: &str| level.stats.layer_triangles[grown.layers.iter().position(|x| x == name).unwrap()];
        assert_eq!(tris("d"), tris("l") * 2);
        assert!(grown.picture.rgba.chunks(4).any(|p| p[3] == 0) && grown.picture.rgba.chunks(4).any(|p| p[3] == 255));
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
