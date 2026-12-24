use curio_editor_api::{Drawing, DrawnMesh, SceneObject};
use glam::{Mat4, Vec3};

/// What the plugins made of a composition.
#[derive(Default)]
pub struct DrawnScene {
    pub meshes: Vec<DrawnMesh>,
    /// The facets some plugin draws, whether or not they are in the scene.
    pub facets: Vec<String>,
    pub errors: Vec<String>,
    /// Something in it moves by itself.
    pub moving: bool,
    // the objects' places in the composition, by `DrawnMesh::object`
    paths: Vec<Vec<usize>>,
}

impl DrawnScene {
    /// Takes in what a plugin made of `objects`.
    pub fn add(&mut self, objects: &[SceneObject], drawing: Drawing) {
        self.moving |= drawing.moving;
        let first = self.paths.len();
        self.paths.extend(objects.iter().map(|x| x.path.clone()));
        let shown = |x: &DrawnMesh| x.object < objects.len() && !x.mesh.vertices.is_empty() && !x.mesh.indices.is_empty();
        for mut mesh in drawing.meshes.into_iter().filter(shown) {
            mesh.object += first;
            self.meshes.push(mesh);
        }
    }

    /// What an asset editor drew, whose objects are numbered by `DrawnMesh::object`: a pick gives back that number.
    pub fn from_drawing(drawing: &Drawing) -> DrawnScene {
        let objects = drawing
            .meshes
            .iter()
            .map(|x| x.object + 1)
            .max()
            .unwrap_or(0);
        let mut scene = DrawnScene { moving: drawing.moving, ..Default::default() };
        scene.paths = (0..objects).map(|i| vec![i]).collect();
        scene.meshes = drawing
            .meshes
            .iter()
            .filter(|x| !x.mesh.vertices.is_empty() && !x.mesh.indices.is_empty())
            .cloned()
            .collect();
        scene
    }

    /// The box around everything in it, in world space.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let points = self.meshes.iter().flat_map(|drawn| {
            let matrix = Mat4::from_cols_array_2d(&drawn.matrix);
            drawn
                .mesh
                .vertices
                .iter()
                .map(move |x| matrix.transform_point3(Vec3::from(x.position)))
        });
        points.fold(None, |bounds, p| {
            let (min, max) = bounds.unwrap_or((p, p));
            Some((min.min(p), max.max(p)))
        })
    }

    /// The object nearest along a ray from `origin`.
    pub fn pick(&self, origin: Vec3, direction: Vec3) -> Option<Vec<usize>> {
        let mut nearest: Option<(f32, usize)> = None;
        for drawn in &self.meshes {
            let matrix = Mat4::from_cols_array_2d(&drawn.matrix);
            if matrix.determinant() == 0.0 {
                continue;
            }
            // the direction is not made unit length again, so distances stay those along the world's ray
            let into = matrix.inverse();
            let (origin, direction) = (into.transform_point3(origin), into.transform_vector3(direction));
            for corners in drawn.mesh.indices.as_chunks::<3>().0 {
                let corner = |i: usize| {
                    drawn
                        .mesh
                        .vertices
                        .get(corners[i] as usize)
                        .map(|x| Vec3::from(x.position))
                };
                let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else { continue };
                let Some(distance) = ray_triangle(origin, direction, a, b, c) else { continue };
                if nearest.is_none_or(|(x, _)| distance < x) {
                    nearest = Some((distance, drawn.object));
                }
            }
        }
        nearest.map(|(_, object)| self.paths[object].clone())
    }
}

// Moller-Trumbore; the distance along the ray to the hit, in lengths of `direction`
fn ray_triangle(origin: Vec3, direction: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (edge1, edge2) = (b - a, c - a);
    let h = direction.cross(edge2);
    let det = edge1.dot(h);
    // small models have tiny determinants that are still triangles
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let s = (origin - a) / det;
    let u = s.dot(h);
    let q = s.cross(edge1);
    let v = direction.dot(q);
    let distance = edge2.dot(q);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 1e-6).then_some(distance)
}
