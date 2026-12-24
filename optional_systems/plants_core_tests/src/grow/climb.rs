#[cfg(test)]
mod tests {
    use plants_core::{GrowOptions, PlantFile, STARTING_POINTS, Surface, Surroundings, grow, test_corner};

    fn ivy() -> PlantFile {
        PlantFile::read(STARTING_POINTS.iter().find(|(x, _)| *x == "Ivy").unwrap().1).0
    }

    fn on(walls: Vec<Surface>, seed: u64) -> plants_core::Grown {
        grow(
            &ivy(),
            &GrowOptions {
                seed,
                surroundings: Surroundings { surfaces: walls, ..Default::default() },
                ..Default::default()
            },
        )
    }

    #[test]
    fn a_climber_never_passes_through_a_surface() {
        let walls = test_corner([true; 4]);
        for seed in 0..6 {
            let grown = on(walls.clone(), seed);
            let level = &grown.levels[0];
            for v in level.bark.vertices.iter().chain(&level.leaves.vertices) {
                for s in &walls {
                    let [_, _, out] = s.coords(v.position);
                    assert!(!s.covers(v.position) || out > -1e-3, "seed {seed}: {:?} is behind {s:?}", v.position);
                }
            }
        }
    }

    #[test]
    fn a_climber_follows_round_corners() {
        let walls = test_corner([true; 4]);
        let grown = on(walls.clone(), 2);
        let level = &grown.levels[0];
        let ivy = grown.layers.iter().position(|x| x == "ivy").unwrap() as u16;
        let mut touched = vec![false; walls.len()];
        for v in level.bark.vertices.iter().filter(|v| v.layer == ivy) {
            for (i, s) in walls.iter().enumerate() {
                if s.covers(v.position) && s.coords(v.position)[2] < 0.3 {
                    touched[i] = true;
                }
            }
        }
        assert!(touched.iter().filter(|x| **x).count() >= 2, "{touched:?}");
    }

    #[test]
    fn a_climber_takes_the_same_leaf_fields_as_a_tree() {
        let grown = on(test_corner([true; 4]), 1);
        let leaves = grown.layers.iter().position(|x| x == "leaves").unwrap() as u16;
        assert!(
            grown.levels[0]
                .leaves
                .vertices
                .iter()
                .any(|v| v.layer == leaves)
        );
        let text = "leaf: { colours: [[\"ff0000\", \"ff0000\"]] }\nlayers:\n  - id: c\n    type: climber\n    layers:\n      - { id: b, type: bloom, count: 4 }\n      - { id: l, type: leaf, count: 4 }\n";
        let grown = grow(
            &PlantFile::read(text).0,
            &GrowOptions {
                seed: 1,
                surroundings: Surroundings { surfaces: test_corner([true; 4]), ..Default::default() },
                ..Default::default()
            },
        );
        let level = &grown.levels[0];
        for name in ["b", "l"] {
            let i = grown.layers.iter().position(|x| x == name).unwrap() as u16;
            assert!(level.leaves.vertices.iter().any(|v| v.layer == i), "{name}");
        }
    }

    #[test]
    fn with_no_surface_near_its_root_it_grows_nothing_and_says_so() {
        let grown = on(vec![], 1);
        assert!(grown.levels[0].bark.is_empty());
        assert!(grown.fixes.iter().any(|x| x.what.contains("climber")));
    }

    #[test]
    fn a_hanging_vine_hangs_free_past_an_edge() {
        let vine = PlantFile::read(
            STARTING_POINTS
                .iter()
                .find(|(x, _)| *x == "Hanging vine")
                .unwrap()
                .1,
        )
        .0;
        // a ledge: a floor that ends at z = 1, its root on it
        let ledge = Surface::new([-1.0, 2.0, -1.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]);
        let grown = grow(
            &vine,
            &GrowOptions {
                seed: 3,
                surroundings: Surroundings {
                    surfaces: vec![ledge],
                    ground_height: 2.0,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        assert!(
            grown.levels[0]
                .bark
                .vertices
                .iter()
                .any(|v| v.position[1] < 1.6),
            "nothing hung below the ledge"
        );
    }
}
