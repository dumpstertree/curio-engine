use crate::laid_view::LaidView;
use std::rc::Rc;

// surfaces kept: the one shown, the ages strip and a few the undo history may come back to
const KEPT: usize = 24;

/// Laid surfaces by what they were made from, so one is made once and not every frame.
#[derive(Default)]
pub struct LaidCache {
    entries: Vec<(u64, Rc<LaidView>, u64)>,
    uses: u64,
}

impl LaidCache {
    /// The surface made from `key`, by `lay` when it is not kept.
    pub fn get(&mut self, key: u64, lay: impl FnOnce() -> LaidView) -> Rc<LaidView> {
        self.uses += 1;
        if let Some(entry) = self.entries.iter_mut().find(|x| x.0 == key) {
            entry.2 = self.uses;
            return entry.1.clone();
        }
        let view = Rc::new(lay());
        self.entries.push((key, view.clone(), self.uses));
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
