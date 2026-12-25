#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use curio_core::{AssetDatabaseListing, Assets};
    use curio_editor_api::{Drawing, FacetRenderer, SceneObject};
    use surfaces_core::STARTING_POINTS;
    use surfaces_editor::SurfaceRenderer;

    fn object(fields: &[(&str, &str)]) -> SceneObject {
        SceneObject {
            path: vec![0],
            name: "floor".into(),
            facet: "Surface".into(),
            fields: fields
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2.0, 0.5, 3.0, 1.0]],
        }
    }

    #[test]
    fn a_facet_with_no_asset_draws_nothing_and_does_not_panic() {
        let Some(_turn) = gpu() else { return };
        let mut renderer = SurfaceRenderer::default();
        let object = object(&[("surface", "missing.surface")]);
        let mut out = Drawing::default();
        renderer.draw(std::slice::from_ref(&object), 0.0, &mut out);
        assert!(out.meshes.is_empty());
        assert_eq!(renderer.facets(), &["Surface"]);
        assert_eq!(renderer.describe(&object).title, "");
    }

    #[test]
    fn a_surface_facet_is_drawn_in_a_composition() {
        let Some(_turn) = gpu() else { return };
        Assets::append_listing("surfaces/slabs.surface".to_string(), 278, AssetDatabaseListing::Embedded(STARTING_POINTS[0].1.as_bytes().to_vec()));
        let mut renderer = SurfaceRenderer::default();
        let floor = object(&[("surface", "surfaces/slabs.surface"), ("width", "6"), ("depth", "2")]);
        let wall = object(&[("surface", "surfaces/slabs.surface"), ("width", "6"), ("depth", "2"), ("upright", "true")]);
        let mut out = Drawing::default();
        renderer.draw(&[floor.clone(), wall], 0.0, &mut out);
        assert_eq!(out.meshes.len(), 2);
        for mesh in &out.meshes {
            assert!(mesh.texture.is_some() && mesh.lit);
            // about the object's own place, a wall standing on it
            for v in &mesh.mesh.vertices {
                let p = [0, 1, 2].map(|i| {
                    (0..3)
                        .map(|k| mesh.matrix[k][i] * v.position[k])
                        .sum::<f32>()
                        + mesh.matrix[3][i]
                });
                assert!((p[0] - 2.0).abs() < 3.001);
                if mesh.object == 0 {
                    assert!((p[2] - 3.0).abs() < 1.001 && (p[1] - 0.5).abs() < 1e-3, "{p:?}");
                } else {
                    assert!((p[2] - 3.0).abs() < 1e-3 && (0.499..=2.501).contains(&p[1]), "{p:?}");
                }
            }
        }
        let description = renderer.describe(&floor);
        assert_eq!(description.title, "Surface");
        assert!(
            description
                .facts
                .iter()
                .any(|x| x.0 == "pictures" && x.1 == "1")
        );
    }
}
