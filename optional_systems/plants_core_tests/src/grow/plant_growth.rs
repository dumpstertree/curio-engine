#[cfg(test)]
mod tests {
    use plants_core::{GrowOptions, Grower, Grown, Obstacle, PlantFile, STARTING_POINTS, Setting, Surroundings, Value, grow};

    fn starter(name: &str) -> PlantFile {
        let text = STARTING_POINTS.iter().find(|(x, _)| *x == name).unwrap().1;
        PlantFile::read(text).0
    }

    fn positions(grown: &Grown, layer: &str) -> Vec<[f32; 3]> {
        let index = grown.layers.iter().position(|x| x == layer).unwrap() as u16;
        let level = &grown.levels[0];
        level
            .bark
            .vertices
            .iter()
            .chain(&level.leaves.vertices)
            .filter(|v| v.layer == index)
            .map(|v| v.position)
            .collect()
    }

    #[test]
    fn the_same_file_seed_and_surroundings_give_the_same_plant() {
        let plant = starter("Oak");
        let options = GrowOptions {
            seed: 7,
            surroundings: Surroundings {
                bounds: Some(([-3.0, 0.0, -3.0], [3.0, 6.0, 3.0])),
                ..Default::default()
            },
            ..Default::default()
        };
        let (a, b) = (grow(&plant, &options), grow(&plant, &options));
        assert_eq!(a.levels, b.levels);
        assert_eq!(a.picture, b.picture);
        assert_eq!(a.points, b.points);
        let other = grow(&plant, &GrowOptions { seed: 8, ..options.clone() });
        assert_ne!(other.levels[0].bark.vertices, a.levels[0].bark.vertices);
    }

    #[test]
    fn a_crown_is_lit_from_the_middle_of_the_leaves_that_grew() {
        for name in ["Oak", "Blossom tree", "Birch", "Pine", "Willow", "Bush"] {
            let mut plant = starter(name);
            plant
                .settings
                .insert("leaf.vary".to_string(), Setting::Number(0.0));
            for seed in 1..=5 {
                let options = GrowOptions::seed(seed);
                let (skeleton, ..) = Grower::new(&plant, &options).grow();
                let (middle, _) = skeleton.crown.unwrap();
                let mut leaves: Vec<_> = skeleton.sprites.iter().collect();
                leaves.sort_by(|a, b| a.origin[1].total_cmp(&b.origin[1]));
                let (low, high) = (leaves[0].origin[1], leaves[leaves.len() - 1].origin[1]);
                let at = (middle[1] - low) / (high - low);
                assert!((0.45..0.55).contains(&at), "{name} seed {seed}: its middle is at {at} of its leaves");

                let mean = |of: &[&plants_core::Sprite]| of.iter().map(|s| s.shade).sum::<f32>() / of.len() as f32;
                let top = &leaves[leaves.len() * 9 / 10..];
                assert!(top.iter().all(|s| s.outward[1] > 0.0), "{name} seed {seed}: a leaf on top faces down");
                assert!(mean(top) > mean(&leaves), "{name} seed {seed}: its top is darker than the rest");
            }
        }
    }

    #[test]
    fn changing_one_layer_leaves_the_others_as_they_were() {
        let plant = starter("Oak");
        let options = GrowOptions::seed(3);
        let before = grow(&plant, &options);
        let mut changed = plant.clone();
        let twigs = changed.layers[0].layers[0].layers.get_mut(0).unwrap();
        twigs
            .settings
            .insert("gravity".to_string(), Setting::Value(Value::plain(0.9)));
        twigs
            .settings
            .insert("reseed".to_string(), Setting::Number(5.0));
        let after = grow(&changed, &options);
        assert_eq!(positions(&before, "trunk"), positions(&after, "trunk"));
        assert_eq!(positions(&before, "boughs"), positions(&after, "boughs"));
        assert_ne!(positions(&before, "twigs"), positions(&after, "twigs"));
    }

