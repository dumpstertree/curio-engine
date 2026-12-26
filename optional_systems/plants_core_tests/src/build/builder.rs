#[cfg(test)]
mod tests {
    use plants_core::{Atlas, Builder, GrowOptions, Grower, Grown, Picture, PlantFile, PlantVertex, grow};

    fn away(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
    }

    fn alike(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| a[i] * b[i]).sum()
    }

    fn of_layer(grown: &Grown, name: &str) -> Vec<PlantVertex> {
        let layer = grown.layers.iter().position(|x| x == name).unwrap() as u16;
        let level = &grown.levels[0];
        level
            .bark
            .vertices
            .iter()
            .chain(&level.leaves.vertices)
            .filter(|v| v.layer == layer)
            .copied()
            .collect()
    }

    // a round crown of bunches (cards of five corners) and leaves (nine corners each)
    fn crown(soft_light: f32) -> Grown {
        let text = format!(
            "scale: 1\ncrown: {{ outline: round, height: 4, width: 6, base: 2 }}\nleaf: {{ soft_light: {soft_light} }}\nlayers:\n  - id: t\n    type: trunk\n    length: 4\n    layers:\n      - id: b\n        type: branch\n        count: 12\n        length: 3\n        layers:\n          - {{ id: c, type: cluster, count: 12, form: cross, cards: 2, size: 1.2, trim: 0 }}\n          - {{ id: l, type: leaf, count: 12 }}\n"
        );
        let (plant, fixes) = PlantFile::read(&text);
        assert!(fixes.is_empty(), "{fixes:?}");
        grow(&plant, &GrowOptions::seed(1))
    }

    #[test]
    fn a_soft_crown_faces_out_smoothly_across_its_leaves_and_bunches() {
        let grown = crown(1.0);
        let (bunches, leaves) = (of_layer(&grown, "c"), of_layer(&grown, "l"));
        let middle = [0.0, 4.0, 0.0];
        let all: Vec<(usize, &PlantVertex)> = bunches
            .iter()
            .enumerate()
            .map(|(i, v)| (i / 5, v))
            .chain(leaves.iter().enumerate().map(|(i, v)| (100_000 + i / 9, v)))
            .filter(|(_, v)| away(v.position, middle) > 1.0)
            .collect();
        let mut met = 0;
        for (i, (one, a)) in all.iter().enumerate() {
            for (other, b) in &all[i + 1..] {
                if one != other && away(a.position, b.position) < 0.05 {
                    assert!(alike(a.normal, b.normal) > 0.98, "{a:?} {b:?}");
                    met += 1;
                }
            }
            let out = [0, 1, 2].map(|k| a.position[k] - middle[k]);
            assert!(alike(a.normal, out) > 0.0, "{a:?} faces in");
        }
        assert!(met > 50, "only {met} corners touch");
        let differ = bunches
            .chunks(5)
            .filter(|x| x[1..].iter().any(|v| alike(v.normal, x[1].normal) < 0.98))
            .count();
        assert!(differ * 2 > bunches.len() / 5, "{differ} bunches of {} have corners that differ", bunches.len() / 5);
    }

    #[test]
    fn with_no_soft_light_each_card_has_its_own_normal() {
        let grown = crown(0.0);
        for card in of_layer(&grown, "c").chunks(5) {
            let edge = |k: usize| [0, 1, 2].map(|i| card[k].position[i] - card[0].position[i]);
            for v in card {
                assert_eq!(v.normal, card[0].normal);
                assert!(alike(v.normal, edge(1)).abs() < 1e-3 && alike(v.normal, edge(2)).abs() < 1e-3, "{card:?}");
            }
        }
    }

    #[test]
    fn soft_light_turns_leaves_and_bunches_of_a_crown_alone() {
        let own = "      - { id: f, type: frond, count: 4 }\n      - { id: b, type: bloom, count: 6, form: ball }\n      - { id: l, type: leaf, count: 20 }\n";
        let grown = |soft: f32| grow(&PlantFile::read(&format!("leaf: {{ soft_light: {soft} }}\nlayers:\n  - id: t\n    type: trunk\n    layers:\n{own}")).0, &GrowOptions::seed(1));
        let (soft, hard) = (grown(1.0), grown(0.0));
        for name in ["t", "b"] {
            assert_eq!(of_layer(&soft, name), of_layer(&hard, name), "{name}");
        }
        assert!(of_layer(&soft, "l") != of_layer(&hard, "l"));

        // a frond's leaflets and a climber's leaves keep one normal each
        let ivy = plants_core::STARTING_POINTS
            .iter()
            .find(|x| x.0.starts_with("Ivy"))
            .unwrap()
            .1;
        let options = GrowOptions {
            surroundings: plants_core::Surroundings {
                surfaces: plants_core::test_corner([true; 4]),
                ..Default::default()
            },
            ..GrowOptions::seed(1)
        };
        let ivy = grow(&PlantFile::read(ivy).0, &options);
        let leaves = &ivy.levels[0].leaves.vertices;
        assert!(!leaves.is_empty() && leaves.len() % 9 == 0);
        let leaflets: Vec<PlantVertex> = of_layer(&soft, "f")
            .into_iter()
            .filter(|v| soft.levels[0].leaves.vertices.contains(v))
            .collect();
        assert!(!leaflets.is_empty() && leaflets.len() % 9 == 0);
        for leaf in leaves.chunks(9).chain(leaflets.chunks(9)) {
            assert!(leaf.iter().all(|v| v.normal == leaf[0].normal), "{leaf:?}");
        }
    }

    // every bunch of it shares one picture
    fn bunches(contrast: &str) -> PlantFile {
        let (plant, fixes) = PlantFile::read(&format!(
            "leaf: {{ colours: [[\"406020\", \"80a040\"]], vary: 0, inside_dark: 0, top_light: 0 }}\nlayers:\n  - id: t\n    type: trunk\n    layers:\n      - {{ id: c, type: cluster, count: 20{contrast} }}\n"
        ));
        assert!(fixes.is_empty(), "{fixes:?}");
        plant
    }

    // the seen pixels between the least and greatest uvs of `vertices`
    fn seen(picture: &Picture, vertices: &[PlantVertex]) -> Vec<[u8; 3]> {
        let range = |i: usize, size: u32| {
            let of = |f: fn(f32, f32) -> f32, from: f32| vertices.iter().map(|v| v.uv[i]).fold(from, f);
            (of(f32::min, 1.0) * size as f32) as u32..(of(f32::max, 0.0) * size as f32) as u32 + 1
        };
        let (across, down) = (range(0, picture.width), range(1, picture.height));
        down.flat_map(|y| across.clone().map(move |x| picture.get(x, y)))
            .filter(|p| p[3] == 255)
            .map(|p| [p[0], p[1], p[2]])
            .collect()
    }

    #[test]
    fn contrast_is_how_far_the_leaves_of_a_bunch_differ() {
        let colours = |contrast: &str| {
            let grown = grow(&bunches(contrast), &GrowOptions::seed(1));
            seen(&grown.picture, &of_layer(&grown, "c"))
        };
        let count = |x: &[[u8; 3]]| x.iter().collect::<std::collections::HashSet<_>>().len();
        let bright = |x: &[[u8; 3]]| x.iter().map(|p| p[1] as f32).sum::<f32>() / x.len() as f32;
        let (usual, full, half, flat) = (colours(""), colours(", contrast: 1"), colours(", contrast: 0.5"), colours(", contrast: 0"));
        assert_eq!(usual, full);
        assert!(count(&full) > 50 && count(&half) > 10, "{} {}", count(&full), count(&half));
        assert_eq!(count(&flat), 1);
        println!("full {} half {} flat {}", bright(&full), bright(&half), bright(&flat));
        assert!((bright(&flat) / bright(&full) - 1.0).abs() < 0.05, "{} for {}", bright(&flat), bright(&full));
        // the same leaves in the same places
        assert_eq!(flat.len(), full.len());
    }

    #[test]
    fn plants_of_different_contrast_have_their_own_picture_in_a_shared_atlas() {
        let mut atlas = Atlas::default();
        let mut grown = vec![];
        for contrast in [", contrast: 1", ", contrast: 0"] {
            let plant = bunches(contrast);
            let options = GrowOptions::seed(1);
            let grower = Grower::new(&plant, &options);
            let (layers, pairs) = (grower.layers.clone(), vec![grower.leaf_colours(0)]);
            let (skeleton, _, scale, _) = grower.grow();
            let mut builder = Builder::new(&plant, &layers, &skeleton, &[], pairs, 1, 0.0, 1.0);
            builder.atlas = atlas;
            let level = builder.level(&plant.levels[0], scale);
            atlas = builder.atlas;
            grown.push(level.leaves.vertices);
        }
        let colours: Vec<usize> = grown
            .iter()
            .map(|vertices| {
                let vertices: Vec<PlantVertex> = vertices
                    .iter()
                    .map(|v| PlantVertex { uv: [v.uv[0], atlas.finish_v(v.uv[1])], ..*v })
                    .collect();
                seen(&atlas.picture, &vertices)
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
            })
            .collect();
        assert!(colours[0] > 50 && colours[1] == 1, "{colours:?}");
    }

    #[test]
    fn shade_from_grows_with_the_plant() {
        let grown = grow(
            &PlantFile::read("scale: { value: 2, vary: 0 }\nlayers:\n  - id: t\n    type: trunk\n    layers:\n      - { id: c, type: cluster, shade_from: 6 }\n      - { id: l, type: leaf }\n").0,
            &GrowOptions::seed(1),
        );
        assert_eq!(
            grown
                .foliage
                .iter()
                .map(|x| x.shade_from)
                .collect::<Vec<_>>(),
            [0.0, 12.0, 0.0]
        );
        assert_eq!(grown.bark.shade_from, 0.0);
    }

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
