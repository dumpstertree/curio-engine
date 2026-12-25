use crate::BuiltView;
use piles_core::Built;
use std::rc::Rc;

// piles kept: the one shown, the seeds strip and a few the undo history may come back to
const KEPT: usize = 16;

/// Built piles by what they were built from, so a pile is built once and not every frame.
#[derive(Default)]
pub struct BuiltCache {
    entries: Vec<(u64, Rc<BuiltView>, u64)>,
    frame: u64,
}

impl BuiltCache {
    /// The pile built from `key`, built by `build` when it is not kept.
    pub fn get(&mut self, key: u64, build: impl FnOnce() -> Built) -> Rc<BuiltView> {
        self.frame += 1;
        let frame = self.frame;
        if let Some(entry) = self.entries.iter_mut().find(|x| x.0 == key) {
            entry.2 = frame;
            return entry.1.clone();
        }
        let view = Rc::new(BuiltView::new(build()));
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
