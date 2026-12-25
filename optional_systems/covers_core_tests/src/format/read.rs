#[cfg(test)]
mod tests {
    use covers_core::{Cover, CoverFile, CoverOptions, Ground, STARTING_POINTS};

    fn wrong(text: &str) -> String {
        let (file, fixes) = CoverFile::read(text);
        // whatever came of it can be grown and written
        let cover = Cover::new(&file, &Ground::patch(3.0, 3.0), &CoverOptions::default());
        cover.build(&cover.tiles().iter().map(|x| (*x, 0)).collect::<Vec<_>>());
        cover.stain([0.0; 2], [1.0; 2], 4.0);
        assert!(CoverFile::read(&file.write()).1.is_empty(), "{text}");
        fixes
            .iter()
            .chain(&cover.fixes)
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
            ("grass: 4", "a cover has no such field"),
            ("layers: 4", "should be a list of layers"),
            ("layers: [4]", "is not a layer"),
            ("layers: [{ id: a }]", "has no element"),
            ("layers: [{ id: a, element: tree }]", "there is no element `tree`"),
            ("layers: [{ id: a, element: strand }, { id: a, element: strand }]", "another layer has this id"),
            ("layers: [{ id: a, element: strand, density: -4 }]", "outside 0 to 4000; made 0"),
            ("layers: [{ id: a, element: strand, density: .nan }]", "outside"),
            ("layers: [{ id: a, element: strand, height: tall }]", "should be a number or { value, vary, by }"),
            ("layers: [{ id: a, element: strand, height: { value: 1, by: hills } }]", "there is no field `hills`"),
            ("layers: [{ id: a, element: strand, height: { value: 1, along: [] } }]", "takes no `along`"),
            ("layers: [{ id: a, element: strand, colour_by: hills }]", "there is no field `hills`"),
            ("layers: [{ id: a, element: strand, colours: red }]", "should be a list of colour pairs"),
            ("layers: [{ id: a, element: chip, height: 2 }]", "a chip layer has no such field"),
            ("layers: [{ id: a, element: chip, needs: { sun: [0, 1] } }]", "has a map or field `sun`"),
            ("layers: [{ id: a, element: chip, needs: [sun] }]", "should be names, each with [lowest, highest]"),
            ("layers: [{ id: a, element: chip, clear: { road: 2 } }]", "has no shape `road`"),
            ("layers: [{ id: a, element: card, picture: oak.png }]", "there is no picture `oak.png`"),
            ("layers: [{ id: a, element: model, models: [a.glb] }]", "there is no model `a.glb`"),
            ("layers: [{ id: a, element: model }]", "names no model"),
            ("fields: 3", "should be names, each with its settings"),
            ("fields: { a: 3 }", "should be a list of settings"),
            ("fields: { a: { size: 0 } }", "outside 0.05"),
            ("fields: { a: { paint: mine } }\nlayers: [{ id: a, element: chip }]", "has no map `mine`"),
            ("maps: [{ id: a, type: sideways }]", "there is no map type"),
            ("near: 30\nfar: 20", "is not further than `near`"),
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
            for cut in (0..text.len()).step_by(23) {
                wrong(&text[..cut]);
            }
            for (from, to) in [(": ", ": -"), ("0.", "1e30"), ("[", "{"), ("strand", "chip"), ("density", "size"), ("value", "vary")] {
                wrong(&text.replace(from, to));
            }
        }
    }
}
