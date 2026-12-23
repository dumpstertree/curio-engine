use crate::log_level::LogLevel;

/// One thing cargo or the compiler had to say, however many lines it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildMessage {
    pub level: LogLevel,
    pub text: String,
}

impl BuildMessage {
    pub fn new(level: LogLevel, text: impl Into<String>) -> BuildMessage {
        BuildMessage { level, text: text.into() }
    }

    /// Reads a line cargo prints with `--message-format=json`; None for one that is not a message worth showing.
    pub fn from_json(line: &str) -> Option<BuildMessage> {
        let value: serde_json::Value = serde_json::from_str(line).ok()?;
        if value["reason"] != "compiler-message" {
            return None;
        }
        let message = &value["message"];
        let level = match message["level"].as_str()? {
            "error" | "error: internal compiler error" => LogLevel::Error,
            "warning" => LogLevel::Warn,
            // how to look the error codes up, after errors that name them already
            "failure-note" => return None,
            _ => LogLevel::Info,
        };
        // counts of the messages before them
        let summary = message["message"].as_str().unwrap_or_default();
        if summary.starts_with("aborting due to") || summary.ends_with("warnings emitted") || summary.ends_with("warning emitted") {
            return None;
        }
        Some(BuildMessage::new(level, message["rendered"].as_str()?.trim_end()))
    }
}
