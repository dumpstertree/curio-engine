use crate::GrownView;
use std::rc::Rc;

// frames after which one that is not shown lets go of its tiles
const RESTS: u64 = 3;
// covers kept: the one shown, the seeds strip and a few the undo history may come back to
const KEPT: usize = 12;

/// Grown covers by what they were grown from, so a cover is grown once and not every frame.
#[derive(Default)]
pub struct GrownCache {
    entries: Vec<(u64, Rc<GrownView>, u64)>,
    frame: u64,
}

impl GrownCache {
    /// The cover grown from `key`, by `grow` when it is not kept.
    pub fn get(&mut self, key: u64, grow: impl FnOnce() -> GrownView) -> Rc<GrownView> {
        let frame = self.frame;
        if let Some(entry) = self.entries.iter_mut().find(|x| x.0 == key) {
            entry.2 = frame;
            return entry.1.clone();
        }
        let view = Rc::new(grow());
        self.entries.push((key, view.clone(), frame));
        if self.entries.len() > KEPT {
            self.entries.sort_by_key(|x| std::cmp::Reverse(x.2));
            self.entries.truncate(KEPT);
        }
        view
    }

    /// Once a frame, after everything is drawn.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        for (_, view, used) in &self.entries {
            if used + RESTS < self.frame {
                view.rest();
            }
        }
    }

    pub fn has(&self, key: u64) -> bool {
        self.entries.iter().any(|x| x.0 == key)
    }
}
