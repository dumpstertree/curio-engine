//! Reads what cargo says while it builds a game: how far it is, and each warning or error as one message.

pub mod build_message;
pub mod build_progress;
pub mod cargo_reader;

pub use build_message::BuildMessage;
pub use build_progress::BuildProgress;
pub use cargo_reader::CargoReader;
