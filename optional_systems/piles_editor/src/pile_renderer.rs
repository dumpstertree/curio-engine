use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
use gameplay::traits::field_override::FieldOverride;
use piles::Pile;

/// Draws `Pile` facets in compositions with the facet's own code, so a pile looks as the game builds it.
#[derive(Default)]
pub struct PileRenderer {
    meshes: MeshCache,
    // facets by their fields and, for seed 0, the seed of their place, kept so a pile is built once and not every frame
    piles: Vec<(Vec<(String, String)>, u64, Pile, u64)>,
    frame: u64,
}

impl PileRenderer {
    fn pile(&mut self, object: &SceneObject) -> &mut Pile {
        let frame = self.frame;
        let place = if object.field("seed").is_some_and(|x| x.trim() != "0") { 0 } else { <Pile as Default>::default().seed_at(&Matrix4x4 { model: object.matrix }) };
        let index = match self
            .piles
            .iter()
            .position(|(fields, at, ..)| *fields == object.fields && *at == place)
        {
            Some(i) => i,
            None => {
                let mut pile = <Pile as Default>::default();
                for (field, value) in &object.fields {
                    pile.apply(field, value);
                }
                self.piles.push((object.fields.clone(), place, pile, frame));
                self.piles.len() - 1
            }
        };
        self.piles[index].3 = frame;
        &mut self.piles[index].2
    }
}

impl FacetRenderer for PileRenderer {
    fn facets(&self) -> &[&str] {
        &["Pile"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![AssetPreview::new("pile", "Pile", "pile").with("cast_shadows", "true")]
    }

    fn describe(&mut self, object: &SceneObject) -> Description {
        let matrix = Matrix4x4 { model: object.matrix };
        let Some(model) = self.pile(object).model(&matrix) else { return Description::default() };
        let built = &model.built;
        let mut description = Description::new("Pile")
            .fact("width", format!("{:.2} m", built.width()))
            .fact("height", format!("{:.2} m", built.height()))
            .fact("pieces", built.placed.len().to_string());
        for (i, level) in built.levels.iter().enumerate() {
            description = description.fact(&format!("level {i}"), format!("{} triangles from {} m", level.mesh.triangles(), level.from));
        }
        description
    }

    fn draw(&mut self, objects: &[SceneObject], _time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            let matrix = Matrix4x4 { model: object.matrix };
            for call in self.pile(object).draw_calls(&matrix, 0.0) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.finish();
        let frame = self.frame;
        self.piles.retain(|(.., used)| *used + 300 > frame);
        self.frame += 1;
    }
}
