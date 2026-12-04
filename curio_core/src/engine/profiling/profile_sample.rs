use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Time spent in one named piece of work during a frame, with an optional breakdown.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileSample {
    pub name: String,
    pub micros: f64,
    pub children: Vec<ProfileSample>,
}

impl ProfileSample {
    pub fn new(name: &str, micros: f64) -> ProfileSample {
        ProfileSample { name: name.to_string(), micros, children: vec![] }
    }

    /// A sample timed from `start` until now.
    pub fn since(name: &str, start: Instant) -> ProfileSample {
        ProfileSample::new(name, ProfileSample::elapsed_micros(start))
    }

    pub fn elapsed_micros(start: Instant) -> f64 {
        start.elapsed().as_secs_f64() * 1_000_000.0
    }

    /// Add a child, summing it into an existing child of the same name so repeated work (several ticks, seats) shows once.
    pub fn add_child(&mut self, child: ProfileSample) {
        ProfileSample::merge_into(&mut self.children, child);
    }

    /// Multiply this sample and its whole breakdown by `factor`.
    pub fn scale(&mut self, factor: f64) {
        self.micros *= factor;
        for child in self.children.iter_mut() {
            child.scale(factor);
        }
    }

    pub(crate) fn merge_into(list: &mut Vec<ProfileSample>, sample: ProfileSample) {
        match list.iter_mut().find(|x| x.name == sample.name) {
            Some(existing) => {
                existing.micros += sample.micros;
                for child in sample.children {
                    existing.add_child(child);
                }
            }
            None => list.push(sample),
        }
    }
}
