/// The names a layer can use in this place, for the inspector's menus.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// The surface's own, then those of the file, of its placement and of the space, and traces.
    pub maps: Vec<String>,
    pub shapes: Vec<String>,
    /// Shapes, spots on walls and what the placement puts there.
    pub spots: Vec<String>,
    /// The project's files, by what they are.
    pub pictures: Vec<String>,
    pub placements: Vec<String>,
}
