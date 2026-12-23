#[cfg(test)]
mod tests {
    use crate::text::{TextFile, TextFiles};
    use crate::yaml::{SpanKind, Spans, YamlError, lines};
    use std::{fs, path::Path, time::Duration};

    /// The text with each key as <key> and each comment as (comment).
    fn marked(text: &str) -> String {
        Spans::of(text)
            .into_iter()
            .map(|(range, kind)| match kind {
                SpanKind::Key => format!("<{}>", &text[range]),
                SpanKind::Value => text[range].to_string(),
                SpanKind::Comment => format!("({})", &text[range]),
            })
            .collect()
    }

    /// Writes as another program would, at a later time than the last write.
    fn write(path: &str, text: &str) {
        fs::write(path, text).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
            .unwrap();
    }

    fn temp(name: &str, text: &str) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name).to_string_lossy().to_string();
        fs::write(&path, text).unwrap();
        (dir, path)
    }

    #[test]
    fn keys_and_comments_are_told_from_values() {
        assert_eq!(marked("a: 1"), "<a>: 1");
        assert_eq!(marked("a b: c # d"), "<a b>: c (# d)");
        assert_eq!(marked("- a: x\n  b: y"), "- <a>: x\n  <b>: y");
        assert_eq!(marked("size: { w: 1, h: [2, 3] }"), "<size>: { <w>: 1, <h>: [2, 3] }");
        assert_eq!(marked("\"a: b\": c"), "<\"a: b\">: c");
    }

    #[test]
    fn hashes_colons_and_quotes_inside_a_value_belong_to_it() {
        assert_eq!(marked("a: x#y"), "<a>: x#y");
        assert_eq!(marked("url: http://x"), "<url>: http://x");
        assert_eq!(marked("a: '# no: x' # yes"), "<a>: '# no: x' (# yes)");
        assert_eq!(marked("a: don't # yes\nb: 1"), "<a>: don't (# yes\n)<b>: 1");
        assert_eq!(marked("a: \"x \\\" # no\""), "<a>: \"x \\\" # no\"");
    }

    #[test]
    fn a_block_of_text_is_all_value() {
        assert_eq!(marked("map: |\n  # . #\n\n  a: b\nnext: 1"), "<map>: |\n  # . #\n\n  a: b\n<next>: 1");
        assert_eq!(marked("- map: |2-\n    #\n  next: 1"), "- <map>: |2-\n    #\n  <next>: 1");
    }

    #[test]
    fn spans_cover_the_text_even_when_it_is_broken() {
        for text in ["", "\n", "a: [1, {", "\"open\nb: 1", "é: ü # ñ\n- ' ", ":\n:: -", "a: |", "}]"] {
            let mut end = 0;
            for (range, _) in Spans::of(text) {
                assert_eq!(range.start, end, "{text:?}");
                end = range.end;
            }
            assert_eq!(end, text.len(), "{text:?}");
        }
    }

    #[test]
    fn a_mistake_is_found_with_its_line() {
        assert_eq!(YamlError::find("a: 1\nb: [1, 2]\n"), None);
        assert_eq!(YamlError::find(""), None);
        assert_eq!(YamlError::find("# only a comment\n"), None);
        assert_eq!(YamlError::find("a: 1\n---\nb: 2\n"), None);
        let error = YamlError::find("a: 1\nb: 2\n\tc: 3\n").unwrap();
        assert_eq!(error.line, Some(3), "{error:?}");
        for open in ["a: 1\nb: [1,\n\nc: 2\nd: 3\n", "a: 1\nb: {x: 1\nc: 2\n", "a: 1\nb: \"x\nc: 2\n", "a: 1\nb:2\n\nc: 3\n"] {
            assert_eq!(YamlError::find(open).unwrap().line, Some(2), "where it opens: {open:?}");
        }
        assert!(YamlError::find("a: 1\n---\nb: [\n").is_some());
        assert!(YamlError::find("a: 1\na: 2\n").is_some());
    }

    #[test]
    fn a_new_line_starts_where_the_next_entry_goes() {
        let indent = |text: &str| lines::new_line_indent(text, text.chars().count()).len();
        assert_eq!(indent("a: 1"), 0);
        assert_eq!(indent("a:\n  b: 1"), 2);
        assert_eq!(indent("a:"), 2);
        assert_eq!(indent("- a: 1"), 2);
        assert_eq!(indent("- a:"), 4);
        assert_eq!(indent("  - one"), 2);
        assert_eq!(indent("  # note:"), 2);
        assert_eq!(indent("é:\n    "), 4);
        assert_eq!(lines::new_line_indent("  a: 1", 0).len(), 0);
    }

    #[test]
    fn selected_lines_shift_together_and_stay_selected() {
        let mut text = "é: 1\n\nb: 2\nc: 3".to_string();
        let range = lines::shift_lines(&mut text, 1..11, false);
        assert_eq!(text, "  é: 1\n\n  b: 2\nc: 3");
        assert_eq!(range, 3..15);
        let range = lines::shift_lines(&mut text, range, true);
        assert_eq!(text, "é: 1\n\nb: 2\nc: 3");
        assert_eq!(range, 1..11);

        let mut text = " a: 1".to_string();
        assert_eq!(lines::shift_lines(&mut text, 0..0, true), 0..0);
        assert_eq!(text, "a: 1");
        assert_eq!(lines::line_start("é\nb\nc", 3), 4);
    }

    #[test]
    fn saving_changes_only_what_was_edited() {
        for text in ["# why\na:   1 # one\n\nb: 'x'", "a: 1\r\n# why\r\nb: 2\r\n", "a: 1\r\nb: 2\n"] {
            let (_dir, path) = temp("a.yaml", text);
            let mut file = TextFile::open(&path, true);
            assert!(!file.is_unsaved());
            file.text = file.text.replacen('1', "5", 1);
            assert!(file.is_unsaved());
            assert!(file.save());
            assert!(!file.is_unsaved());
            assert_eq!(fs::read_to_string(&path).unwrap(), text.replacen('1', "5", 1));
        }
    }

    #[test]
    fn a_file_changed_elsewhere_is_read_again() {
        let (_dir, path) = temp("a.yaml", "a: 1");
        let mut file = TextFile::open(&path, true);
        write(&path, "a: 2");
        file.sync();
        assert_eq!(file.text, "a: 2");
        assert!(!file.is_unsaved());
    }

    #[test]
    fn a_change_elsewhere_never_overwrites_or_is_overwritten_unasked() {
        let (_dir, path) = temp("a.yaml", "a: 1");
        for take_theirs in [true, false] {
            write(&path, "a: 1");
            let mut file = TextFile::open(&path, true);
            file.text = "a: mine".to_string();
            write(&path, "a: theirs");
            assert!(!file.save(), "saving waits for an answer");
            assert_eq!(fs::read_to_string(&path).unwrap(), "a: theirs");
            assert_eq!(file.text, "a: mine");

            file.settle(take_theirs);
            assert_eq!(file.text, if take_theirs { "a: theirs" } else { "a: mine" });
            assert_eq!(file.is_unsaved(), !take_theirs);
            assert!(file.save());
            assert_eq!(fs::read_to_string(&path).unwrap(), file.text);
        }
    }

    #[test]
    fn unsaved_text_brings_back_a_deleted_file() {
        let (_dir, path) = temp("a.yaml", "a: 1");
        let mut file = TextFile::open(&path, true);
        file.text = "a: 2".to_string();
        fs::remove_file(&path).unwrap();
        assert!(file.save());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a: 2");
    }

    #[test]
    fn unsaved_files_stay_open_and_follow_a_move() {
        let (dir, path) = temp("a.yaml", "a: 1");
        let other = dir.path().join("b.yaml").to_string_lossy().to_string();
        fs::write(&other, "b: 1").unwrap();
        let mut files = TextFiles::default();
        files.open(&path, true).text = "a: 2".to_string();
        files.open(&other, true);
        assert_eq!(files.open(&path, true).text, "a: 2");
        assert_eq!(files.unsaved(), vec![path.clone()]);

        let folder = dir.path().to_string_lossy().to_string();
        files.moved(&folder[..folder.len() - 1], Some("/elsewhere"));
        assert_eq!(files.unsaved(), vec![path.clone()], "only a whole folder name counts");
        let moved = dir.path().join("c.yaml").to_string_lossy().to_string();
        fs::rename(&path, &moved).unwrap();
        files.moved(&path, Some(&moved));
        assert_eq!(files.unsaved(), vec![moved.clone()]);
        assert!(files.save_all());
        assert_eq!(fs::read_to_string(&moved).unwrap(), "a: 2");
        assert!(!Path::new(&path).exists());

        files.open(&moved, true).text = "a: 3".to_string();
        files.moved(&folder, None);
        assert!(files.unsaved().is_empty());
    }
}
