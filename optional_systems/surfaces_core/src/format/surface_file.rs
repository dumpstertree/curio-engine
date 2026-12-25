use crate::{Fix, OWN_MAPS, Owner, PartFile, Setting, field, read, write};
use placement_core::PlacementFile;
use std::collections::BTreeMap;

/// A `.surface` file: what the surface is laid with, how it has aged and what marks are on it.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceFile {
    /// The surface's own fields. Only those the file sets.
    pub settings: BTreeMap<String, Setting>,
    pub base: PartFile,
    pub pattern: PartFile,
    /// Holds `maps` and nothing else, in placement's own format.
    pub ground: PlacementFile,
    /// From the bottom up.
    pub layers: Vec<PartFile>,
}

impl Default for SurfaceFile {
    fn default() -> SurfaceFile {
        SurfaceFile {
            settings: BTreeMap::new(),
            base: PartFile::new(Owner::Base, "base"),
            pattern: PartFile::new(Owner::Pattern, "pattern"),
            ground: PlacementFile::default(),
            layers: vec![],
        }
    }
}

impl SurfaceFile {
    /// Reads a file, putting right whatever is broken or out of range. Never fails: the worst file is an empty surface.
    pub fn read(text: &str) -> (SurfaceFile, Vec<Fix>) {
        read::read(text)
    }

    pub fn write(&self) -> String {
        write::write(self)
    }

    pub fn get(&self, name: &str) -> Setting {
        match (self.settings.get(name), field(name, Owner::Surface)) {
            (Some(x), _) => x.clone(),
            (None, Some(field)) => field.default.setting(),
            (None, None) => Setting::Number(0.0),
        }
    }

    pub fn number(&self, name: &str) -> f32 {
        self.get(name).number()
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).text().to_string()
    }

    pub fn layer(&self, id: &str) -> Option<&PartFile> {
        self.layers.iter().find(|x| x.id == id)
    }

    /// The names of the ground's maps it reads.
    pub fn map_names(&self) -> Vec<String> {
        let mut out = vec![self.text("age_by")];
        for layer in self.layers.iter().filter(|x| x.on) {
            for name in ["needs", "likes"] {
                if let Setting::Spans(list) = layer.get(name) {
                    out.extend(list.into_iter().map(|x| x.0));
                }
            }
        }
        out.retain(|x| !x.is_empty() && !OWN_MAPS.contains(&x.as_str()));
        out.sort();
        out.dedup();
        out
    }

    /// The names of the pictures of the artist's its marks are.
    pub fn picture_names(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for name in self.layers.iter().map(|x| x.text("picture")) {
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// The `n`th of the seeds the designer approved, or `n` itself when there are none.
    pub fn approved_seed(&self, n: u64) -> u64 {
        match self.get("seeds") {
            Setting::Numbers(list) if !list.is_empty() => list[(n % list.len() as u64) as usize] as u64,
            _ => n,
        }
    }

    /// An id none of `taken` has yet, made from `name`.
    pub fn new_id(taken: &[PartFile], name: &str) -> String {
        let base: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let base = if base.is_empty() { "layer".to_string() } else { base };
        (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") })
            .find(|x| taken.iter().all(|p| p.id != *x))
            .unwrap()
    }
}
