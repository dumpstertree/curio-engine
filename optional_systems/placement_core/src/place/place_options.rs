use crate::Placed;
use std::sync::atomic::{AtomicBool, Ordering};

/// How a space is filled, other than by its rules.
#[derive(Default, Clone, Copy)]
pub struct PlaceOptions<'a> {
    /// Also says what stopped each rule on each square. Slower, and larger.
    pub report: bool,
    /// Fills the space over this result: its things keep their room and its traces can be read.
    pub over: Option<&'a Placed>,
    /// Gives up soon after this is set.
    pub cancel: Option<&'a AtomicBool>,
}

impl PlaceOptions<'_> {
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.is_some_and(|x| x.load(Ordering::Relaxed))
    }
}
