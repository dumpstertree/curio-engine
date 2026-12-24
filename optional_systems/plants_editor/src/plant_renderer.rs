use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
use gameplay::traits::field_override::FieldOverride;
use plants::Plant;

/// Draws `Plant` facets in compositions with the facet's own code, so a plant looks as the game grows it.
#[derive(Default)]
pub struct PlantRenderer {
    meshes: MeshCache,
    // facets by their fields and, for seed 0, the seed of their place, kept so a plant is grown once and not every frame
    plants: Vec<(Vec<(String, String)>, u64, Plant, u64)>,
    frame: u64,
}

impl PlantRenderer {
    fn plant(&mut self, object: &SceneObject) -> &mut Plant {
        let frame = self.frame;
        let place = if object.field("seed").is_some_and(|x| x.trim() != "0") { 0 } else { <Plant as Default>::default().seed_at(&Matrix4x4 { model: object.matrix }) };
        let index = match self
            .plants
            .iter()
            .position(|(fields, at, ..)| *fields == object.fields && *at == place)
        {
            Some(i) => i,
            None => {
                let mut plant = <Plant as Default>::default();
                for (field, value) in &object.fields {
                    plant.apply(field, value);
                }
                self.plants
                    .push((object.fields.clone(), place, plant, frame));
                self.plants.len() - 1
            }
        };
        self.plants[index].3 = frame;
        &mut self.plants[index].2
    }
}

impl FacetRenderer for PlantRenderer {
    fn facets(&self) -> &[&str] {
        &["Plant"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![AssetPreview::new("plant", "Plant", "plant").with("cast_shadows", "true")]
    }

    fn describe(&mut self, object: &SceneObject) -> Description {
        let matrix = Matrix4x4 { model: object.matrix };
        let Some(model) = self.plant(object).model(&matrix) else { return Description::default() };
        let grown = &model.grown;
        let mut description = Description::new("Plant")
            .fact("height", format!("{:.2} m", grown.height))
            .fact("crown", format!("{:.2} m across", grown.crown_radius * 2.0));
        for (i, level) in grown.levels.iter().enumerate() {
            description = description.fact(&format!("level {i}"), format!("{} triangles from {} m", level.stats.triangles, level.from));
        }
        description
    }

    fn draw(&mut self, objects: &[SceneObject], _time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            let matrix = Matrix4x4 { model: object.matrix };
            for call in self.plant(object).draw_calls(&matrix, 0.0) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.finish();
        let frame = self.frame;
        self.plants.retain(|(.., used)| *used + 300 > frame);
        self.frame += 1;
    }
}
