#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use curio_editor_api::{FacetRenderer, SceneObject};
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
}
