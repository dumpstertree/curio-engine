use crate::git::GitBranch;

/// Something to do in a repository, one at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitJob {
    /// Look at the repository again without using the network.
    Refresh,
    Fetch,
    Pull,
    Switch(GitBranch),
}

impl GitJob {
    /// Whether it may change the project's files.
    pub fn changes_files(&self) -> bool {
        matches!(self, GitJob::Pull | GitJob::Switch(_))
    }
}