    #[test]
    fn a_plant_never_leaves_its_box() {
        for (name, text) in STARTING_POINTS {
            let plant = PlantFile::read(text).0;
            let (lo, hi) = ([-1.0, 0.0, -0.8], [1.2, 2.5, 1.0]);
            let surroundings = Surroundings {
                bounds: Some((lo, hi)),
                surfaces: plants_core::test_corner([true; 4]),
                ..Default::default()
            };
            let grown = grow(&plant, &GrowOptions { seed: 1, surroundings, ..Default::default() });
            for level in &grown.levels {
                for v in level.bark.vertices.iter().chain(&level.leaves.vertices) {
                    assert!((0..3).all(|a| v.position[a] >= lo[a] - 1e-4 && v.position[a] <= hi[a] + 1e-4), "{name}: {:?}", v.position);
                }
            }
        }
    }

    #[test]
    fn each_detail_level_is_cheaper_and_keeps_the_outline() {
        for name in ["Oak", "Birch", "Pine", "Willow", "Blossom tree", "Bush"] {
            let grown = grow(&starter(name), &GrowOptions::seed(2));
            let bounds = |i: usize| {
                let l = &grown.levels[i];
                let ps: Vec<[f32; 3]> = l
                    .bark
                    .vertices
                    .iter()
                    .chain(&l.leaves.vertices)
                    .map(|v| v.position)
                    .collect();
                let lo = (0..3)
                    .map(|a| ps.iter().map(|p| p[a]).fold(f32::MAX, f32::min))
                    .collect::<Vec<_>>();
                let hi = (0..3)
                    .map(|a| ps.iter().map(|p| p[a]).fold(f32::MIN, f32::max))
                    .collect::<Vec<_>>();
                (lo, hi)
            };
            let (lo0, hi0) = bounds(0);
            for i in 1..grown.levels.len() {
                assert!(grown.levels[i].stats.triangles < grown.levels[i - 1].stats.triangles, "{name} level {i}");
                let (lo, hi) = bounds(i);
                for a in 0..3 {
                    let size = hi0[a] - lo0[a];
                    assert!((lo[a] - lo0[a]).abs() < size * 0.25 && (hi[a] - hi0[a]).abs() < size * 0.25, "{name} level {i} axis {a}: {lo:?} {hi:?} against {lo0:?} {hi0:?}");
                }
            }
        }
    }

    #[test]
    fn a_flat_picture_takes_over_past_flat_from() {
        let mut plant = starter("Birch");
        plant
            .settings
            .insert("flat_from".to_string(), Setting::Maybe(Some(60.0)));
        let grown = grow(&plant, &GrowOptions::seed(1));
        let last = grown.levels.last().unwrap();
        assert!(last.flat && last.from == 60.0);
        assert!(last.stats.triangles <= 8 && !last.leaves.is_empty());
    }

    #[test]
    fn a_game_gets_measurements_marked_points_and_a_picture() {
        let grown = grow(&starter("Oak"), &GrowOptions::seed(4));
        assert!(grown.height > 3.0 && grown.crown_radius > 1.0 && grown.trunk_radius > 0.1);
        assert!(grown.crown_base > 0.5 && grown.crown_base < grown.height);
        assert!(
            grown
                .points
                .iter()
                .any(|p| p.layer == "twigs" && p.kind == "tip")
        );
        assert!(grown.picture.width > 0 && grown.picture.rgba.len() == (grown.picture.width * grown.picture.height * 4) as usize);
        let level = &grown.levels[0];
        assert!(level.leaves.cutout && !level.bark.cutout);
        assert!(
            level
                .leaves
                .vertices
                .iter()
                .all(|v| v.uv[1] >= 0.0 && v.uv[1] <= 1.0 && v.uv[0] >= 0.0 && v.uv[0] <= 1.0)
        );
        assert!(level.bark.vertices.iter().any(|v| v.wind[0] > 0.0));
    }

    #[test]
    fn age_state_and_leafiness_change_the_plant() {
        let plant = starter("Oak");
        let full = grow(&plant, &GrowOptions::seed(1));
        let young = grow(&plant, &GrowOptions { seed: 1, age: Some(0.2), ..Default::default() });
        assert!(young.height < full.height * 0.6);
        let bare = grow(
            &plant,
            &GrowOptions {
                seed: 1,
                state: Some("bare".to_string()),
                ..Default::default()
            },
        );
        assert!(bare.levels[0].leaves.is_empty());
        let missing = grow(
            &plant,
            &GrowOptions {
                seed: 1,
                state: Some("frozen".to_string()),
                ..Default::default()
            },
        );
        assert!(missing.fixes.iter().any(|x| x.what.contains("frozen")));
    }

