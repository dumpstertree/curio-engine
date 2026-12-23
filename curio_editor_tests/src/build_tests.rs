#[cfg(test)]
mod tests {
    use crate::build::{BuildMessage, BuildProgress, CargoReader};
    use crate::log_level::LogLevel;

    // as cargo 1.100 prints it to a pipe, with the progress bar forced on
    const OUTPUT: &str = "    Blocking waiting for file lock on build directory
   Compiling cg-dep v0.1.0 (/game/dep)
    Building [                             ] 0/3: cg-dep, unusedthing                     \r\u{1b}[K   Compiling cg-main v0.1.0 (/game)
    Building [==================>          ] 2/3: cg-main                                 \r\u{1b}[Kwarning: unused dependency `unusedthing`
 --> Cargo.toml:8:1
  |
8 | unusedthing={path=\"dep2\"}
  | ^^^^^^^^^^^^^^^^^^^^^^^^^
  |
  = note: `cargo::unused_dependencies` is set to `warn` by default
help: consider removing the dependency on `unusedthing`
warning: `cg-main` (manifest) generated 1 warning
error: could not compile `cg-main` (lib) due to 2 previous errors; 1 warning emitted
";

    fn read_all(output: &str) -> (Vec<BuildMessage>, Vec<BuildProgress>) {
        let mut reader = CargoReader::default();
        let (mut messages, mut progress) = (vec![], vec![]);
        for line in output.split(['\n', '\r']) {
            let (done, now) = reader.read(line);
            messages.extend(done);
            progress.extend(now);
        }
        messages.extend(reader.finish());
        (messages, progress)
    }

    #[test]
    fn each_warning_is_one_message() {
        let (messages, _) = read_all(OUTPUT);
        let levels: Vec<LogLevel> = messages.iter().map(|m| m.level).collect();
        assert_eq!(levels, [LogLevel::Info, LogLevel::Info, LogLevel::Info, LogLevel::Warn, LogLevel::Error], "{messages:#?}");
        assert_eq!(messages[1].text, "Compiling cg-dep v0.1.0 (/game/dep)");
        assert!(messages[3].text.starts_with("warning: unused dependency"));
        assert!(
            messages[3]
                .text
                .ends_with("help: consider removing the dependency on `unusedthing`")
        );
        assert_eq!(messages[3].text.lines().count(), 8);
        assert!(messages[4].text.starts_with("error: could not compile"));
    }

    #[test]
    fn progress_follows_cargos_bar() {
        let (_, progress) = read_all(OUTPUT);
        assert_eq!(progress[0].fraction(), None, "waiting has no length");
        assert!(progress[0].detail.starts_with("Blocking"));
        let counted: Vec<&BuildProgress> = progress.iter().filter(|p| p.total > 0).collect();
        assert_eq!((counted[1].done, counted[1].total, counted[1].detail.as_str()), (2, 3, "cg-main"));
        assert_eq!(counted[0].fraction(), Some(0.0));
        assert_eq!(BuildProgress::parse("   Compiling building v1.0.0"), None);
    }

    #[test]
    fn compiler_messages_are_read_whole() {
        let line = |level: &str, message: &str, rendered: &str| serde_json::json!({ "reason": "compiler-message", "message": { "level": level, "message": message, "rendered": rendered } }).to_string();
        let error = BuildMessage::from_json(&line("error", "mismatched types", "error[E0308]: mismatched types\n --> src/lib.rs:2:34\n  |\n\n")).unwrap();
        assert_eq!(error.level, LogLevel::Error);
        assert_eq!(error.text, "error[E0308]: mismatched types\n --> src/lib.rs:2:34\n  |");
        assert_eq!(
            BuildMessage::from_json(&line("warning", "unused import: `a`", "warning: unused import: `a`\n"))
                .unwrap()
                .level,
            LogLevel::Warn
        );

        for (level, text) in [("failure-note", "For more information"), ("error", "aborting due to 2 previous errors"), ("warning", "3 warnings emitted")] {
            assert_eq!(BuildMessage::from_json(&line(level, text, text)), None, "{text}");
        }
        assert_eq!(BuildMessage::from_json(r#"{"reason":"compiler-artifact"}"#), None);
        assert_eq!(BuildMessage::from_json("not json"), None);
    }
}
