#[cfg(test)]
mod tests {
    use crate::checks::{floating, pile};
    use piles_core::{Built, Hold, Obstacle, PileOptions, STARTING_POINTS, Surface, Surroundings, Why, build};

    fn corner() -> Vec<Surface> {
        // walls at z = -0.4, facing +z, and at x = -0.5, facing +x
        vec![Surface::new([-9.0, 0.0, -0.4], [18.0, 0.0, 0.0], [0.0, 6.0, 0.0]), Surface::new([-0.5, 0.0, 9.0], [0.0, 0.0, -18.0], [0.0, 6.0, 0.0])]
    }

    fn options(seed: u64, surroundings: Surroundings) -> PileOptions {
        PileOptions { seed, surroundings, ..Default::default() }
    }

    fn vertices(built: &Built) -> impl Iterator<Item = [f32; 3]> + '_ {
        built
            .levels
            .iter()
            .flat_map(|x| x.mesh.vertices.iter().map(|v| v.position))
    }

    #[test]
    fn no_piece_passes_through_a_wall() {
        for wall in corner() {
            assert!(wall.normal()[0] + wall.normal()[2] > 0.99);
        }
        for (name, text) in STARTING_POINTS {
            let pile = pile(text);
            for seed in 0..12 {
                let built = build(&pile, &options(seed, Surroundings { walls: corner(), ..Default::default() }));
                for p in vertices(&built) {
                    assert!(p[0] > -0.501 && p[2] > -0.401, "{name} seed {seed}: {p:?}");
                }
                // settled there, and not only cut off there
                for x in &built.placed {
                    assert!(x.low[0] > -0.501 && x.low[2] > -0.401, "{name} seed {seed}: {x:?}");
                }
                assert!(!built.placed.is_empty(), "{name}");
            }
        }
    }

    #[test]
    fn no_piece_leaves_the_box_it_is_given() {
        let (lo, hi) = ([-0.7, 0.0, -0.6], [0.9, 0.7, 0.6]);
        for (name, text) in STARTING_POINTS {
            let pile = pile(text);
            for seed in 0..12 {
                let built = build(&pile, &options(seed, Surroundings { bounds: Some((lo, hi)), ..Default::default() }));
                for p in vertices(&built) {
                    assert!((0..3).all(|i| p[i] > lo[i] - 1e-3 && p[i] < hi[i] + 1e-3), "{name} seed {seed}: {p:?}");
                }
                assert!(floating(&built, &Surroundings::default()).is_empty(), "{name} seed {seed}");
            }
        }
        // and it says what was too big for it
        let boulder = pile(STARTING_POINTS[0].1);
        let small = Surroundings {
            bounds: Some(([-0.1; 3], [0.1; 3])),
            ..Default::default()
        };
        assert_eq!(build(&boulder, &options(1, small)).left_out[0].why, Why::NoRoom);
    }

    #[test]
    fn pieces_keep_clear_of_what_they_are_told_to() {
        let pile = pile("scale: 1\nheap: { width: 3 }\npieces: [{ id: a, shape: stone, count: 40, size: 0.2 }]\n");
        let ball = Obstacle { centre: [0.4, 0.0, 0.0], half: [0.6; 3], ball: true };
        let cube = Obstacle { centre: [-0.8, 0.2, -0.5], half: [0.3; 3], ball: false };
        let built = build(&pile, &options(3, Surroundings { avoid: vec![ball, cube], ..Default::default() }));
        assert!(built.placed.len() > 25);
        for p in vertices(&built) {
            assert!(!ball.contains(p, -1e-3) && !cube.contains(p, -1e-3), "{p:?}");
        }
    }

    #[test]
    fn a_pile_lies_on_a_slope() {
        let slope = Surroundings {
            ground_height: 0.5,
            ground_slope: [0.4, -0.2],
            ..Default::default()
        };
        for (name, text) in STARTING_POINTS {
            for seed in 0..8 {
                let built = build(&pile(text), &options(seed, slope.clone()));
                assert!(floating(&built, &slope).is_empty(), "{name} seed {seed}");
            }
        }
    }

    #[test]
    fn long_pieces_lean_on_a_wall() {
        let pile = pile("scale: 1\nheap: { width: 1.2, height: 0.5 }\npieces: [{ id: a, shape: rod, count: 6, size: 1, tall: 0.05, wide: 0.1, rest: leaning, sink: 0.03 }]\n");
        let built = build(&pile, &options(2, Surroundings { walls: corner(), ..Default::default() }));
        let leaning: Vec<_> = built
            .placed
            .iter()
            .filter(|x| x.holds.contains(&Hold::Wall))
            .collect();
        assert!(leaning.len() >= 4, "{}", leaning.len());
        for x in leaning {
            // its foot on something and its top within a hand of a wall
            assert!(x.holds.len() > 1 && x.axes[0][1].abs() > 0.7);
            assert!((x.low[0] + 0.5).min(x.low[2] + 0.4) < 0.06, "{x:?}");
        }
    }

    #[test]
    fn nonsense_is_left_out_and_said() {
        let bad = Surroundings {
            bounds: Some(([1.0; 3], [0.0; 3])),
            walls: vec![Surface::new([f32::NAN; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), Surface::new([0.0; 3], [0.0; 3], [0.0; 3])],
            avoid: vec![Obstacle { centre: [f32::INFINITY; 3], half: [1.0; 3], ball: true }],
            ground_height: f32::NAN,
            ground_slope: [0.0, f32::NAN],
        };
        let built = build(&pile(STARTING_POINTS[2].1), &options(1, bad));
        assert!(built.fixes.len() >= 3 && !built.placed.is_empty());
    }
}
