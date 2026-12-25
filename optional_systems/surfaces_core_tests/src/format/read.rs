#[cfg(test)]
mod tests {
    use crate::checks::room;
    use surfaces_core::{STARTING_POINTS, Surface, SurfaceFile, SurfaceOptions};

    fn wrong(text: &str) -> String {
        let (file, fixes) = SurfaceFile::read(text);
        // whatever came of it can be made and written
        let options = SurfaceOptions { texels: 4.0, ..Default::default() };
        let surface = Surface::new(&file, &room(2.0, 2.0), &options);
        assert!(!surface.make_all().sheets.is_empty(), "{text}");
        Surface::new(&file, &room(2.0, 2.0), &SurfaceOptions { over: true, ..options }).make_all();
        assert!(SurfaceFile::read(&file.write()).1.is_empty(), "{text}");
        fixes
            .iter()
            .chain(&surface.fixes)
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_broken_file_falls_back_and_says_what_it_changed() {
        for (text, wanted) in [
            ("[1, 2", "is not YAML"),
            ("- a\n- b", "is not a list of fields"),
            ("format: 7", "knows format 1 only"),
            ("crypt: 4", "a surface has no such field"),
            ("age: 3", "outside 0 to 1; made 1"),
            ("age: .nan", "outside"),
            ("age_by: ages", "has no map `ages`"),
            ("base: 4", "should be a list of settings"),
            ("base: { colours: red }", "should be a list of colours"),
            ("pattern: { kind: marble }", "there is no `marble`"),
            ("pattern: { size: [1, 2, 3] }", "should be two numbers"),
            ("pattern: { size: [0, .inf] }", "outside 0.05 to 50"),
            ("pattern: { joint: 12 34 }", "should be a colour"),
            ("layers: 4", "should be a list of layers"),
            ("layers: [4]", "is not a layer"),
            ("layers: [{ id: a }]", "has no type"),
            ("layers: [{ id: a, type: ivy }]", "there is no layer type `ivy`"),
            ("layers: [{ id: a, type: chip }, { id: a, type: chip }]", "another layer has this id"),
            ("layers: [{ id: a, type: chip, amount: -4 }]", "outside 0 to 1; made 0"),
            ("layers: [{ id: a, type: chip, follows: joints }]", "a chip layer has no such field"),
            ("layers: [{ id: a, type: stain, follows: walls }]", "there is no `walls`"),
            ("layers: [{ id: a, type: stain, needs: { wet: [0, 1] } }]", "has no map `wet`"),
            ("layers: [{ id: a, type: stain, needs: [wet] }]", "should be names, each with [lowest, highest]"),
            ("layers: [{ id: a, type: stain, clear: { door: 2 } }]", "has no shape `door`"),
            ("layers: [{ id: a, type: stain, with_age: [[0, 1], [1, 0]] }]", "wear never heals"),
            ("layers: [{ id: a, type: mark }]", "names no picture"),
            ("layers: [{ id: a, type: mark, picture: sun.png }]", "there is no picture `sun.png`"),
            ("layers: [{ id: a, type: run, at: lamp }]", "nothing here is called `lamp`"),
            ("maps: [{ id: a, type: sideways }]", "there is no map type"),
        ] {
            let said = wrong(text);
            assert!(said.contains(wanted), "`{text}` said `{said}` and not `{wanted}`");
        }
        assert_eq!(wrong(""), "");
        assert_eq!(wrong("format: 1\nlayers: []\n"), "");
    }

    #[test]
    fn no_way_of_cutting_or_changing_a_file_panics() {
        for (_, text) in STARTING_POINTS {
            for cut in (0..text.len()).step_by(29) {
                wrong(&text[..cut]);
            }
            for (from, to) in [(": ", ": -"), ("0.", "1e30"), ("0.", "0.0000"), ("[", "{"), ("stain", "crack"), ("amount", "size"), ("missing", "run")] {
                wrong(&text.replace(from, to));
            }
        }
    }
}
