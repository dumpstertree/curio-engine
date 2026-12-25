#[cfg(test)]
mod tests {
    use piles_core::{Level, PileFile, PileOptions, STARTING_POINTS, Setting, ShapeType, build};

    fn fixed(text: &str) -> (PileFile, Vec<String>) {
        let (pile, fixes) = PileFile::read(text);
        build(&pile, &PileOptions::seed(1));
        (pile, fixes.iter().map(|x| x.to_string()).collect())
    }

    #[test]
    fn an_empty_file_is_an_empty_pile() {
        for text in ["", "  \n", "null", "format: 1\n"] {
            let (pile, fixes) = fixed(text);
            assert!(pile == PileFile::default() && fixes.is_empty(), "{text:?} {fixes:?}");
        }
    }

    #[test]
    fn the_example_in_the_docs_reads_without_a_fix() {
        let docs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/piles.md")).unwrap();
        let start = docs.find("```yaml\n").unwrap() + 8;
        let text = &docs[start..start + docs[start..].find("```").unwrap()];
        let (pile, fixes) = fixed(text);
        assert!(fixes.is_empty() && pile.pieces.len() == 2, "{fixes:?}");
        assert_eq!(pile.pieces[1].value("size").along.points, [[0.0, 1.0], [1.0, 0.4]]);
    }

    #[test]
    fn what_is_out_of_range_is_put_right_and_said() {
        let (pile, fixes) = fixed(
            "heap: { width: 900, nonsense: 1, outline: star }
colours: 7
levels: [{ from: 5 }, { from: 2, keep: 9 }]
pieces:
  - { id: a, shape: stone, count: 9000, size: .nan, rest: sideways, sink: { value: 0.2, vary: 40, out: [[0, 99]] } }
  - { id: a, shape: blob, petals: 3, on: maybe }
  - { shape: parts, parts: [{ shape: model }, { shape: rod, at: [1, 2] }, 5] }
  - 12
",
        );
        assert_eq!(pile.number("heap.width"), 50.0);
        assert_eq!(pile.text("heap.outline"), "round");
        assert_eq!(pile.pieces.len(), 3);
        assert_eq!(pile.pieces[0].number("count"), 500.0);
        assert_eq!(pile.pieces[0].number("size"), 0.3f32);
        assert_eq!(pile.pieces[1].shape, ShapeType::Stone);
        assert_ne!(pile.pieces[1].id, "a");
        assert_eq!(pile.pieces[2].parts.len(), 1);
        assert_eq!((pile.levels[0].from, pile.levels[1].keep), (0.0, 1.0));
        for word in [
            "heap.width",
            "heap.nonsense",
            "heap.outline",
            "colours",
            "levels/1/keep",
            "pieces/a/count",
            "pieces/a/size",
            "pieces/a/rest",
            "blob",
            "petals",
            "maybe",
            "renamed",
            "`model`",
            "/at",
            "pieces/3",
        ] {
            let word = if word == "maybe" { "pieces/a/on" } else { word };
            assert!(fixes.iter().any(|x| x.contains(word)), "nothing said of {word}: {fixes:#?}");
        }
    }

    #[test]
    fn what_is_not_a_pile_falls_back_and_says_so() {
        for text in ["pieces: [ {shape: stone", "- 1\n- 2", "just words", "pieces: 4", "heap: 3", "levels: []", "levels: x", "\u{0}\u{1}", "{1: 2}"] {
            let (_, fixes) = fixed(text);
            assert!(!fixes.is_empty(), "{text:?}");
        }
        assert_eq!(fixed("levels: 2").0.levels, Level::defaults()[..2]);
    }

    #[test]
    fn no_broken_file_panics() {
        // each starting point with bytes knocked out of it, and with its numbers replaced
        for (_, text) in STARTING_POINTS {
            for n in 0..60usize {
                let mut bytes = text.as_bytes().to_vec();
                for k in 0..4 {
                    let at = (n * 7919 + k * 104_729) % bytes.len();
                    bytes[at] = b" :,[]{}-0x\n"[(n + k) % 11];
                }
                fixed(&String::from_utf8_lossy(&bytes));
            }
            for bad in ["-1", "0", "1e30", ".nan", ".inf", "none", "[]"] {
                let text: String = text
                    .split_inclusive(' ')
                    .enumerate()
                    .map(|(i, x)| if i % 3 == 0 && x.starts_with(|c: char| c.is_ascii_digit()) { format!("{bad} ") } else { x.to_string() })
                    .collect();
                fixed(&text);
            }
        }
    }

    #[test]
    fn an_outline_is_a_name_or_a_curve() {
        let (pile, fixes) = fixed("heap: { outline: [[0, 1], [0.5, 0.4]] }\npieces: [{ id: a, shape: disc }]\n");
        assert!(fixes.is_empty() && matches!(pile.get("heap.outline"), Setting::Curve(_)));
    }
}
