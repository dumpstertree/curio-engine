use std::path::PathBuf;

/// What an export left.
#[derive(Debug, Clone)]
pub struct Exported {
    pub file: PathBuf,
    pub bytes: u64,
    /// The oldest glibc it starts with, such as `2.39`.
    pub glibc: Option<String>,
    /// Whether it brings libxkbcommon-x11, which small systems lack.
    pub keyboard: bool,
}
