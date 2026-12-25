#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use covers_core::STARTING_POINTS;
    use covers_editor::CoverRenderer;
    use curio_core::{AssetDatabaseListing, Assets};
    use curio_editor_api::{FacetRenderer, SceneObject};

    #[test]
    fn a_cover_facet_with_no_asset_draws_nothing_and_does_not_panic() {
        let Some(_turn) = gpu() else { return };
        let mut renderer = CoverRenderer::default();
        let object = SceneObject {
            path: vec![0],
            name: "field".into(),
            facet: "Cover".into(),
            fields: vec![("cover".into(), "missing.cover".into())],
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(std::slice::from_ref(&object), 0.0, &mut out);
        assert!(out.meshes.is_empty());
        assert_eq!(renderer.facets(), &["Cover"]);
        assert_eq!(renderer.describe(&object).title, "");
    }

    #[test]
    fn a_cover_facet_is_drawn_in_a_composition() {
        let Some(_turn) = gpu() else { return };
        Assets::append_listing("covers/meadow.cover".to_string(), 78, AssetDatabaseListing::Embedded(STARTING_POINTS[1].1.as_bytes().to_vec()));
        let mut renderer = CoverRenderer::default();
        let fields = vec![
            ("cover".to_string(), "covers/meadow.cover".to_string()),
            ("seed".to_string(), "4".to_string()),
            ("width".to_string(), "6".to_string()),
            ("depth".to_string(), "6".to_string()),
            ("stain".to_string(), "4".to_string()),
        ];
        let object = SceneObject {
            path: vec![0],
            name: "field".into(),
            facet: "Cover".into(),
            fields,
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2.0, 0.0, 3.0, 1.0]],
        };
        let mut out = Default::default();
        renderer.draw(std::slice::from_ref(&object), 0.0, &mut out);
        let drawing: &curio_editor_api::Drawing = &out;
        // a tile for each 4 metres it reaches into, and the stain under them
        assert_eq!(drawing.meshes.len(), 5);
        assert!(drawing.meshes.iter().all(|m| m.texture.is_some()));
        // about the object's own place
        assert!(
            drawing
                .meshes
                .iter()
                .any(|m| m.matrix[3][..3] == [2.0, 0.0, 3.0])
        );
        let description = renderer.describe(&object);
        assert_eq!(description.title, "Cover");
        assert!(
            description
                .facts
                .iter()
                .any(|x| x.0 == "ground" && x.1 == "6.0 by 6.0 m")
        );
    }
}
