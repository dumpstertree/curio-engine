#[cfg(test)]
mod tests {
    use crate::checks::{Seen, seen, starter};
    use covers_core::{Cover, CoverOptions, ElementType, Ground, STARTING_POINTS};
    use std::collections::HashMap;

    fn by_root(list: Vec<Seen>) -> HashMap<([u32; 3], usize), Seen> {
        list.into_iter()
            .map(|x| ((x.root.map(f32::to_bits), x.layer), x))
            .collect()
    }

    #[test]
    fn moving_away_nothing_pops_and_what_stays_does_not_move() {
        for (name, _) in STARTING_POINTS {
            let file = starter(name);
            let grown = Cover::new(&file, &Ground::endless(), &CoverOptions::default());
            let tile = [1, 2];
            let sprigs = grown.grow(tile);
            let steps: Vec<_> = (0..grown.near_far.steps.len())
                .map(|k| by_root(seen(&grown, &grown.mesh(&sprigs, grown.origin(tile), k), grown.origin(tile))))
                .collect();
            // a tile built for one distance is what the whole of it comes to there
            assert!((0..steps.len()).all(|k| grown.tile(tile, k) == grown.mesh(&sprigs, grown.origin(tile), k)));
            assert!(steps[0].len() > 100, "{name}");
            for (k, pair) in steps.windows(2).enumerate() {
                let (near, far) = (&pair[0], &pair[1]);
                assert!(far.len() <= near.len());
                assert!(far.keys().all(|x| near.contains_key(x)), "{name}: something new came at step {}", k + 1);
                let (mut before, mut lost, mut sunk) = (0.0, 0.0, 0.0f32);
                for (root, x) in near {
                    // an element's height against its whole one, gone when it is no longer there
                    if file.layers[x.layer].element() == Some(ElementType::Strand) {
                        let left = far.get(root).map_or(0.0, |y| y.height);
                        sunk = sunk.max((x.height - left) / steps[0][root].height.max(1e-3));
                    }
                    before += x.area;
                    lost += x.area - far.get(root).map_or(0.0, |y| y.area);
                }
                // a third of its height at the most, and little of the whole at once
                assert!(sunk < 0.34, "{name}: {sunk} of one was lost at step {}", k + 1);
                let whole: f32 = steps[0].values().map(|x| x.area).sum();
                assert!(lost / whole < 0.23 && lost / whole > -0.2, "{name}: {} of {before} at step {}", lost, k + 1);
            }
            // the last of it is all but gone before it is
            let whole: f32 = steps[0].values().map(|x| x.area).sum();
            let last: f32 = steps.last().unwrap().values().map(|x| x.area).sum();
            assert!(last / whole < 0.12, "{name}: {last} of {whole} is left at the last step");
        }
    }

    #[test]
    fn it_costs_less_with_distance_and_nothing_past_the_last() {
        let grown = Cover::new(&starter("Meadow"), &Ground::patch(200.0, 200.0), &CoverOptions::default());
        let far = grown.near_far.far;
        let costs: Vec<usize> = (0..grown.near_far.steps.len())
            .map(|k| grown.tile([0, 0], k).triangles())
            .collect();
        assert!(costs.windows(2).all(|x| x[1] <= x[0]), "{costs:?}");
        assert!(costs[costs.len() / 2] < costs[0] / 2, "{costs:?}");
        assert_eq!((grown.near_far.at(0.0), grown.near_far.at(far)), (Some(0), None));
        let eye = [0.0, 1.7, 0.0];
        let reach = grown.in_reach(eye);
        assert!(reach.len() < grown.tiles().len() / 4);
        assert!(reach.iter().all(|x| grown.distance(x.0, eye) < far));
        // the cost is of what is near, not of how much ground there is
        let small = Cover::new(&starter("Meadow"), &Ground::patch(100.0, 100.0), &CoverOptions::default());
        assert_eq!(small.in_reach(eye).len(), reach.len());
        assert!(grown.in_reach([f32::NAN; 3]).is_empty());
    }

    #[test]
    fn nothing_is_thinner_than_a_pixel_where_it_is_seen() {
        let file = starter("Dry grass");
        let width = |lines: u32, step: usize| {
            let grown = Cover::new(&file, &Ground::endless(), &CoverOptions { lines, ..Default::default() });
            // both corners at a strand's foot
            let mesh = grown.tile([0, 0], step);
            let foot: Vec<_> = mesh
                .vertices
                .iter()
                .filter(|v| v.sway[0] == 0.0 && v.sway[3] == 0.0)
                .collect();
            let d = [0, 1, 2].map(|i| foot[0].position[i] - foot[1].position[i]);
            (d.iter().map(|x| x * x).sum::<f32>().sqrt(), grown.near_far.steps[step])
        };
        let ((few, step), (many, _)) = (width(270, 9), width(4000, 9));
        // 270 lines over 60 degrees
        let pixel = 2.0 * 30.0f32.to_radians().tan() / 270.0;
        assert!(few >= pixel * step.from * 0.999, "{few} at {} m", step.from);
        assert!(many < few);
    }
}
