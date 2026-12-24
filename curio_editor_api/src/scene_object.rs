/// One facet of an object in the open composition, with the fields of its bases filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    /// The object's place in the composition: which child to take at each level.
    pub path: Vec<usize>,
    pub name: String,
    pub facet: String,
    /// Names and values as in the `.comp` file, except that an `asset` is the file's path in the project.
    pub fields: Vec<(String, String)>,
    /// From the object's own space to the world, in columns.
    pub matrix: [[f32; 4]; 4],
}

impl SceneObject {
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}
