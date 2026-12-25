#[cfg(test)]
mod tests {
    use crate::checks::file;
    use placement_core::{NameKind, Space, sample_space};

    const TEXT: &str = "maps:\n  - { id: a, type: near, shape: pole, range: 3 }\n  - { id: b, type: mix, maps: [a] }\n  - { id: t, type: trace, trace: left }\nareas: [ { id: in, needs: { b: [0.1, 1] } } ]\ngathered: [ { id: g, things: { crumb: 1 }, needs: { a: [0, 1] } } ]\nrules:\n  - { id: one, areas: [in], things: { x: 1 }, around: [g], leaves: { left: 2 } }\n  - { id: two, likes: { a: 1 }, things: { x: 1 }, around: [ { things: { y: 1 }, needs: { a: [0, 1] } } ] }\npreview: { things: { x: { size: 2 } }, stand_ins: { a: 0.5 } }\n";

    #[test]
    fn a_rename_reaches_everything_that_uses_the_name() {
        let mut file = file(TEXT);
        let space = Space::new(9, 9, 1.0);
        let before = file.check(&space).len();
        assert!(file.rename(NameKind::Map, "a", "near pole"));
        assert!(file.rename(NameKind::Area, "in", "inside"));
        assert!(file.rename(NameKind::Gathered, "g", "bits"));
        assert!(file.rename(NameKind::Thing, "x", "post"));
        assert!(file.rename(NameKind::Trace, "left", "marks"));
        assert_eq!(file.check(&space).len(), before, "{:?}", file.check(&space));
        assert_eq!(file.uses(NameKind::Map, "near pole"), ["rule two", "map b", "gathered piece bits"]);
        assert!(file.uses(NameKind::Map, "a").is_empty());
        assert_eq!(file.looks[0].id, "post");
        assert!(file.stand_ins.contains_key("near pole"));
        assert!(!file.rename(NameKind::Map, "b", "near pole"), "the name is taken");
        assert!(!file.rename(NameKind::Rule, "one", "uno"), "its random choices come from its id");
    }

    #[test]
    fn a_map_is_used_by_rules_through_what_is_between() {
        let file = file(TEXT);
        let mut rules = file.rules_using(NameKind::Map, "a");
        rules.sort();
        assert_eq!(rules, ["one", "two"]);
        assert_eq!(file.rules_using(NameKind::Map, "b"), ["one"]);
        assert_eq!(file.names(NameKind::Thing), ["x", "y", "crumb"]);
    }

    #[test]
    fn names_nothing_supplies_and_loops_are_flagged_not_refused() {
        let file =
            file("maps:\n  - { id: a, type: mix, maps: [b, gone] }\n  - { id: b, type: mix, maps: [a] }\n  - { id: w, type: game }\nrules:\n  - { id: one, from: two, things: { x: 1 }, needs: { nowhere: [0, 1] }, clear: { fence: 2 } }\n  - { id: two, from: one, tags: [rare], areas: [void] }\n");
        let space = sample_space("Empty field").unwrap();
        let text = file
            .check(&space)
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        for says in ["no map `gone`", "no map `nowhere`", "no shape `fence`", "no tag `rare`", "no area `void`", "in a loop", "mixed from itself", "does not supply this map"] {
            assert!(text.contains(says), "{says} is not in:\n{text}");
        }
        let placed = file.place(&space, 1);
        assert_eq!(placed.fixes.len(), file.check(&space).len());
        assert!(placed.items.is_empty(), "both take the tag no square has");
    }
}
