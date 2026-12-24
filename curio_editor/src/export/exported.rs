use std::path::PathBuf;

/// What an export left.
#[derive(Debug, Clone, Default)]
pub struct Exported {
    pub file: PathBuf,
    pub bytes: u64,
    /// What to know before giving it to players.
    pub notes: Vec<String>,
    /// What may keep it from working for some of them.
    pub warnings: Vec<String>,
}
