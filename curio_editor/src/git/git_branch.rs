/// A branch that can be switched to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBranch {
    pub name: String,
    /// The remote it is on, for a branch this machine does not have yet.
    pub remote: Option<String>,
    /// When it last changed, in git's words: "3 days ago".
    pub age: String,
}
