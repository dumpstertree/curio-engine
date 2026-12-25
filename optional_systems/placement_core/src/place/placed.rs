use crate::{Fix, Item, RuleReport, Standing};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What goes where. Give it to a second file's `place_with` to fill the same space further.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placed {
    /// In the order they were placed.
    pub items: Vec<Item>,
    /// Everything that takes up room, also from the results this one was placed over.
    pub standing: Vec<Standing>,
    /// What the rules left behind, a value for each square.
    pub traces: BTreeMap<String, Arc<Vec<f32>>>,
    /// What stopped each rule, in the order they ran; empty unless a report was asked for.
    pub reports: Vec<RuleReport>,
    /// What was wrong with the space, and names nothing supplied.
    pub fixes: Vec<Fix>,
}

impl Placed {
    pub fn report(&self, rule: &str) -> Option<&RuleReport> {
        self.reports.iter().find(|x| x.rule == rule)
    }
}
