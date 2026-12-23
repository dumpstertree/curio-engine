use crate::{GpuProfile, PassCounts, ProfileSample};
use serde::{Deserialize, Serialize};

/// Where the CPU time of one Curio frame went: `update`, `tick` and `render`, each broken down by plugin.
/// `gpu` is None until a renderer reports GPU timing; it holds the newest pass times that arrived during this frame.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameProfile {
    pub frame: u64,
    pub total_micros: f64,
    pub samples: Vec<ProfileSample>,
    #[serde(default)]
    pub gpu: Option<GpuProfile>,
    /// What this frame drew, by pass. Summing or scaling frames leaves it alone: it belongs to one frame.
    #[serde(default)]
    pub passes: Vec<PassCounts>,
}

impl FrameProfile {
    pub fn new(frame: u64) -> FrameProfile {
        FrameProfile {
            frame,
            total_micros: 0.0,
            samples: vec![],
            gpu: None,
            passes: vec![],
        }
    }

    /// Add a top-level sample, merging by name, and count it in the frame total.
    pub fn add(&mut self, sample: ProfileSample) {
        self.total_micros += sample.micros;
        ProfileSample::merge_into(&mut self.samples, sample);
    }

    /// Sum another frame into this one, for averaging over many frames.
    pub fn accumulate(&mut self, other: &FrameProfile) {
        self.frame = other.frame;
        for sample in other.samples.iter() {
            self.add(sample.clone());
        }
    }

    pub fn scale(&mut self, factor: f64) {
        self.total_micros *= factor;
        for sample in self.samples.iter_mut() {
            sample.scale(factor);
        }
    }
}
