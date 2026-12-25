/// The names a layer can use on this ground, for the inspector's menus.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// The file's fields.
    pub patterns: Vec<String>,
    /// Maps of the file, of its placement, of the space, and traces.
    pub maps: Vec<String>,
    pub shapes: Vec<String>,
    /// The project's files, by what they are.
    pub models: Vec<String>,
    pub pictures: Vec<String>,
    pub placements: Vec<String>,
}
