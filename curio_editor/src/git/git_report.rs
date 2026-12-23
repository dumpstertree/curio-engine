use crate::git::{GitMessage, GitStatus};

/// What a job found and did.
#[derive(Debug, Default, Clone)]
pub struct GitReport {
    pub status: GitStatus,
    pub message: Option<GitMessage>,
    pub fetched: bool,
    /// The project's files may be different now.
    pub files_changed: bool,
}
