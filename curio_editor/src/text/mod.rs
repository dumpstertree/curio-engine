//! Files edited as text: what is on disk, what is not saved yet, and keeping the two from overwriting each other.
mod text_file;
mod text_files;

pub use text_file::TextFile;
pub use text_files::TextFiles;
