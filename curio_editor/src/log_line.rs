use crate::log_level::LogLevel;
use std::path::Path;

/// One entry in the console: a whole message, which may be many lines long.
#[derive(Debug, Clone)]
pub struct LogLine {
    pub level: LogLevel,
    pub message: String,
    pub time: String,
    /// Whether the lines after the first are shown.
    pub open: bool,
}

impl LogLine {
    /// Errors start open, since they are what someone is looking for.
    pub fn new(level: LogLevel, message: String, time: String) -> LogLine {
        LogLine { level, message, time, open: level == LogLevel::Error }
    }

    pub fn headline(&self) -> &str {
        self.message.lines().next().unwrap_or_default()
    }

    pub fn rest(&self) -> Option<&str> {
        self.message
            .trim_end()
            .split_once('\n')
            .map(|(_, rest)| rest)
    }

    /// Where in the code a compiler message points: `src/lib.rs:12:5`, or only the file's name when it is outside the project.
    pub fn place(&self) -> Option<&str> {
        self.rest()?
            .lines()
            .find_map(|line| line.trim_start().strip_prefix("--> "))
            .map(|place| if Path::new(place).is_absolute() { place.rsplit(['/', '\\']).next().unwrap_or(place) } else { place })
    }
}
