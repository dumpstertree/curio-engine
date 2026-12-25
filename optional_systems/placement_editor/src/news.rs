use crate::Outcome;

/// What the worker has to say.
pub enum News {
    Filled(Outcome),
    /// One of the seeds strip.
    Strip(Outcome),
    /// The job of this key is over.
    Finished(u64),
    Failed(String),
}
