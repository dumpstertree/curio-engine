use crate::git::GitBranch;

/// Where a repository stands, as of its last fetch.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GitStatus {
    /// The current branch, or a short commit id when none is checked out.
    pub branch: String,
    pub detached: bool,
    /// The branch it pulls from, such as "origin/main".
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    /// Newest first; remote ones only when there is no local branch of the same name.
    pub branches: Vec<GitBranch>,
}
