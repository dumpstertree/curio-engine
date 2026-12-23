use std::path::PathBuf;

/// What the user asked for that ends work on the open project.
#[derive(Debug, Clone)]
pub enum Leave {
    Open(PathBuf),
    Close,
    Quit,
}
