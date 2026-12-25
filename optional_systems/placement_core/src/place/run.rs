use crate::place::step::Step;
use crate::{Item, Standing};

/// The last result of one seed, rule by rule.
#[derive(Default)]
pub struct Run {
    pub seed: u64,
    pub used: u64,
    pub steps: Vec<Step>,
    pub items: Vec<Item>,
    pub standing: Vec<Standing>,
}
