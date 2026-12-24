use crate::export::{Exported, GameFiles, Platform};
use std::path::Path;

/// A platform that is listed but cannot be exported to yet.
pub struct Planned {
    pub id: &'static str,
    pub name: &'static str,
}

impl Platform for Planned {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn makes(&self) -> &'static str {
        ""
    }

    fn blocker(&self) -> Option<String> {
        Some(format!("Games cannot be exported for {} yet", self.name))
    }

    fn pack(&self, _: &GameFiles, _: &Path, _: &Path, _: &dyn Fn(&str) -> Result<(), String>) -> Result<Exported, String> {
        Err(self.blocker().unwrap_or_default())
    }
}
