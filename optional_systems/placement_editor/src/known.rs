use placement_core::NameKind;
use std::collections::{BTreeMap, HashMap};

/// What the inspector's widgets know of the file and the space: the names there are to pick from, and how often each map
/// has each value.
#[derive(Default, Clone)]
pub struct Known {
    pub names: HashMap<NameKind, Vec<String>>,
    /// For each map, how many open squares have a value in each of `BARS` even steps from 0 to 1.
    pub bars: BTreeMap<String, Vec<u32>>,
}

pub const BARS: usize = 40;

impl Known {
    pub fn of(&self, kind: NameKind) -> &[String] {
        self.names
            .get(&kind)
            .map(|x| x.as_slice())
            .unwrap_or_default()
    }

    /// Whether something supplies the name. What a thing is called is the designer's to say.
    pub fn has(&self, kind: NameKind, name: &str) -> bool {
        kind == NameKind::Thing || self.of(kind).iter().any(|x| x == name)
    }
}
