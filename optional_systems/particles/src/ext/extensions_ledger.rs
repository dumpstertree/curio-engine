use crate::LedgerParticles;
use curio_core::Ledger;

pub trait ExtensionsLedger {
    fn particles(&mut self) -> LedgerParticles<'_>;
}
impl ExtensionsLedger for Ledger {
    fn particles(&mut self) -> LedgerParticles<'_> {
        LedgerParticles::new(self)
    }
}
