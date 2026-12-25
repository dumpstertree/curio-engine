#[cfg(test)]
mod tests {
    use crate::checks::{file, report};
    use placement_core::{Shape, Space};
    use std::sync::Arc;

    fn map(space: &Space, maps: &str, id: &str) -> Arc<Vec<f32>> {
        let file = file(&format!("maps:\n{maps}\nrules: [ {{ id: a, things: {{ a: 1 }} }} ]"));
        report(&file, space, 1).reports[0].maps[id].clone()
    }

    fn at(space: &Space, values: &[f32], x: f32, z: f32) -> f32 {
        values[space.square_at([x, z]).unwrap()]
    }

    // a lamp at the left, and a wall with a gap at the far end
    fn walled() -> Space {
        let mut space = Space::new(21, 21, 1.0);
        space.add_shape(Shape::new("lamp").point(4.5, 4.5, 0.0));
        space.add_shape(Shape::new("wall").line(&[[10.0, 0.0], [10.0, 14.0]]));
        space
    }

    #[test]
    fn near_fades_is_stopped_and_goes_round() {
        let space = walled();
        let maps =
            "  - { id: open, type: near, shape: lamp, range: 20 }\n  - { id: hid, type: near, shape: lamp, range: 20, blocked_by: [wall] }\n  - { id: round, type: near, shape: lamp, range: 40, blocked_by: [wall], path: around }\n  - { id: down, type: near, shape: lamp, range: 20, out: [1, 0] }";
        let open = map(&space, maps, "open");
        assert_eq!(at(&space, &open, 4.5, 4.5), 1.0);
        assert!((at(&space, &open, 14.5, 4.5) - 0.5).abs() < 1e-5);
        assert!((at(&space, &map(&space, maps, "down"), 14.5, 4.5) - 0.5).abs() < 1e-5);
        assert_eq!(at(&space, &map(&space, maps, "down"), 4.5, 4.5), 0.0);
        let hid = map(&space, maps, "hid");
        assert_eq!(at(&space, &hid, 14.5, 4.5), 0.0);
        assert_eq!(at(&space, &hid, 9.5, 4.5), at(&space, &open, 9.5, 4.5));
        let round = map(&space, maps, "round");
        // by way of the gap below the wall: about 10 + 11 units and not 10
        let by_way = (1.0 - at(&space, &round, 14.5, 4.5)) * 40.0;
        assert!((20.0..25.0).contains(&by_way), "{by_way}");
        assert!((at(&space, &round, 9.5, 4.5) - 0.875).abs() < 1e-4);
    }

    #[test]
    fn near_adds_up_only_when_asked() {
        let mut space = Space::new(20, 3, 1.0);
        space.add_shape(Shape::new("lamp").point(5.5, 1.5, 0.0).point(9.5, 1.5, 0.0));
        let maps = "  - { id: one, type: near, shape: lamp, range: 8 }\n  - { id: sum, type: near, shape: lamp, range: 8, add: true }";
        assert!((at(&space, &map(&space, maps, "one"), 7.5, 1.5) - 0.75).abs() < 1e-5);
        assert_eq!(at(&space, &map(&space, maps, "sum"), 7.5, 1.5), 1.0);
        assert!((at(&space, &map(&space, maps, "sum"), 15.5, 1.5) - 0.25).abs() < 1e-5);
    }

    #[test]
    fn tag_height_slope_game_and_mix() {
        let mut space = Space::new(10, 10, 1.0);
        space.height = Some((0..100).map(|i| (i % 10) as f32).collect());
        space.tag_where("a", |at| at[0] < 5.0);
        space.tag_where("b", |at| at[1] < 5.0);
        space
            .maps
            .insert("mine".to_string(), (0..100).map(|i| i as f32 / 100.0).collect());
        let maps = "  - { id: tag, type: tag, values: { a: 0.4, b: 0.9 }, other: 0.1 }\n  - { id: high, type: height, from: 0, to: 9 }\n  - { id: low, type: height, from: 9, to: 0 }\n  - { id: steep, type: slope, steepest: 90 }\n  - { id: mine, type: game }\n  - { id: least, type: mix, maps: [tag, high] }\n  - { id: most, type: mix, maps: [tag, high], how: highest }\n  - { id: sum, type: mix, maps: [tag, high], how: sum }\n  - { id: times, type: mix, maps: [tag, high], how: product }\n  - { id: bent, type: height, from: 0, to: 9, curve: [[0, 1], [1, 0]] }";
        let get = |id: &str, x: f32, z: f32| at(&space, &map(&space, maps, id), x, z);
        assert_eq!((get("tag", 1.5, 1.5), get("tag", 1.5, 7.5), get("tag", 7.5, 7.5)), (0.9, 0.4, 0.1));
        assert!((get("high", 3.5, 0.5) - 1.0 / 3.0).abs() < 1e-5 && (get("low", 3.5, 0.5) - 2.0 / 3.0).abs() < 1e-5);
        assert!((get("steep", 5.5, 5.5) - 0.5).abs() < 1e-5, "it rises 1 for 1: 45 degrees");
        assert_eq!(get("mine", 2.5, 1.5), 0.12);
        assert!((get("least", 9.5, 9.5) - 0.1).abs() < 1e-6 && (get("most", 9.5, 9.5) - 1.0).abs() < 1e-6);
        assert!((get("sum", 3.5, 7.5) - (0.4 + 1.0 / 3.0)).abs() < 1e-5 && (get("times", 3.5, 7.5) - 0.4 / 3.0).abs() < 1e-5);
        assert!((get("bent", 3.5, 0.5) - 2.0 / 3.0).abs() < 1e-5);
    }

    #[test]
    fn noise_and_stir_differ_by_seed_and_fill_the_range() {
        let space = Space::new(60, 60, 1.0);
        let file = file("maps: [ { id: n, type: noise, size: 6 }, { id: s, type: height, from: -1, to: 1, stir: 0.5 } ]\nrules: [ { id: a, things: { a: 1 } } ]");
        let of = |seed: u64, id: &str| report(&file, &space, seed).reports[0].maps[id].clone();
        for id in ["n", "s"] {
            let values = of(1, id);
            assert_eq!(values, of(1, id));
            assert_ne!(values, of(2, id));
            assert!(values.iter().all(|x| (0.0..=1.0).contains(x)));
            let (low, high) = values
                .iter()
                .fold((1.0f32, 0.0f32), |a, x| (a.0.min(*x), a.1.max(*x)));
            assert!(low < 0.15 && high > 0.85, "{id} {low} {high}");
        }
    }

    #[test]
    fn a_rule_reads_only_what_earlier_rules_left() {
        let space = Space::new(20, 20, 1.0);
        let file = file("maps: [ { id: t, type: trace, trace: t } ]\nrules:\n  - { id: a, things: { a: 1 }, max: 1, leaves: { t: 4 } }\n  - { id: b, things: { b: 1 }, max: 1, leaves: { t: 2 } }\n  - { id: c, things: { c: 1 } }");
        let placed = report(&file, &space, 1);
        assert!(placed.reports[0].maps["t"].iter().all(|x| *x == 0.0));
        let one = &placed.items[0];
        let second = &placed.reports[1].maps["t"];
        assert_eq!(at(&space, second, one.position[0], one.position[2]), 1.0);
        let filled = second.iter().filter(|x| **x > 0.0).count();
        assert!((35..60).contains(&filled), "a disc of radius 4: {filled}");
        assert_eq!(placed.reports[2].maps["t"], placed.traces["t"]);
        assert_ne!(placed.reports[2].maps["t"], *second);
    }
}
