use crate::runner::SHARED_DATA;
use curio_core::PassCounts;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_millis(500);

/// The running game's numbers for the status bar and profiler, averaged over half a second so the numbers can be read.
pub struct FrameStats {
    pub fps: f64,
    pub cpu_ms: f64,
    /// None while no GPU time has been measured, or when the device cannot measure it.
    pub gpu_ms: Option<f64>,
    /// The frame rate over the slowest 1% of the last 15 seconds.
    pub low_fps: f64,
    /// The longest time between two frames in the last 15 seconds.
    pub worst_ms: f64,
    pub draws: u64,
    /// Bytes this process holds in memory: the editor and the game share it.
    pub memory: Option<u64>,
    since: Option<(Instant, u64)>,
}

impl FrameStats {
    pub fn new() -> FrameStats {
        FrameStats {
            fps: 0.0,
            cpu_ms: 0.0,
            gpu_ms: None,
            low_fps: 0.0,
            worst_ms: 0.0,
            draws: 0,
            memory: None,
            since: None,
        }
    }

    pub fn refresh(&mut self) {
        let now = Instant::now();
        if self.since.is_some_and(|(start, _)| now - start < WINDOW) {
            return;
        }
        let shared_data = SHARED_DATA.lock();
        let Some(newest) = shared_data.profile_history.back() else { return };
        let frame = newest.frame;
        self.draws = PassCounts::total(&newest.passes).draws;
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

        let mut intervals: Vec<f64> = shared_data.frame_intervals.iter().copied().collect();
        drop(shared_data);
        intervals.sort_by(|a, b| b.total_cmp(a));
        if let Some(worst) = intervals.first() {
            let slowest = &intervals[..intervals.len().div_ceil(100)];
            self.low_fps = slowest.len() as f64 / slowest.iter().sum::<f64>();
            self.worst_ms = worst * 1000.0;
        }
        self.memory = resident_memory();
    }

    /// Starts a new window, so time spent paused does not count as slow frames.
    pub fn restart(&mut self) {
        self.since = None;
    }
}

/// Linux only: elsewhere the profiler leaves the number out.
fn resident_memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kib: u64 = line.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kib * 1024)
}
