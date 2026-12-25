use crate::RuleReport;
use crate::place::map_context::Traces;

/// Where a run stood after one rule, so it can go on from there when only later rules change.
pub struct Step {
    /// Made of everything the rule and those before it went by.
    pub key: u64,
    pub items: usize,
    pub standing: usize,
    pub traces: Traces,
    pub report: RuleReport,
}
