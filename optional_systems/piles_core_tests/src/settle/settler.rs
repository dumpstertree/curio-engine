#[cfg(test)]
mod tests {
    use crate::checks::{floating, pile};
    use piles_core::{Built, Hold, PileOptions, STARTING_POINTS, Surroundings, Why, build};

    fn from_middle(built: &Built, id: &str) -> Vec<(f32, f32)> {
        built
            .placed
            .iter()
            .filter(|x| x.id == id)
            .map(|x| (x.position[0].hypot(x.position[2]), x.size))
            .collect()
    }

    fn mean(list: impl Iterator<Item = f32>) -> f32 {
        let list: Vec<f32> = list.collect();
        list.iter().sum::<f32>() / list.len().max(1) as f32
    }

    #[test]
    fn every_piece_touches_the_ground_or_another_over_many_seeds() {
        for (name, text) in STARTING_POINTS {
            let pile = pile(text);
            for seed in 0..25 {
                let built = build(&pile, &PileOptions::seed(seed));
                let list = floating(&built, &Surroundings::default());
                assert!(list.is_empty(), "{name} seed {seed}: {:?}", list.iter().map(|i| &built.placed[*i]).collect::<Vec<_>>());
                assert!(!built.placed.is_empty());
            }
        }
    }

    #[test]
    fn no_pile_rises_above_its_heap() {
        let pile = pile("scale: 1\nheap: { width: 1.5, height: 0.8 }\npieces: [{ id: a, shape: block, count: 60, size: 0.4 }]\n");
        for seed in 0..20 {
            let built = build(&pile, &PileOptions::seed(seed));
            assert!(built.height() <= 0.801, "{}", built.height());
            // it does heap, and says what found no room
            assert!(built.height() > 0.5, "{}", built.height());
            assert!(
                built
                    .left_out
                    .iter()
                    .all(|x| x.piece == "a" && x.why == Why::TooHigh)
            );
            assert_eq!(built.placed.len() + built.left_out.iter().map(|x| x.count).sum::<usize>(), 60);
        }
        assert!((0..20).any(|seed| !build(&pile, &PileOptions::seed(seed)).left_out.is_empty()));
    }

    #[test]
    fn a_heap_without_height_is_one_layer() {
        let pile = pile("scale: 1\nheap: { width: 2, height: 0 }\npieces: [{ id: a, shape: disc, count: 30, size: 0.2, rest: flat, tilt: 0, sink: 0 }]\n");
        let built = build(&pile, &PileOptions::seed(3));
        assert!(built.height() < 0.2 * 0.12 * 1.3, "{}", built.height());
    }

    #[test]
    fn size_and_mix_follow_a_drawn_curve_and_are_even_without_one() {
        let text = |out: &str, count: &str| format!("scale: 1\nheap: {{ width: 6, height: 0.3 }}\npieces: [{{ id: a, shape: stone, count: {count}, size: {{ value: 0.12, vary: 0.1{out} }} }}]\n");
        let halves = |text: String| {
            let built = build(&pile(&text), &PileOptions::seed(5));
            let all = from_middle(&built, "a");
            let (near, far): (Vec<_>, Vec<_>) = all.into_iter().partition(|x| x.0 < 1.5);
            (mean(near.iter().map(|x| x.1)), mean(far.iter().map(|x| x.1)), near.len() as f32 / (near.len() + far.len()) as f32)
        };
        let (near, far, share) = halves(text("", "200"));
        assert!((near / far - 1.0).abs() < 0.05, "{near} {far}");
        // a quarter of the ground is within half the radius
        assert!((share - 0.25).abs() < 0.1, "{share}");
        let (near, far, _) = halves(text(", out: [[0, 1], [1, 0.3]]", "200"));
        assert!(near > far * 1.3, "{near} {far}");
        let (_, _, share) = halves(text("", "{ value: 200, out: [[0, 1], [1, 0]] }"));
        assert!(share > 0.4, "{share}");
    }

    #[test]
    fn bunch_from_and_to_say_how_far_out_pieces_lie() {
        let far = |fields: &str| {
            let pile = pile(&format!("scale: 1\nheap: {{ width: 4, height: 0 }}\npieces: [{{ id: a, shape: disc, count: 80, size: 0.05, {fields} }}]\n"));
            mean(
                from_middle(&build(&pile, &PileOptions::seed(2)), "a")
                    .iter()
                    .map(|x| x.0),
            )
        };
        let even = far("bunch: 0");
        assert!(far("bunch: 0.8") < even * 0.7 && far("bunch: -0.8") > even * 1.2);
        assert!(far("from: 1.5, to: 2") > 2.8);
    }

