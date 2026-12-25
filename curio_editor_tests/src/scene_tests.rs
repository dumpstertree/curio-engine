#[cfg(test)]
mod tests {
    use crate::prefab_types::PrefabGameObjectRaw;
    use crate::scene::{composition_objects, DrawnScene};
    use curio_editor_api::{Drawing, DrawnMesh, MeshData, SceneObject, Vertex};
    use glam::{Mat4, Vec3};
    use std::sync::Arc;

    fn objects(yaml: &str) -> Vec<SceneObject> {
        composition_objects(&serde_yaml::from_str::<PrefabGameObjectRaw>(yaml).unwrap())
    }

    /// A triangle of 2 by 2 in the xy plane.
    fn triangle(object: usize, matrix: Mat4) -> DrawnMesh {
        let corner = |x, y| Vertex { position: [x, y, 0.0], ..Default::default() };
        DrawnMesh {
            object,
            mesh: Arc::new(MeshData {
                vertices: vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0)],
                indices: vec![0, 1, 2],
            }),
            matrix: matrix.to_cols_array_2d(),
            tint: [1.0; 4],
            texture: None,
            lit: true,
            vegetation: None,
        }
    }

    fn drawing(meshes: Vec<DrawnMesh>) -> Drawing {
        Drawing { meshes, moving: false }
    }

    #[test]
    fn only_what_the_game_draws_becomes_an_object() {
        let found = objects(
            "name: Root\ncomponents: [{type: Model, fields: ['asset: a.glb', 'text: \"a: b\"']}]\nchildren:\n\
             - {name: NoTransform, components: [{type: Model, fields: []}]}\n\
             - {name: Off, enabled: false, components: [{type: Transform3D, fields: []}, {type: Model, fields: []}]}\n\
             - name: Parent\n  components: [{type: Transform3D, fields: ['position: (1,2,3)', 'scale: (2,2,2)']}]\n  children:\n\
             \x20 - {name: Child, components: [{type: Transform3D, fields: ['position: (1,0,0)']}, {type: Model, fields: []}]}\n",
        );
        let names: Vec<_> = found
            .iter()
            .map(|x| (x.name.as_str(), x.path.clone()))
            .collect();
        assert_eq!(names, [("Root", vec![]), ("Child", vec![2, 0])]);
        assert_eq!(found[0].field("asset"), Some("a.glb"));
        assert_eq!(found[0].field("text"), Some("\"a: b\""));
        assert_eq!(found[0].field("tint"), None);
        assert_eq!(found[1].matrix[3], [3.0, 2.0, 3.0, 1.0]);
    }

    #[test]
    fn a_click_finds_the_nearest_object_however_it_is_scaled() {
        let own = objects("name: A\ncomponents: [{type: Model, fields: []}]");
        let mut other = own.clone();
        other[0].path = vec![4];
        let mut scene = DrawnScene::default();
        assert_eq!(scene.pick(Vec3::ZERO, Vec3::Z), None);
        // nearer in its own space, but farther in the world
        scene.add(&own, drawing(vec![triangle(0, Mat4::from_translation(Vec3::Z * 9.0) * Mat4::from_scale(Vec3::splat(100.0)))]));
        scene.add(&other, drawing(vec![triangle(0, Mat4::from_translation(Vec3::Z * 3.0) * Mat4::from_scale(Vec3::splat(0.001)))]));
        assert_eq!(scene.pick(Vec3::ZERO, Vec3::Z), Some(vec![4]));
        assert_eq!(scene.pick(Vec3::X * -1.0, Vec3::Z), Some(vec![]));
        assert_eq!(scene.pick(Vec3::ZERO, -Vec3::Z), None);
        assert_eq!(scene.meshes.len(), 2);
    }

    #[test]
    fn meshes_that_cannot_be_drawn_are_left_out() {
        let own = objects("name: A\ncomponents: [{type: Model, fields: []}]");
        let mut empty = triangle(0, Mat4::IDENTITY);
        empty.mesh = Arc::new(MeshData::default());
        let mut astray = triangle(0, Mat4::IDENTITY);
        astray.mesh = Arc::new(MeshData { indices: vec![0, 1, 9], ..(*astray.mesh).clone() });
        let mut scene = DrawnScene::default();
        scene.add(&own, drawing(vec![empty, triangle(1, Mat4::IDENTITY), astray, triangle(0, Mat4::from_scale(Vec3::ZERO))]));
        assert_eq!(scene.meshes.len(), 2);
        assert_eq!(scene.pick(-Vec3::Z, Vec3::Z), None);
    }
}
