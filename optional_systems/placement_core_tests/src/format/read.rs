#[cfg(test)]
mod tests {
    use crate::checks::{holds, report};
    use placement_core::{ListKind, PlacementFile, STARTING_POINTS, Setting, sample_space, sample_spaces};

    #[test]
    fn what_is_broken_falls_back_and_says_so() {
        for (text, says) in [
            ("rules: [ {id: a", "not YAML"),
            ("- 1\n- 2", "not a list of fields"),
            ("rules: 3", "should be a list"),
            ("rules: [ 5 ]", "left out"),
            ("rules: [ { things: { a: 1 } } ]", "has no id"),
            ("rules: [ { id: a }, { id: a } ]", "renamed a_2"),
            ("rules: [ { id: a, spacing: -4 } ]", "made 0"),
            ("rules: [ { id: a, spacing: .nan } ]", "made 0"),
            ("rules: [ { id: a, spacing: [1] } ]", "should be a number"),
            ("rules: [ { id: a, group: [4, 1] } ]", "swapped"),
            ("rules: [ { id: a, needs: { m: 7 } } ]", "outside 0 to 1"),
            ("rules: [ { id: a, turn: sideways } ]", "should be any"),
            ("rules: [ { id: a, wobble: 1 } ]", "no such field"),
            ("maps: [ { id: m, type: magic } ]", "no map type `magic`"),
            ("maps: [ { id: m, type: mix, how: worst } ]", "should be one of"),
            ("format: 9", "format 1 only"),
            ("preview: { stand_ins: { w: [] } }", "should be a number or"),
        ] {
            let (file, fixes) = PlacementFile::read(text);
            assert!(fixes.iter().any(|x| x.to_string().contains(says)), "{text}: {fixes:?}");
            for (_, space) in sample_spaces().into_iter().take(2) {
                file.place(&space, 1);
            }
        }
    }

    #[test]
    fn a_file_damaged_anywhere_never_panics() {
        for (_, text) in STARTING_POINTS {
            let space = sample_space("Street").unwrap();
            for i in (0..text.len()).step_by(41) {
                let cut = &text[..i];
                let holed = format!("{}{}", cut, &text[(i + 7).min(text.len())..]);
                let swapped = text.replacen(|c: char| c.is_ascii_digit(), "-99999999", 1 + i % 5);
                for text in [cut, &holed, &swapped] {
                    let (file, _) = PlacementFile::read(text);
                    let placed = report(&file, &space, 1);
                    holds(&file, &space, &placed);
                }
            }
        }
    }

    #[test]
    fn numbers_and_names_can_be_written_the_short_way() {
        let (file, fixes) = PlacementFile::read("rules: [ { id: a, things: [oak, 7], group: 3, needs: { m: 0.5 }, likes: { m: 0.2 }, tags: wet, around: { things: moss } } ]");
        assert!(fixes.is_empty(), "{fixes:?}");
        let rule = file.find(ListKind::Rules, "a").unwrap();
        assert_eq!(rule.get("things").amounts(), [("oak".to_string(), 1.0), ("7".to_string(), 1.0)]);
        assert_eq!(rule.get("group").span(), [3.0, 3.0]);
        assert_eq!(rule.get("needs").needs(), [("m".to_string(), [0.5, 0.5])]);
        assert_eq!(rule.get("tags").names(), ["wet"]);
        assert!(matches!(rule.get("around"), Setting::Around(x) if x.len() == 1));
    }
}
