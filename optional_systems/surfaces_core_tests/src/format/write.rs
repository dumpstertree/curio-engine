#[cfg(test)]
mod tests {
    use surfaces_core::{STARTING_POINTS, Setting, SurfaceFile};

    const EVERYTHING: &str = "format: 1
name: All
note: A note
seeds: [4, 9]
age: 0.25
age_by: old
near: 2
placement: floor.placement
base: { colours: ['102030', '405060'], grit: 0 }
pattern: { kind: tiles, size: [1, 2], chequer: true, joint: '000000', turn: 30 }
maps:
  - { id: wet, type: tag, values: { wet: 1 } }
layers:
  - id: a
    name: Slime
    on: false
    type: growth
    with_age: [[0, 0], [0.5, 1]]
    follows: joints
    needs: { wet: [0.2, 0.9], up: [0, 0.5] }
    likes: { shade: { at: 0.1, weight: 0.6 } }
    clear: { door: 1.5 }
    leaves: slimy
  - { id: b, type: mark, picture: mine.png, at: shrine, offset: [0.5, -1], turn: 12 }
  - { id: c, type: run, rises: true, at: lamp }
";

    #[test]
    fn a_file_reads_back_as_it_was_written() {
        for text in STARTING_POINTS.iter().map(|x| x.1).chain([EVERYTHING]) {
            let (file, fixes) = SurfaceFile::read(text);
            assert!(fixes.is_empty(), "{fixes:?}");
            let written = file.write();
            let (again, fixes) = SurfaceFile::read(&written);
            assert!(fixes.is_empty(), "{fixes:?}\n{written}");
            assert_eq!(file, again);
            assert_eq!(written, again.write());
        }
    }

    #[test]
    fn everything_in_the_file_is_kept() {
        let (file, _) = SurfaceFile::read(EVERYTHING);
        assert_eq!(file.ground.maps.len(), 1);
        assert_eq!(file.layers[0].get("likes"), Setting::Spans(vec![("shade".to_string(), [0.1, 0.6])]));
        assert_eq!(file.layers[1].two("offset"), [0.5, -1.0]);
        let written = file.write();
        for wanted in ["weight: 0.6", "chequer: true", "clear:", "type: tag", "A note", "rises: true", "on: false"] {
            assert!(written.contains(wanted), "no `{wanted}` in {written}");
        }
    }
}
