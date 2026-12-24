#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use curio_core::{AssetDatabaseListing, Assets};
    use curio_editor_api::{FacetRenderer, SceneObject};
    use plants_core::STARTING_POINTS;
    use plants_editor::PlantRenderer;

    #[test]
    fn a_plant_facet_with_no_asset_draws_nothing_and_does_not_panic() {
        if !gpu() {
            return;
        }
        let mut renderer = PlantRenderer::default();
        let object = SceneObject {
            path: vec![0],
            name: "tree".into(),
            facet: "Plant".into(),
            fields: vec![("plant".into(), "missing.plant".into())],
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(&[object.clone()], 0.0, &mut out);
        assert!(out.meshes.is_empty());
        assert_eq!(renderer.facets(), &["Plant"]);
        assert_eq!(renderer.describe(&object).title, "");
    }

    #[test]
    fn a_plant_facet_is_drawn_in_a_composition() {
        if !gpu() {
            return;
        }
        Assets::append_listing("trees/oak.plant".to_string(), 77, AssetDatabaseListing::Embedded(STARTING_POINTS[0].1.as_bytes().to_vec()));
        let mut renderer = PlantRenderer::default();
        let fields = vec![("plant".to_string(), "trees/oak.plant".to_string()), ("seed".to_string(), "4".to_string()), ("cast_shadows".to_string(), "true".to_string())];
        let object = SceneObject {
            path: vec![0],
            name: "oak".into(),
            facet: "Plant".into(),
            fields,
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2.0, 0.0, 3.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(&[object.clone()], 0.0, &mut out);
        let drawing: &curio_editor_api::Drawing = &out;
        assert_eq!(drawing.meshes.len(), 2, "bark and leaves");
        assert!(
            drawing
                .meshes
                .iter()
                .all(|m| m.texture.is_some() && m.matrix[3][0] == 2.0)
        );
        assert_eq!(renderer.describe(&object).title, "Plant");
    }
}
