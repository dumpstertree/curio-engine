/// How far a build is, counted in crates.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BuildProgress {
    pub done: usize,
    /// 0 until cargo knows how many there are, while it waits, downloads or plans.
    pub total: usize,
    /// The crates being built, or what cargo is doing before it gets to them.
    pub detail: String,
}

impl BuildProgress {
    /// Reads cargo's own progress bar: `Building [====>    ] 12/345: serde, wgpu`.
    pub fn parse(line: &str) -> Option<BuildProgress> {
        let rest = line.trim().strip_prefix("Building [")?;
        let (_, rest) = rest.split_once("] ")?;
        let (count, detail) = rest.split_once(':').unwrap_or((rest, ""));
        let (done, total) = count.split_once('/')?;
        Some(BuildProgress {
            done: done.trim().parse().ok()?,
            total: total.trim().parse().ok()?,
            detail: detail.trim().to_string(),
        })
    }

    /// Takes in what was read next. A line about one crate between two redraws must not empty the bar.
    pub fn advance(&mut self, next: BuildProgress) {
        if next.total > 0 || self.total == 0 {
            *self = next;
        }
    }

    /// From 0 to 1; None while the total is not known.
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f32 / self.total as f32).min(1.0))
    }
}
