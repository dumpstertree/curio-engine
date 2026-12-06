use crate::LedgerAudio;
use curio_core::Ledger;

pub trait ExtensionsLedger {
    fn audio(&mut self) -> LedgerAudio<'_>;
}
impl ExtensionsLedger for Ledger {
    fn audio(&mut self) -> LedgerAudio<'_> {
        LedgerAudio::new(self)
    }
}
