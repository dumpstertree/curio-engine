use curio_core::Vector3;

/// One particle as a camera-ready quad: corners are `center ± axis_x ± axis_y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleQuad {
    pub center: Vector3,
    /// Half the quad's width, pointing along its right edge.
    pub axis_x: Vector3,
    /// Half the quad's height, pointing along its top edge.
    pub axis_y: Vector3,
    /// rgba, 0 to 1.
    pub color: [f32; 4],
    /// The texture rectangle: left, top, right, bottom in uv space.
    pub uv: [f32; 4],
}
