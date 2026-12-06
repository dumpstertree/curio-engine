use crate::{AudioGroupAsset, AudioPickMode};

/// Picks clips from an `AudioGroupAsset`, remembering the last pick and the shuffle order between calls.
/// `roll` returns a random number in `[0, 1)`; pass a fixed sequence to make picks repeatable.
#[derive(Clone, Debug, Default)]
pub struct AudioGroupPicker {
    last: Option<usize>,
    bag: Vec<usize>,
}
impl AudioGroupPicker {
    pub fn new() -> AudioGroupPicker {
        AudioGroupPicker::default()
    }
    /// The uid of the next clip, or `None` when the group has no clips.
    pub fn pick(&mut self, group: &AudioGroupAsset, roll: &mut impl FnMut() -> f32) -> Option<i16> {
        let count = group.clips.len();
        if count == 0 {
            return None;
        }
        let index = match group.pick {
            AudioPickMode::Random => weighted(group, None, roll),
            AudioPickMode::RandomNoRepeat if count > 1 => weighted(group, self.last, roll),
            AudioPickMode::RandomNoRepeat => 0,
            AudioPickMode::Shuffle => self.next_from_bag(count, roll),
        };
        self.last = Some(index);
        Some(group.clips[index].clip)
    }
    /// A value between `range[0]` and `range[1]`.
    pub fn roll_range(range: [f32; 2], roll: &mut impl FnMut() -> f32) -> f32 {
        range[0] + (range[1] - range[0]) * roll()
    }
    fn next_from_bag(&mut self, count: usize, roll: &mut impl FnMut() -> f32) -> usize {
        if self.bag.is_empty() || self.bag.iter().any(|&i| i >= count) {
            self.bag = (0..count).collect();
            // Fisher-Yates, popped from the back; keep the first of the new round off the last of the old one
            for i in (1..count).rev() {
                let j = pick_index(roll(), i + 1);
                self.bag.swap(i, j);
            }
            if count > 1 && self.bag.last().copied() == self.last {
                self.bag.swap(0, count - 1);
            }
        }
        self.bag.pop().unwrap_or(0)
    }
}
/// Weighted pick, leaving out `exclude`. Non-positive weights count as zero; if all are zero every clip is equally likely.
fn weighted(group: &AudioGroupAsset, exclude: Option<usize>, roll: &mut impl FnMut() -> f32) -> usize {
    let allowed = |i: usize| Some(i) != exclude;
    let total: f32 = group
        .clips
        .iter()
        .enumerate()
        .filter(|(i, _)| allowed(*i))
        .map(|(_, e)| e.weight.max(0.0))
        .sum();
    if total <= 0.0 {
        let candidates: Vec<usize> = (0..group.clips.len()).filter(|&i| allowed(i)).collect();
        return candidates[pick_index(roll(), candidates.len())];
    }
    let mut target = roll().clamp(0.0, 1.0) * total;
    let mut chosen = None;
    for (i, entry) in group.clips.iter().enumerate() {
        let weight = entry.weight.max(0.0);
        if !allowed(i) || weight <= 0.0 {
            continue;
        }
        chosen = Some(i);
        if target < weight {
            break;
        }
        target -= weight;
    }
    chosen.unwrap_or(0)
}
fn pick_index(roll: f32, len: usize) -> usize {
    ((roll.clamp(0.0, 1.0) * len as f32) as usize).min(len - 1)
}
