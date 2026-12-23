//! Fetching, pulling and switching branches of the repository a project is in. It only ever moves a branch forward:
//! nothing here merges, stashes or discards, so whatever would need that is refused with the reason.

pub mod git_branch;
pub mod git_job;
pub mod git_message;
pub mod git_repo;
pub mod git_report;
pub mod git_state;
pub mod git_status;

pub use git_branch::GitBranch;
pub use git_job::GitJob;
pub use git_message::{GitMessage, GitTone};
pub use git_repo::GitRepo;
pub use git_report::GitReport;
pub use git_state::GitState;
pub use git_status::GitStatus;
