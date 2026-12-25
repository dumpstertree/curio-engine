use curio_editor_api::DrawnVegetation;
use ext_rendering::VegetationSettings;
use ext_rendering::data::mesh::Vertex;
use std::sync::Arc;

/// What a view needs to draw `vertices` as the vegetation shader does, for a mesh of the same corners.
pub fn vegetation(vertices: impl IntoIterator<Item = Vertex>, settings: &[VegetationSettings]) -> Arc<DrawnVegetation> {
    let weights = vertices
        .into_iter()
        .map(|v| [v.color[0], v.color[1], v.color[2], v.color[3], v.uv1[0], v.uv1[1]])
        .collect();
    Arc::new(DrawnVegetation {
        weights,
        layers: VegetationSettings::uniforms(settings),
    })
}
