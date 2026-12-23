#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitTone {
    Info,
    /// Refused, and the user can do something about it.
    Attention,
    Error,
}

/// How a job ended, for the git menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitMessage {
    pub tone: GitTone,
    pub text: String,
    /// The files the text is about.
    pub files: Vec<String>,
}

impl GitMessage {
    pub fn new(tone: GitTone, text: impl Into<String>) -> GitMessage {
        GitMessage { tone, text: text.into(), files: vec![] }
    }
}
