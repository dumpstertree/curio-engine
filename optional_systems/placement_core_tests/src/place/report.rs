#[cfg(test)]
mod tests {
    use crate::checks::{file, holds, report};
    use placement_core::{Shape, Space, Stop};

    #[test]
    fn it_says_what_stopped_a_rule_on_each_square() {
        let mut space = Space::new(20, 20, 1.0);
        space.open[0] = false;
        space.add_shape(Shape::new("pole").point(10.0, 10.0, 0.0));
        space.tag_where("bad", |at| at[0] > 18.0);
        let file = file(
            "maps: [ { id: pole, type: near, shape: pole, range: 10 } ]\nareas: [ { id: top, needs: { pole: [0.9, 1] } } ]\nrules: [ { id: a, things: { a: 1 }, chance: 0.9, max: 500, spacing: 2, not_tags: [bad], not_areas: [top], needs: { pole: [0.3, 1] }, clear: { pole: 2 }, likes: { pole: { at: 0.5, weight: 0.4 } } } ]",
        );
        let placed = report(&file, &space, 1);
        holds(&file, &space, &placed);
        let found = &placed.reports[0];
        assert_eq!(found.spots, 399);
        let why = |x: f32, z: f32| found.why(&space, space.square_at([x, z]).unwrap());
        assert!(why(0.5, 0.5).contains("not open"));
        assert_eq!(why(19.5, 5.5), "the square has the tag bad");
        assert_eq!(why(1.5, 1.5), "pole is 0.00, needs at least 0.3");
        assert!(found.why(&space, 9999).contains("outside"));
        let sentence = |stop: Stop| {
            let square = found
                .squares
                .iter()
                .position(|x| *x == stop)
                .unwrap_or_else(|| panic!("nothing was stopped by {stop:?}"));
            found.why(&space, square)
        };
        assert!(sentence(Stop::Chance).starts_with("It was not tried: its roll was 0."), "{}", sentence(Stop::Chance));
        assert!(sentence(Stop::Spacing).starts_with("a is ") && sentence(Stop::Spacing).ends_with("away, needs at least 2.00"));
        assert!(sentence(Stop::Clearance).starts_with("pole is ") && sentence(Stop::Clearance).ends_with("and the rule keeps 2.00"));
        assert!(sentence(Stop::Area).contains("the area top"));
        assert_eq!(found.main_reason(), Some(Stop::Needs));
        // each step of the count is what the one before it let through
        assert_eq!(found.reached(Stop::Closed), found.spots);
        assert_eq!(found.reached(Stop::Placed), found.count(Stop::Placed));
        assert!(found.reached(Stop::Needs) > found.reached(Stop::Chance) && found.reached(Stop::Chance) > found.reached(Stop::Clearance));
    }

    #[test]
    fn a_placed_things_score_is_what_its_likes_make_of_its_square() {
        let mut space = Space::new(30, 30, 1.0);
        space.add_shape(Shape::new("a").point(3.0, 3.0, 0.0));
        space.add_shape(Shape::new("b").point(20.0, 20.0, 0.0));
        let file = file("maps: [ { id: a, type: near, shape: a, range: 30 }, { id: b, type: near, shape: b, range: 30 } ]\nrules: [ { id: r, things: { x: 1 }, group: [1, 2], likes: { a: { at: 1, weight: 0.5 }, b: { at: 0, weight: 0.3 } } } ]");
        let placed = report(&file, &space, 1);
        let found = placed.report("r").unwrap();
        assert!(!placed.items.is_empty());
        for item in &placed.items {
            let square = found.square_of(&space, item).unwrap();
            let likes = found.likes(square);
            assert_eq!(likes.len(), 2);
            let product: f32 = likes.iter().map(|x| x.factor).product();
            assert!((product - item.score).abs() < 1e-5);
        }
    }
}
