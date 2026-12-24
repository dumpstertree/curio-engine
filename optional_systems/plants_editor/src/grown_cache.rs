use crate::GrownView;
use plants_core::Grown;
use std::sync::Arc;

// plants kept: the one shown, the seeds strip and a few the undo history may come back to
const KEPT: usize = 16;

/// Grown plants by what they were grown from, so a plant is grown once and not every frame.
#[derive(Default)]
pub struct GrownCache {
    entries: Vec<(u64, Arc<GrownView>, u64)>,
    frame: u64,
}

impl GrownCache {
    /// The plant grown from `key`, grown by `grow` when it is not kept.
    pub fn get(&mut self, key: u64, grow: impl FnOnce() -> Grown) -> Arc<GrownView> {
        self.frame += 1;
        let frame = self.frame;
        if let Some(entry) = self.entries.iter_mut().find(|x| x.0 == key) {
            entry.2 = frame;
            return entry.1.clone();
        }
        let view = Arc::new(GrownView::new(grow()));
        self.entries.push((key, view.clone(), frame));
        if self.entries.len() > KEPT {
            self.entries.sort_by_key(|x| std::cmp::Reverse(x.2));
            self.entries.truncate(KEPT);
        }
        view
    }

    pub fn has(&self, key: u64) -> bool {
        self.entries.iter().any(|x| x.0 == key)
    }
}
