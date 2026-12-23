use crate::runner::SHARED_DATA;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_millis(500);

/// The running game's speed for the status bar, averaged over half a second so the numbers can be read.
pub struct FrameStats {
    pub fps: f64,
    pub cpu_ms: f64,
    /// None while no GPU time has been measured, or when the device cannot measure it.
    pub gpu_ms: Option<f64>,
    since: Option<(Instant, u64)>,
}

impl FrameStats {
    pub fn new() -> FrameStats {
        FrameStats { fps: 0.0, cpu_ms: 0.0, gpu_ms: None, since: None }
    }

    pub fn refresh(&mut self) {
        let now = Instant::now();
        if self.since.is_some_and(|(start, _)| now - start < WINDOW) {
            return;
        }
        let shared_data = SHARED_DATA.lock();
        let Some(newest) = shared_data.profile_history.back() else { return };
        let frame = newest.frame;
        let Some((start, first)) = self.since.replace((now, frame)) else { return };
        let frames = frame.saturating_sub(first) as usize;
        if frames == 0 {
            return;
        }

        self.fps = frames as f64 / (now - start).as_secs_f64();
        let recent = || shared_data.profile_history.iter().rev().take(frames);
        self.cpu_ms = recent().map(|p| p.total_micros).sum::<f64>() / recent().count() as f64 / 1000.0;
        let gpu: Vec<f64> = recent()
            .filter_map(|p| p.gpu.as_ref())
            .filter(|g| g.is_measured())
            .map(|g| g.total_micros)
            .collect();
        self.gpu_ms = (!gpu.is_empty()).then(|| gpu.iter().sum::<f64>() / gpu.len() as f64 / 1000.0);
    }

    /// Starts a new window, so time spent paused does not count as slow frames.
    pub fn restart(&mut self) {
        self.since = None;
    }
}
