/// What makes a mesh sway, let light through and show both its faces, as the engine's own vegetation shader draws it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrawnVegetation {
    /// For each vertex of the mesh, the colour and then the second uv that `ext_rendering::VegetationVertex` packs.
    pub weights: Vec<[f32; 6]>,
    /// What `ext_rendering::VegetationSettings::uniforms` gives.
    pub layers: Vec<[[f32; 4]; 4]>,
}
