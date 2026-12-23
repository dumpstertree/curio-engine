use serde::{Deserialize, Serialize};
use std::cell::RefCell;

thread_local! {
    // draw sites sit deep inside render passes, so they report here rather than through every render signature
    static TALLY: RefCell<Vec<PassCounts>> = const { RefCell::new(Vec::new()) };
}

/// What was drawn under one name ("mesh", "shadow", "ui") during a frame.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassCounts {
    pub name: String,
    pub draws: u64,
    pub instances: u64,
    pub triangles: u64,
}

impl PassCounts {
    /// Count one draw call on this thread. Call it beside every `draw` and `draw_indexed`; `vertices` is per instance.
    pub fn count(name: &str, vertices: u32, instances: u32) {
        let (instances, triangles) = (instances as u64, (vertices / 3) as u64 * instances as u64);
        TALLY.with_borrow_mut(|tally| {
            PassCounts::merge_into(tally, PassCounts { name: name.to_string(), draws: 1, instances, triangles });
        });
    }

    /// Everything counted on this thread since the last call, one entry per name.
    pub fn drain() -> Vec<PassCounts> {
        TALLY.take()
    }

    /// The sum of `passes`, without a name.
    pub fn total(passes: &[PassCounts]) -> PassCounts {
        let mut total = PassCounts::default();
        for pass in passes {
            total.add(pass);
        }
        total
    }

    pub(crate) fn merge_into(list: &mut Vec<PassCounts>, counts: PassCounts) {
        match list.iter_mut().find(|x| x.name == counts.name) {
            Some(existing) => existing.add(&counts),
            None => list.push(counts),
        }
    }

    fn add(&mut self, other: &PassCounts) {
        self.draws += other.draws;
        self.instances += other.instances;
        self.triangles += other.triangles;
    }
}
