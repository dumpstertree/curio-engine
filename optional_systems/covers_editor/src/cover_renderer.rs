use covers::Cover;
use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
use gameplay::traits::field_override::FieldOverride;

// a cover's own place to see it from: over its middle at eye height
const EYE: f32 = 1.65;

/// Draws `Cover` facets in compositions with the facet's own code, as they look from over their middle.
#[derive(Default)]
pub struct CoverRenderer {
    meshes: MeshCache,
    // facets by their fields and, for seed 0, the seed of their place, kept so a cover is grown once and not every frame
    covers: Vec<(Vec<(String, String)>, u64, Cover, u64)>,
    frame: u64,
}

impl CoverRenderer {
    fn cover(&mut self, object: &SceneObject) -> &mut Cover {
        let frame = self.frame;
        let place = if object.field("seed").is_some_and(|x| x.trim() != "0") { 0 } else { <Cover as Default>::default().seed_at(&Matrix4x4 { model: object.matrix }) };
        let index = match self
            .covers
            .iter()
            .position(|(fields, at, ..)| *fields == object.fields && *at == place)
        {
            Some(i) => i,
            None => {
                let mut cover = <Cover as Default>::default();
                for (field, value) in &object.fields {
                    cover.apply(field, value);
                }
                self.covers
                    .push((object.fields.clone(), place, cover, frame));
                self.covers.len() - 1
            }
        };
        self.covers[index].3 = frame;
        &mut self.covers[index].2
    }
}

impl FacetRenderer for CoverRenderer {
    fn facets(&self) -> &[&str] {
        &["Cover"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![
            AssetPreview::new("cover", "Cover", "cover")
                .with("width", "10")
                .with("depth", "10")
                .with("stain", "4"),
        ]
    }

    fn describe(&mut self, object: &SceneObject) -> Description {
        let matrix = Matrix4x4 { model: object.matrix };
        let Some(model) = self.cover(object).model(&matrix) else { return Description::default() };
        let cover = &model.cover;
        let mut description = Description::new("Cover");
        if let (Some((lo, hi)), Some(count)) = (cover.bounds(), cover.count()) {
            description = description
                .fact("ground", format!("{:.1} by {:.1} m", hi[0] - lo[0], hi[1] - lo[1]))
                .fact("elements", count.to_string());
        }
        description
            .fact("drawn in full to", format!("{} m", cover.near_far.steps.get(1).map_or(0.0, |x| x.from)))
            .fact("gone past", format!("{} m", cover.near_far.far))
    }

    fn draw(&mut self, objects: &[SceneObject], _time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            let matrix = Matrix4x4 { model: object.matrix };
            let cover = self.cover(object);
            let middle = cover
                .model(&matrix)
                .and_then(|x| x.cover.bounds())
                .map_or([0.0; 2], |(lo, hi)| [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5]);
            let m = object.matrix;
            let eye = [0, 1, 2].map(|i| m[0][i] * middle[0] + m[1][i] * EYE + m[2][i] * middle[1] + m[3][i]);
            for call in cover.draw_calls(&matrix, eye) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.finish();
        let frame = self.frame;
        self.covers.retain(|(.., used)| *used + 300 > frame);
        self.frame += 1;
    }
}