    #[test]
    fn changing_one_piece_leaves_the_choices_of_the_others() {
        let text = |count: usize, reseed: usize| {
            format!(
                "heap: {{ width: 3 }}\npieces:\n  - {{ id: big, shape: block, count: 6, size: {{ value: 0.4, vary: 0.4 }} }}\n  - {{ id: mid, shape: stone, count: {count}, reseed: {reseed}, size: {{ value: 0.2, vary: 0.4 }} }}\n  - {{ id: small, shape: stone, count: 9, size: {{ value: 0.1, vary: 0.4 }} }}\n"
            )
        };
        let sizes = |built: &Built, id: &str| -> Vec<f32> {
            built
                .placed
                .iter()
                .filter(|x| x.id == id)
                .map(|x| x.size)
                .collect()
        };
        let first = build(&pile(&text(5, 0)), &PileOptions::seed(8));
        for changed in [text(7, 0), text(5, 3)] {
            let next = build(&pile(&changed), &PileOptions::seed(8));
            // those put down before it do not move at all
            assert_eq!(first.placed[..6], next.placed[..6]);
            assert_eq!(sizes(&first, "small"), sizes(&next, "small"));
        }
        let more = build(&pile(&text(7, 0)), &PileOptions::seed(8));
        assert_eq!(sizes(&first, "mid")[..], sizes(&more, "mid")[..5]);
        assert_ne!(sizes(&first, "mid"), sizes(&build(&pile(&text(5, 3)), &PileOptions::seed(8)), "mid"));
    }

    #[test]
    fn each_way_of_lying_lies_that_way() {
        let lying = |rest: &str| {
            let pile = pile(&format!("scale: 1\nheap: {{ width: 2, height: 0.5 }}\npieces: [{{ id: a, shape: rod, count: 6, size: 0.5, tilt: 0, rest: {rest} }}]\n"));
            build(&pile, &PileOptions::seed(4))
        };
        // how upright its length is
        let up = |built: &Built| mean(built.placed.iter().map(|x| x.axes[0][1].abs() / x.size));
        assert!(up(&lying("upright")) > 0.99);
        assert!(up(&lying("flat")) < 0.35);
        let stacks = pile("scale: 1\nheap: { width: 1, height: 0.6, profile: [[0, 1], [1, 1]] }\npieces: [{ id: a, shape: disc, count: 40, size: 0.2, tilt: 2, rest: stacked, sink: 0 }]\n");
        let built = build(&stacks, &PileOptions::seed(4));
        assert!(built.height() > 0.2 * 0.12 * 4.0, "{}", built.height());
        assert!(
            built
                .placed
                .iter()
                .any(|x| matches!(x.holds[..], [Hold::Piece(_)]))
        );
    }

    #[test]
    fn a_mound_inside_holds_pieces_up() {
        let pile = pile("scale: 1\nheap: { width: 2, height: 1, core: true }\npieces: [{ id: a, shape: stone, count: 8, size: 0.2, to: 0.6 }]\n");
        let built = build(&pile, &PileOptions::seed(1));
        assert!(built.height() > 0.6);
        assert!(built.placed.iter().any(|x| x.holds.contains(&Hold::Core)));
        assert!(floating(&built, &Surroundings::default()).is_empty());
    }

    #[test]
    fn every_outline_and_shape_settles() {
        for outline in ["round", "ragged", "ring", "row", "[[0, 1], [0.25, 0.4], [0.5, 1.2]]"] {
            for shape in ["stone", "block", "rod", "disc", "model"] {
                for rest in ["tumbled", "flat", "upright", "leaning", "stacked"] {
                    for core in [false, true] {
                        let pile = pile(&format!("heap: {{ width: 2, long: 2, outline: {outline}, core: {core} }}\npieces: [{{ id: a, shape: {shape}, count: 14, rest: {rest}, bunch: -0.3 }}]\n"));
                        for seed in 0..3 {
                            let built = build(&pile, &PileOptions::seed(seed));
                            assert!(floating(&built, &Surroundings::default()).is_empty(), "{outline} {shape} {rest} {core} {seed}");
                            assert!(built.placed.len() > 7, "{outline} {shape} {rest} {core}: {:?}", built.left_out);
                        }
                    }
                }
            }
        }
    }
}
