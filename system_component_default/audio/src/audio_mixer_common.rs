use curio_core::Ledger;

/// The mixer behind `SystemComponentDefaultAudio`, hiding which kira backend it runs on.
pub trait AudioMixerCommon {
    /// Carries out every instance's queued commands and writes back which sounds are still playing.
    fn tick(&mut self, ledgers: &mut Vec<Ledger>, dt: f64);
    /// Sounds currently held by the mixer, across all instances.
    fn voice_count(&self) -> usize;
}
