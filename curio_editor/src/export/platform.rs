use crate::export::linux::Linux;
use crate::export::planned::Planned;
use crate::export::{Exported, GameFiles};
use std::path::Path;

/// Somewhere a game can be exported to.
pub trait Platform: Sync {
    /// Names it in the project file and its folder in `export/`, so it never changes.
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// What an export makes, for the user.
    fn makes(&self) -> &'static str;
    /// Why this computer cannot export to it; None when it can.
    fn blocker(&self) -> Option<String>;
    /// Packs the built game into `out`, with `work` for what is only needed meanwhile. `step` tells the user what is
    /// going on, and fails once the export is cancelled.
    fn pack(&self, game: &GameFiles, work: &Path, out: &Path, step: &dyn Fn(&str) -> Result<(), String>) -> Result<Exported, String>;
}

/// Every platform, in the order the Export window lists them.
pub fn platforms() -> &'static [&'static dyn Platform] {
    &[&Linux, &Planned { id: "windows", name: "Windows" }, &Planned { id: "macos", name: "macOS" }]
}

pub fn platform(id: &str) -> Option<&'static dyn Platform> {
    platforms().iter().copied().find(|x| x.id() == id)
}

/// The one this computer runs, or the first.
pub fn own_platform() -> &'static dyn Platform {
    platform(std::env::consts::OS).unwrap_or(platforms()[0])
}
