use curio_core::FrameProfile;
use serde::Serialize;

/// What the headless runner writes to `profile_path`: the last and slowest steps as they ran, the mean cost per step,
/// and every step's total so a periodic spike shows its rhythm.
#[derive(Default, Clone, Serialize)]
pub struct ProfileReport {
    pub steps: u64,
    pub last: FrameProfile,
    pub slowest: FrameProfile,
    pub mean: FrameProfile,
    pub step_micros: Vec<f64>,
}

impl ProfileReport {
    pub fn record(&mut self, frame: &FrameProfile) {
        self.steps += 1;
        self.last = frame.clone();
        if frame.total_micros > self.slowest.total_micros {
            self.slowest = frame.clone();
        }
        self.step_micros.push(frame.total_micros);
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
