use curio_core::GpuProfile;
use serde::Serialize;

/// GPU pass times over the run. `mean` averages only the steps whose pass times arrived, since a step without a capture renders nothing.
#[derive(Default, Clone, Serialize)]
pub struct GpuReport {
    pub available: bool,
    // set when the device cannot record timestamps, so the report says so in words
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub measured_steps: u64,
    pub last: Option<GpuProfile>,
    pub mean: Option<GpuProfile>,
}

impl GpuReport {
    pub fn record(&mut self, gpu: &GpuProfile) {
        self.available |= gpu.available;
        self.note = if self.available { None } else { Some("GPU timing unavailable: the device has no timestamp-query support".to_string()) };
        if !gpu.is_measured() {
            return;
        }
        self.measured_steps += 1;
        self.last = Some(gpu.clone());
        self.mean
            .get_or_insert_with(GpuProfile::new)
            .accumulate(gpu);
    }

    pub fn finished(&self) -> GpuReport {
        let mut report = self.clone();
        if let Some(mean) = report.mean.as_mut() {
            mean.scale(1.0 / report.measured_steps.max(1) as f64);
        }
        report
    }
}
