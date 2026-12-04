/// What the preview runner shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum PreviewScene {
    #[default]
    Empty,
    /// a `.glb` drawn by a `RendererStatic`; `uri` is its path from the project root, as in `asset.manifest`
    Model { uri: String },
    /// a Spine `.anim` drawn by a `RendererDynamic`, looping `animation` (empty: its first one)
    Spine { uri: String, animation: String },
    /// a whole `.comp` as YAML, with no `base:` left and asset ids already turned into manifest names
    Composition { yaml: String },
}
