use crate::build::{BuildMessage, BuildProgress};
use crate::log_level::LogLevel;
use std::io::{BufReader, Read};

/// Sorts cargo's plain output into progress and whole messages. Cargo's own warnings run over several lines
/// with nothing to mark the last, so one is held until something else begins.
#[derive(Default)]
pub struct CargoReader {
    held: Option<BuildMessage>,
}

impl CargoReader {
    /// Takes one line, or one redraw of the progress bar. Returns the message it completes and the progress it reports.
    pub fn read(&mut self, line: &str) -> (Vec<BuildMessage>, Option<BuildProgress>) {
        let line = strip_ansi(line);
        let line = line.trim_end();
        if line.is_empty() {
            return (vec![], None);
        }
        if let Some(progress) = BuildProgress::parse(line) {
            return (vec![], Some(progress));
        }

        let level = if line.starts_with("error") {
            Some(LogLevel::Error)
        } else if line.starts_with("warning") {
            Some(LogLevel::Warn)
        } else if is_status(line) {
            Some(LogLevel::Info)
        } else {
            None
        };
        let Some(level) = level else {
            // more of the message before it
            match &mut self.held {
                Some(held) => {
                    held.text.push('\n');
                    held.text.push_str(line);
                }
                None => self.held = Some(BuildMessage::new(LogLevel::Info, line)),
            }
            return (vec![], None);
        };

        let mut done: Vec<BuildMessage> = self.finish().into_iter().collect();
        if level != LogLevel::Info {
            // a count of the messages before it
            if !(line.contains(" generated ") && line.contains(" warning")) {
                self.held = Some(BuildMessage::new(level, line));
            }
            return (done, None);
        }
        let status = line.trim_start().to_string();
        done.push(BuildMessage::new(level, status.clone()));
        let waiting = BuildProgress { detail: status, ..BuildProgress::default() };
        (done, Some(waiting))
    }

    /// Reads cargo's plain output until it ends. The progress bar is redrawn with a carriage return, so that ends a line too.
    pub fn follow(output: impl Read, mut on_read: impl FnMut(Vec<BuildMessage>, Option<BuildProgress>)) {
        let mut reader = CargoReader::default();
        let mut line = Vec::new();
        for byte in BufReader::new(output).bytes().map_while(Result::ok) {
            if byte != b'\n' && byte != b'\r' {
                line.push(byte);
                continue;
            }
            let (messages, progress) = reader.read(&String::from_utf8_lossy(&line));
            line.clear();
            on_read(messages, progress);
        }
        let (mut messages, progress) = reader.read(&String::from_utf8_lossy(&line));
        messages.extend(reader.finish());
        on_read(messages, progress);
    }

    /// The message still held, once the output has ended.
    pub fn finish(&mut self) -> Option<BuildMessage> {
        self.held.take()
    }
}

/// Cargo right-aligns the verb of a status line to 12 columns: `   Compiling serde v1.0.0`.
fn is_status(line: &str) -> bool {
    let (Some(verb), Some(rest)) = (line.get(..12), line.get(12..)) else {
        return false;
    };
    let verb = verb.trim_start();
    rest.starts_with(' ') && verb.starts_with(|c: char| c.is_ascii_uppercase()) && verb.chars().all(|c| c.is_ascii_alphabetic())
}

/// Drops the codes (`ESC[...` up to a letter) that colour text and clear the progress bar.
pub fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        } else {
            out.push(c);
        }
    }
    out
}
