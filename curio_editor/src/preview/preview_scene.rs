/// What the preview runner shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum PreviewScene {
    #[default]
    Empty,
    /// a whole `.comp` as YAML, with no `base:` left and asset ids already turned into manifest names
    Composition { yaml: String },
}
