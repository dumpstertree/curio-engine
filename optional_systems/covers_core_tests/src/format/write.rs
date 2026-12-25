#[cfg(test)]
mod tests {
    use covers_core::{CoverFile, STARTING_POINTS, Setting};

    const EVERYTHING: &str = "format: 1
name: All
note: A note
seeds: [4, 9]
placement: floor.placement
leaves: covered
ground_colour: '102030'
fields:
  zebra: { size: 3, from: 0.2, turn: 20, curve: [[0, 0], [0.5, 1], [1, 1]] }
  apple: { size: 2, paint: mine }
  plain: {}
maps:
  - { id: wet, type: tag, values: { wet: 1 } }
  - { id: steep, type: slope, steepest: 30 }
layers:
  - id: a
    name: Blades
    on: false
    element: strand
    density: { value: 40, by: zebra }
    height: { value: 0.4, vary: 0.2, by: apple }
    needs: { wet: [0.2, 0.9], zebra: [0, 0.5] }
    likes: { steep: { at: 0.1, weight: 0.6 } }
    clear: { road: 1.5 }
    colour_by: zebra
    tint: none
  - { id: b, element: card, picture: mine.png }
  - { id: c, element: model, models: { a.glb: 2, b.glb: 1 } }
";

    #[test]
    fn a_file_reads_back_as_it_was_written() {
        for text in STARTING_POINTS.iter().map(|x| x.1).chain([EVERYTHING]) {
            let (file, fixes) = CoverFile::read(text);
            assert!(fixes.is_empty(), "{fixes:?}");
            let written = file.write();
            let (again, fixes) = CoverFile::read(&written);
            assert!(fixes.is_empty(), "{fixes:?}\n{written}");
            assert_eq!(file, again);
            assert_eq!(written, again.write());
        }
    }

    #[test]
    fn everything_in_the_file_is_kept() {
        let (file, _) = CoverFile::read(EVERYTHING);
        let names: Vec<&str> = file.patterns.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(names, ["zebra", "apple", "plain"], "in the file's order");
        assert_eq!(file.ground.maps.len(), 2);
        assert_eq!((file.model_names(), file.picture_names()), (vec!["a.glb".to_string(), "b.glb".to_string()], vec!["mine.png".to_string()]));
        assert_eq!(file.layers[0].get("likes"), Setting::Spans(vec![("steep".to_string(), [0.1, 0.6])]));
        assert_eq!([file.approved_seed(0), file.approved_seed(3)], [4, 9]);
        let written = file.write();
        for wanted in ["weight: 0.6", "by: zebra", "clear:", "type: slope", "A note"] {
            assert!(written.contains(wanted), "no `{wanted}` in {written}");
        }
    }
}
