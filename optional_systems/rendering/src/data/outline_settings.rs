use serde::Serialize;

/// Where the outline finds edges and how dark it draws them; the defaults are the outline the engine drew before it had a record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OutlineSettings {
    /// Edge strength a pixel needs (0..1) before it is darkened; lower outlines more.
    pub threshold: f32,
    /// Scales the brightness (Sobel) edges; 0 outlines by depth only.
    pub color_edge_scale: f32,
    /// Scales the depth edges; 0 outlines by brightness only.
    pub depth_edge_scale: f32,
    /// Smallest jump in distance, in world units, that counts as a depth edge.
    pub depth_threshold: f32,
    /// How much an edge pixel is darkened: 0 leaves it, 1 makes it black.
    pub darkness: f32,
}
impl Default for OutlineSettings {
    fn default() -> Self {
        OutlineSettings {
            threshold: 0.25,
            color_edge_scale: 0.25,
            depth_edge_scale: 25.0,
            depth_threshold: 0.1,
            darkness: 0.7,
        }
    }
}