    #[test]
    fn width_is_the_thickness_across() {
        let plant = PlantFile::read("scale: 1\nlayers: [{id: t, type: trunk, width: 0.4, sides: 16, length: 3}]").0;
        let grown = grow(&plant, &GrowOptions::seed(1));
        let foot: Vec<f32> = positions(&grown, "t")
            .iter()
            .filter(|p| p[1] < 0.05)
            .map(|p| p[0])
            .collect();
        let across = foot.iter().cloned().fold(f32::MIN, f32::max) - foot.iter().cloned().fold(f32::MAX, f32::min);
        assert!((across - 0.4).abs() < 0.02, "{across}");
        assert!((grown.trunk_radius - 0.2).abs() < 0.01);
    }

    #[test]
    fn stems_bend_round_obstacles() {
        let ball = Obstacle { centre: [0.0, 1.5, 0.0], half: [0.6; 3], ball: true };
        for (name, text) in STARTING_POINTS {
            let plant = PlantFile::read(text).0;
            let surfaces = plants_core::test_corner([true; 4]);
            let grown = grow(
                &plant,
                &GrowOptions {
                    seed: 1,
                    surroundings: Surroundings { obstacles: vec![ball], surfaces, ..Default::default() },
                    ..Default::default()
                },
            );
            assert!(
                grown.levels[0]
                    .bark
                    .vertices
                    .iter()
                    .all(|v| !ball.contains(v.position, -0.1)),
                "{name} grew through it"
            );
        }
    }

    #[test]
    fn nothing_but_the_trunk_reaches_below_clear_below() {
        for (name, text) in STARTING_POINTS {
            let plant = PlantFile::read(text).0;
            let grown = grow(
                &plant,
                &GrowOptions {
                    seed: 1,
                    surroundings: Surroundings { clear_below: Some(2.0), ..Default::default() },
                    ..Default::default()
                },
            );
            for level in &grown.levels {
                // the first layer is the trunk
                for v in level
                    .bark
                    .vertices
                    .iter()
                    .chain(&level.leaves.vertices)
                    .filter(|v| v.layer != 0)
                {
                    assert!(v.position[1] >= 2.0, "{name}: {:?}", v.position);
                }
            }
        }
    }

    #[test]
    fn a_plant_made_in_code_without_levels_takes_the_usual_ones() {
        let mut plant = starter("Oak");
        plant.levels.clear();
        assert_eq!(grow(&plant, &GrowOptions::seed(1)).levels.len(), 3);
    }

    #[test]
    fn starting_points_stay_within_budget_for_many_seeds() {
        for (name, text) in STARTING_POINTS {
            let plant = PlantFile::read(text).0;
            for seed in 1..=30 {
                let surroundings = Surroundings {
                    surfaces: plants_core::test_corner([true; 4]),
                    ..Default::default()
                };
                let grown = grow(&plant, &GrowOptions { seed, surroundings, ..Default::default() });
                assert!(grown.fixes.is_empty(), "{name} seed {seed}: {:?}", grown.fixes);
            }
        }
    }

    #[test]
    fn every_starting_point_grows_within_its_budget() {
        for (name, text) in STARTING_POINTS {
            let plant = PlantFile::read(text).0;
            let surroundings = Surroundings {
                surfaces: plants_core::test_corner([true; 4]),
                ..Default::default()
            };
            let grown = grow(&plant, &GrowOptions { seed: 1, surroundings, ..Default::default() });
            let budget = plant.number("max_triangles") as usize;
            let full = &grown.levels[0].stats;
            println!(
                "{name}: {} of {budget}, {} levels: {:?}",
                full.triangles,
                grown.levels.len(),
                grown
                    .levels
                    .iter()
                    .map(|l| l.stats.triangles)
                    .collect::<Vec<_>>()
            );
            assert!(full.triangles > 50 && full.triangles <= budget, "{name}: {} of {budget}", full.triangles);
            assert!(grown.fixes.is_empty(), "{name}: {:?}", grown.fixes);
        }
    }
}
