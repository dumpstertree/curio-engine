use serde::Deserialize;
use serde_yaml::{Deserializer, Value};

/// Why a text is not YAML, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct YamlError {
    /// Counted from 1; None for a problem with no single place.
    pub line: Option<usize>,
    pub message: String,
}

impl YamlError {
    /// The first mistake in `text`, which may hold several documents.
    pub fn find(text: &str) -> Option<YamlError> {
        // an empty file is fine, but the parser wants a document
        if text.trim().is_empty() {
            return None;
        }
        let error = Deserializer::from_str(text).find_map(|document| Value::deserialize(document).err())?;
        let mut message = error.to_string();
        let mut line = None;
        if let Some(at) = error.location() {
            line = Some(at.line());
            // the line is shown on its own
            message = message.replacen(&format!(" at line {} column {}", at.line(), at.column()), "", 1);
        }
        // where these start says more than where the parser gave up, which can be many lines further
        let unclosed = "a bracket or quote that opens here is not closed, or a comma is missing";
        for (opening, meaning) in [("while parsing a flow", unclosed), ("while scanning a quoted", unclosed), ("while scanning a simple key", "expected a key, a colon and a space")] {
            let Some((_, context)) = message.split_once(opening) else { continue };
            let opened_at = context
                .split_once(" at line ")
                .and_then(|(_, at)| at.split(' ').next()?.parse().ok());
            if opened_at.is_some() {
                line = opened_at;
                message = meaning.to_string();
                break;
            }
        }
        Some(YamlError { line, message })
    }
}
