#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use curio_core::{AssetDatabaseListing, Assets};
    use curio_editor_api::{FacetRenderer, SceneObject};
    use piles_core::STARTING_POINTS;
    use piles_editor::PileRenderer;

    #[test]
    fn a_pile_facet_with_no_asset_draws_nothing_and_does_not_panic() {
        if !gpu() {
            return;
        }
        let mut renderer = PileRenderer::default();
        let object = SceneObject {
            path: vec![0],
            name: "heap".into(),
            facet: "Pile".into(),
            fields: vec![("pile".into(), "missing.pile".into())],
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(std::slice::from_ref(&object), 0.0, &mut out);
        assert!(out.meshes.is_empty());
        assert_eq!(renderer.facets(), &["Pile"]);
        assert_eq!(renderer.describe(&object).title, "");
    }

    #[test]
    fn a_pile_facet_is_drawn_in_a_composition() {
        if !gpu() {
            return;
        }
        Assets::append_listing("piles/wall.pile".to_string(), 78, AssetDatabaseListing::Embedded(STARTING_POINTS[2].1.as_bytes().to_vec()));
        let mut renderer = PileRenderer::default();
        let fields = vec![("pile".to_string(), "piles/wall.pile".to_string()), ("seed".to_string(), "4".to_string()), ("cast_shadows".to_string(), "true".to_string())];
        let object = SceneObject {
            path: vec![0],
            name: "wall".into(),
            facet: "Pile".into(),
            fields,
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2.0, 0.0, 3.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(std::slice::from_ref(&object), 0.0, &mut out);
        let drawing: &curio_editor_api::Drawing = &out;
        assert_eq!(drawing.meshes.len(), 1, "one mesh");
        assert!(
            drawing
                .meshes
                .iter()
                .all(|m| m.texture.is_some() && m.matrix[3][0] == 2.0)
        );
        assert_eq!(renderer.describe(&object).title, "Pile");
    }
}
