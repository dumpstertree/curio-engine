use crate::prefab_step::PrefabStep;
use crate::prefab_types::PrefabGameObjectRaw;

/// What one composition can be taken back and forward to.
#[derive(Debug, Default)]
pub struct PrefabHistory {
    undo: Vec<PrefabStep>,
    redo: Vec<PrefabStep>,
    /// What the editor last wrote to the file, `None` before the first edit.
    saved: Option<PrefabGameObjectRaw>,
}

impl PrefabHistory {
    pub const MAX_STEPS: usize = 200;

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether the file is still what the editor left. If not, undoing would throw away what something else wrote.
    pub fn fits(&self, file: &PrefabGameObjectRaw) -> bool {
        self.saved.as_ref() == Some(file)
    }

    /// Takes in an edit made to `before`. One that `continues` the last edit is undone together with it.
    pub fn edited(&mut self, before: PrefabStep, now: &PrefabGameObjectRaw, continues: bool) {
        self.redo.clear();
        self.saved = Some(now.clone());
        if continues && self.can_undo() {
            return;
        }
        if self.undo.len() == Self::MAX_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(before);
    }

    pub fn undo(&mut self, now: PrefabStep) -> Option<PrefabStep> {
        let step = self.undo.pop()?;
        self.redo.push(now);
        self.saved = Some(step.raw.clone());
        Some(step)
    }

    pub fn redo(&mut self, now: PrefabStep) -> Option<PrefabStep> {
        let step = self.redo.pop()?;
        self.undo.push(now);
        self.saved = Some(step.raw.clone());
        Some(step)
    }
}
