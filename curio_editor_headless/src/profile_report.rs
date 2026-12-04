use curio_core::FrameProfile;
use serde::Serialize;

/// What the headless runner writes to `profile_path`: the last step as it ran, and the mean cost per step over the run.
#[derive(Default, Clone, Serialize)]
pub struct ProfileReport {
    pub steps: u64,
    pub last: FrameProfile,
    pub mean: FrameProfile,
}

impl ProfileReport {
    pub fn record(&mut self, frame: &FrameProfile) {
        self.steps += 1;
        self.last = frame.clone();
        self.mean.accumulate(frame);
    }

    /// The report with `mean` divided down from the running sum.
    pub fn finished(&self) -> ProfileReport {
        let mut report = self.clone();
        if report.steps > 0 {
            report.mean.scale(1.0 / report.steps as f64);
        }
        report
    }
}
