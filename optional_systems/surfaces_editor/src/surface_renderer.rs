use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
use gameplay::traits::field_override::FieldOverride;
use surfaces::Surface;

/// Draws `Surface` facets in compositions with the facet's own code.
#[derive(Default)]
pub struct SurfaceRenderer {
    meshes: MeshCache,
    // facets by their fields and their place, which the pattern is laid out from, kept so one is made once and not every
    // frame
    surfaces: Vec<(Vec<(String, String)>, [[f32; 4]; 4], Surface, u64)>,
    frame: u64,
}

impl SurfaceRenderer {
    fn surface(&mut self, object: &SceneObject) -> &mut Surface {
        let frame = self.frame;
        let index = match self
            .surfaces
            .iter()
            .position(|(fields, at, ..)| *fields == object.fields && *at == object.matrix)
        {
            Some(i) => i,
            None => {
                let mut surface = <Surface as Default>::default();
                for (field, value) in &object.fields {
                    surface.apply(field, value);
                }
                self.surfaces
                    .push((object.fields.clone(), object.matrix, surface, frame));
                self.surfaces.len() - 1
            }
        };
        self.surfaces[index].3 = frame;
        &mut self.surfaces[index].2
    }
}

impl FacetRenderer for SurfaceRenderer {
    fn facets(&self) -> &[&str] {
        &["Surface"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![
            AssetPreview::new("surface", "Surface", "surface")
                .with("width", "4")
                .with("depth", "4")
                .with("texels", "32"),
        ]
    }

    fn describe(&mut self, object: &SceneObject) -> Description {
        let matrix = Matrix4x4 { model: object.matrix };
        let Some(model) = self.surface(object).model(&matrix) else { return Description::default() };
        let place = model.surface.place();
        let triangles: usize = model.sheets.iter().map(|x| x.0.indicies.len() / 3).sum();
        Description::new("Surface")
            .fact("floors", place.floors.len().to_string())
            .fact("walls", place.faces.len().to_string())
            .fact("pictures", model.sheets.len().to_string())
            .fact("triangles", triangles.to_string())
    }

    fn draw(&mut self, objects: &[SceneObject], _time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            let matrix = Matrix4x4 { model: object.matrix };
            for call in self.surface(object).draw_calls(&matrix) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.finish();
        let frame = self.frame;
        self.surfaces.retain(|(.., used)| *used + 300 > frame);
        self.frame += 1;
    }
}
