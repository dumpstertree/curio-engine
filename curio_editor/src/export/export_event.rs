use crate::build::{BuildMessage, BuildProgress};
use crate::export::Exported;

/// What the thread that exports has to say.
pub enum ExportEvent {
    /// It started on another part of the work.
    Step(String),
    Progress(BuildProgress),
    Message(BuildMessage),
    Done(Result<Exported, String>),
}
