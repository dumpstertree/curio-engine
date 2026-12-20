use crate::ProfileSample;
use serde::{Deserialize, Serialize};

/// GPU time per rendering pass, read back from timestamp queries a frame or more after the passes ran.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuProfile {
    /// False when the device cannot record timestamps, so GPU timing is unavailable.
    pub available: bool,
    pub total_micros: f64,
    pub samples: Vec<ProfileSample>,
}

impl GpuProfile {
    pub fn new() -> GpuProfile {
        GpuProfile { available: true, total_micros: 0.0, samples: vec![] }
    }

    pub fn unavailable() -> GpuProfile {
        GpuProfile::default()
    }

    /// True once pass times have arrived; an available profile is empty while it waits for them.
    pub fn is_measured(&self) -> bool {
        !self.samples.is_empty()
    }

    /// Add a sample, replacing any of the same name: a newer measurement of the same passes supersedes the older one.
    pub fn set(&mut self, sample: ProfileSample) {
        self.samples.retain(|x| x.name != sample.name);
        self.samples.push(sample);
        self.total_micros = self.samples.iter().map(|x| x.micros).sum();
    }

    /// Sum another measurement into this one, for averaging over many frames.
    pub fn accumulate(&mut self, other: &GpuProfile) {
        self.available |= other.available;
        for sample in other.samples.iter() {
            self.total_micros += sample.micros;
            ProfileSample::merge_into(&mut self.samples, sample.clone());
        }
    }

    pub fn scale(&mut self, factor: f64) {
        self.total_micros *= factor;
        for sample in self.samples.iter_mut() {
            sample.scale(factor);
        }
    }
}
