//! Curio::log before any host has set Services: a binary of its own, so nothing else sets them first.

use curio_core::{Curio, Services, Severity};

#[test]
fn logging_before_services_are_set_does_not_panic() {
    assert!(Services::try_get().is_none());
    Curio::log(Severity::Info, "Putting Curio on display...");
}
