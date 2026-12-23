/// What a fetch did to the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportReport {
    /// The design's own name.
    pub name: String,
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Compositions whose board is not in the design any more. Their files are kept.
    pub gone: Vec<String>,
    pub warnings: Vec<String>,
}

impl ImportReport {
    pub fn summary(&self) -> String {
        let parts: Vec<String> = [(self.added, "new"), (self.updated, "updated"), (self.unchanged, "unchanged"), (self.gone.len(), "no longer in the design")]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
        parts.join(", ")
    }
}
