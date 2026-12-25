#[cfg(test)]
mod tests {
    use crate::checks::{count, distance, file, holds, report};
    use placement_core::{At, FIELDS, FieldKind, NameKind, Owner, PlaceOptions, PlacementFile, STARTING_POINTS, Setting, Shape, Space, Turn, sample_space, sample_spaces};

    #[test]
    fn the_same_file_space_and_seed_give_the_same_result() {
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            let space = sample_space(&file.space).unwrap();
            let placed = file.place(&space, 7);
            assert!(!placed.items.is_empty(), "{name}");
            assert_eq!(placed, file.place(&space.clone(), 7), "{name}");
            assert_ne!(placed.items, file.place(&space, 8).items, "{name}");
            // and through both files
            let (again, _) = PlacementFile::read(&file.write());
            let (space, fixes) = Space::read(&space.write());
            assert!(fixes.is_empty(), "{fixes:?}");
            assert_eq!(placed.items, again.place(&space, 7).items, "{name}");
        }
    }

    #[test]
    fn a_seed_gives_what_it_gave_before() {
        // a change here changes every level a game made from a seed
        let file = file("rules:\n  - { id: a, things: { x: 1, y: 1 }, group: [1, 3], around: [ { things: { z: 1 } } ] }\n");
        let placed = file.place(&Space::new(12, 12, 1.0), 1);
        let sum: f64 = placed
            .items
            .iter()
            .map(|x| (x.position[0] * 3.0 + x.position[2] * 7.0 + x.turn + x.scale) as f64)
            .sum();
        assert_eq!((placed.items.len(), (sum * 10.0).round() as i64), PINNED);
    }

    const PINNED: (usize, i64) = (104, 263_017);

    #[test]
    fn nothing_breaks_its_rule_on_any_sample_with_any_seed() {
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            for (_, space) in sample_spaces() {
                for seed in 1..4 {
                    holds(&file, &space, &report(&file, &space, seed));
                }
            }
            println!("{name} holds");
        }
    }

    #[test]
    fn a_rule_that_shares_nothing_can_move_without_changing_the_rest() {
        let mut space = Space::new(40, 20, 1.0);
        space.tag_where("left", |at| at[0] < 15.0);
        space.tag_where("right", |at| at[0] > 25.0);
        let one = "- { id: one, tags: [left], things: { a: 1 }, group: [1, 3], leaves: { t: 3 } }";
        let two = "- { id: two, tags: [right], things: { b: 1 }, spacing: 2 }";
        let three = "- { id: three, tags: [left], things: { c: 1 }, needs: { t: [0.2, 1] }, spacing: 0.5 }";
        let build = |rules: [&str; 3]| file(&format!("maps: [ {{ id: t, type: trace, trace: t }} ]\nrules:\n  {}\n", rules.join("\n  ")));
        let of = |file: &PlacementFile, rule: &str| {
            let items: Vec<_> = file
                .place(&space, 4)
                .items
                .into_iter()
                .filter(|x| x.rule == rule)
                .collect();
            assert!(!items.is_empty());
            items
        };
        let (before, after, first) = (build([one, two, three]), build([one, three, two]), build([two, one, three]));
        for rule in ["one", "two", "three"] {
            assert_eq!(of(&before, rule), of(&after, rule));
            assert_eq!(of(&before, rule), of(&first, rule));
        }
        // and `reseed` changes one rule alone
        let shuffled = build([one, "- { id: two, tags: [right], things: { b: 1 }, spacing: 2, reseed: 1 }", three]);
        assert_eq!(of(&before, "three"), of(&shuffled, "three"));
        assert_ne!(of(&before, "two"), of(&shuffled, "two"));
    }

    #[test]
    fn spacing_is_the_average_of_two_and_apart_counts_only_its_own() {
        let file = file("rules:\n  - { id: big, things: { b: 1 }, chance: 1, spacing: 6, max: 5 }\n  - { id: small, things: { s: 1 }, chance: 1, spacing: 1, max: 2000 }\n  - { id: rare, things: { r: 1 }, chance: 1, spacing: 0, apart: 9, max: 100 }\n");
        let space = Space::new(30, 30, 1.0);
        let placed = report(&file, &space, 1);
        holds(&file, &space, &placed);
        let nearest = |a: &str, b: &str| {
            let of = |x: &str| {
                placed
                    .items
                    .iter()
                    .filter(|i| i.rule == x)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            of(a)
                .iter()
                .flat_map(|x| {
                    of(b)
                        .into_iter()
                        .filter(|y| y.seed != x.seed)
                        .map(|y| distance(x, &y))
                        .collect::<Vec<_>>()
                })
                .fold(f32::MAX, f32::min)
        };
        assert!((3.5..4.0).contains(&nearest("big", "small")), "{}", nearest("big", "small"));
        assert!(nearest("rare", "rare") >= 9.0 && nearest("rare", "small") < 1.0);
        assert!(count(&placed, "small") > 300);
    }

    #[test]
    fn groups_go_down_together_and_things_gather_round() {
        let file = file("gathered:\n  - { id: ring, things: { g: 1 }, count: [3, 3], radius: [1, 2], spacing: 0.3 }\nrules:\n  - { id: a, things: { a: 1 }, chance: 0.05, max: 9, group: [3, 3], spacing: 1, apart: 8, around: [ring] }\n");
        let space = Space::new(40, 40, 1.0);
        let placed = report(&file, &space, 6);
        holds(&file, &space, &placed);
        let anchors: Vec<_> = placed.items.iter().filter(|x| x.around.is_none()).collect();
        assert_eq!(anchors.len(), 9);
        for anchor in &anchors {
            assert_eq!(anchors.iter().filter(|x| distance(x, anchor) < 7.0).count(), 3);
        }
        for (i, item) in placed
            .items
            .iter()
            .enumerate()
            .filter(|x| x.1.around.is_none())
        {
            let round: Vec<_> = placed
                .items
                .iter()
                .filter(|x| x.around == Some(i))
                .collect();
            assert!(
                !round.is_empty()
                    && round
                        .iter()
                        .all(|x| (0.99..2.01).contains(&distance(x, item)))
            );
        }
    }

    #[test]
    fn max_counts_for_the_space_or_for_each_hundred_open_units() {
        let make = |max: &str| file(&format!("rules: [ {{ id: a, things: {{ a: 1 }}, chance: 1, spacing: 0.1, {max} }} ]"));
        let mut space = Space::new(40, 20, 0.5);
        assert_eq!(count(&make("max: 7").place(&space, 1), "a"), 7);
        assert_eq!(count(&make("max: 7, max_per: hundred").place(&space, 1), "a"), 14);
        space.open.iter_mut().take(400).for_each(|x| *x = false);
        assert_eq!(count(&make("max: 7, max_per: hundred").place(&space, 1), "a"), 7);
    }

    #[test]
    fn scale_follows_fit_and_facing_follows_the_slope() {
        let mut space = Space::new(30, 10, 1.0);
        space.height = Some((0..300).map(|i| (i % 30) as f32 * 0.5).collect());
        let file = file("maps: [ { id: high, type: height, from: 0, to: 15 } ]\nrules: [ { id: a, things: { a: 1 }, likes: { high: { at: 1, weight: 1 } }, scale: [1, 3], scale_by_fit: 1, turn: down_slope, lift: [2, 2] } ]");
        let placed = file.place(&space, 3);
        let mut items = placed.items.clone();
        items.sort_by(|a, b| a.score.total_cmp(&b.score));
        assert!(items.len() > 10 && items.windows(2).all(|x| x[0].scale <= x[1].scale + 1e-5));
        assert!(items.last().unwrap().scale > 2.9);
        for item in &items {
            assert!((item.turn - 270.0).abs() < 0.01, "downhill is toward -x: {}", item.turn);
            assert!((item.position[1] - 2.0 - space.height_at([item.position[0], item.position[2]])).abs() < 1e-4);
        }
    }

    #[test]
    fn a_second_file_fills_over_the_first() {
        let first = file("rules: [ { id: a, things: { a: 1 }, spacing: 3, leaves: { shade: 4 }, max: 10 } ]");
        let second = file("maps: [ { id: dark, type: trace, trace: shade } ]\nrules: [ { id: b, things: { b: 1 }, needs: { dark: [0.4, 1] }, spacing: 1, max: 60 } ]");
        let space = Space::new(30, 30, 1.0);
        assert!(second.place(&space, 1).items.is_empty(), "there is no trace yet");
        let under = first.place(&space, 1);
        let over = second.place_with(&space, 1, &PlaceOptions { over: Some(&under), ..Default::default() });
        assert!(over.items.len() > 10 && over.items.iter().all(|x| x.rule == "b"));
        for item in &over.items {
            let nearest = under
                .items
                .iter()
                .map(|x| distance(x, item))
                .fold(f32::MAX, f32::min);
            assert!((2.0..3.8).contains(&nearest), "{nearest}");
        }
        assert_eq!(over.standing.len(), under.items.len() + over.items.len());
    }

    #[test]
    fn every_field_of_a_rule_changes_something() {
        let base = "maps: [ { id: m, type: near, shape: line, range: 9 } ]\nareas: [ { id: half, needs: { m: [0.3, 1] } } ]\ngathered: [ { id: g, things: { g: 1 } } ]\nrules:\n  - { id: other, things: { o: 1 }, max: 3 }\n  - { id: a, things: { a: 1 }, likes: { m: { at: 0.5, weight: 0.5 } } }\n";
        let mut space = Space::new(30, 30, 1.0);
        space.add_shape(Shape::new("line").line(&[[0.0, 15.0], [30.0, 15.0]]));
        space.tag_where("t", |at| at[0] < 10.0);
        let before = file(base).place(&space, 1);
        for field in FIELDS
            .iter()
            .filter(|x| x.takes(Owner::Rule) && x.name != "note")
        {
            let mut changed = file(base);
            let named = |x: &str| vec![x.to_string()];
            let setting = match (field.name, field.kind) {
                ("max", _) => Setting::Number(4.0),
                ("max_per", _) => Setting::Text("hundred".into()),
                ("chance", _) => Setting::Number(0.9),
                ("from", _) => {
                    changed.rules[1].settings.remove("things");
                    Setting::Text("other".into())
                }
                ("scale" | "lift" | "group", _) => Setting::Span([2.0, 3.0]),
                (_, FieldKind::Whole | FieldKind::Number) => Setting::Number(3.0),
                (_, FieldKind::Names(NameKind::Area)) => Setting::Names(named("half")),
                (_, FieldKind::Names(_)) => Setting::Names(named("t")),
                (_, FieldKind::Amounts(NameKind::Shape)) => Setting::Amounts(vec![("line".into(), 3.0)]),
                (_, FieldKind::Amounts(_)) => Setting::Amounts(vec![("new".into(), 3.0)]),
                (_, FieldKind::Needs) => Setting::Needs(vec![("m".into(), [0.5, 0.6])]),
                (_, FieldKind::Likes) => Setting::Likes(vec![]),
                (_, FieldKind::Turn) => Setting::Turn(Turn::Toward("line".into())),
                (_, FieldKind::At) => Setting::At(At::Along("line".into())),
                (_, FieldKind::Around) => Setting::Around(vec![placement_core::Around::Named("g".into())]),
                (_, FieldKind::Data) => Setting::Data([("k".to_string(), 1.into())].into_iter().collect()),
                other => panic!("{other:?} is not tried"),
            };
            // these two only show with another field set
            match field.name {
                "turn_vary" => changed.rules[1].set("turn", Setting::Turn(Turn::Toward("line".into()))),
                "scale_by_fit" => changed.rules[1].set("scale", Setting::Span([1.0, 2.0])),
                _ => {}
            }
            let compare = if matches!(field.name, "turn_vary" | "scale_by_fit") { changed.place(&space, 1) } else { before.clone() };
            changed.rules[1].set(field.name, setting);
            let after = changed.place(&space, 1);
            assert!(after.items != compare.items || after.traces != compare.traces, "{} does nothing", field.name);
        }
    }

    #[test]
    fn a_rule_starts_from_another_and_writes_only_what_differs() {
        let file = file("rules:\n  - { id: a, on: false, things: { a: 1 }, spacing: 3, max: 4 }\n  - { id: b, from: a, max: 6 }\n  - { id: c, from: b, things: { c: 1 } }\n");
        let c = file.resolved(&file.rules[2]);
        assert_eq!((c.get("spacing").number(), c.get("max").number()), (3.0, 6.0));
        assert_eq!(c.get("things").amounts(), [("c".to_string(), 1.0)]);
        let placed = file.place(&Space::new(30, 30, 1.0), 1);
        assert_eq!((count(&placed, "a"), count(&placed, "b"), count(&placed, "c")), (0, 6, 6));
    }
}
