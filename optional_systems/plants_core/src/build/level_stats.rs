/// What a detail level costs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelStats {
    pub triangles: usize,
    pub stems: usize,
    pub leaves: usize,
    pub draw_calls: usize,
    /// Triangles by layer, parents first.
    pub layer_triangles: Vec<usize>,
}
