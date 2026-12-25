#[cfg(test)]
mod tests {
    use crate::checks::pile;
    use piles_core::{Built, PileOptions, STARTING_POINTS, Surroundings, build};

    fn timeless(built: Built) -> Built {
        Built { seconds: 0.0, ..built }
    }

    #[test]
    fn the_same_file_seed_and_surroundings_give_the_same_pile() {
        let around = Surroundings {
            bounds: Some(([-1.0, 0.0, -1.0], [1.0, 2.0, 1.0])),
            ground_slope: [0.1, 0.0],
            ..Default::default()
        };
        for (name, text) in STARTING_POINTS {
            let options = PileOptions {
                seed: 11,
                surroundings: around.clone(),
                ..Default::default()
            };
            let first = timeless(build(&pile(text), &options));
            assert_eq!(first, timeless(build(&pile(text), &options)), "{name}");
            // nor does writing the file out change it
            assert_eq!(first, timeless(build(&pile(&pile(text).write()), &options)), "{name}");
            assert_ne!(first.levels, build(&pile(text), &PileOptions { seed: 12, ..options }).levels, "{name}");
        }
    }

    #[test]
    fn forty_pieces_are_quick_to_build() {
        let pile = pile(STARTING_POINTS[2].1);
        let mut best = f32::MAX;
        for seed in 0..40 {
            let built = build(&pile, &PileOptions::seed(seed));
            if built.placed.len() >= 40 {
                best = best.min(built.seconds);
            }
        }
        // the quickest of several, so other work on the machine does not count
        assert!(best < 0.005, "{} ms", best * 1000.0);
    }

    #[test]
    fn a_game_can_give_its_own_scale() {
        let pile = pile(STARTING_POINTS[2].1);
        let at = |scale| build(&pile, &PileOptions { seed: 4, scale: Some(scale), ..Default::default() });
        let (one, two) = (at(1.0), at(2.0));
        assert!((two.width() / one.width() - 2.0).abs() < 0.3, "{} {}", one.width(), two.width());
        for scale in [0.0, -3.0, f32::NAN, f32::INFINITY, 1e9] {
            at(scale);
        }
    }

    #[test]
    fn extreme_piles_still_build() {
        for text in [
            "heap: { width: 50, long: 10, height: 20 }\npieces: [{ id: a, shape: stone, count: 500, size: 0.005, to: 3 }]\n",
            "heap: { width: 0.05, height: 20 }\npieces: [{ id: a, shape: rod, count: 500, size: 20 }]\n",
            "heap: { width: 1, height: 20 }\npieces: [{ id: a, shape: disc, count: 500, size: 0.02, rest: stacked }, { id: b, shape: block, count: 20, size: 5, sink: 1, overlap: 1 }]\n",
            "pieces: [{ id: a, shape: parts, count: 4 }, { id: b, shape: stone, count: 0 }, { id: c, shape: disc, chance: 0 }]\n",
        ] {
            let built = build(&pile(text), &PileOptions::seed(1));
            assert!(built.seconds < 2.0, "{} s for {text}", built.seconds);
            assert!(built.levels.iter().flat_map(|x| &x.mesh.vertices).all(|v| {
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .all(|x| x.is_finite())
            }));
        }
    }
}
