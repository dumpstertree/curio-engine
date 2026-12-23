/// The features the editor's egui is built with. Any other would lay out egui's types in memory in another way.
/// A test keeps this true: when the editor's features change, change it here and in Cargo.toml.
pub const EGUI_BUILD: &[(&str, &str)] = &[
    ("egui v0.31.1", "bytemuck,default,default_fonts,log,persistence,ron,serde"),
    ("epaint v0.31.1", "bytemuck,default_fonts,epaint_default_fonts,log,serde"),
    ("emath v0.31.1", "bytemuck,serde"),
    ("ecolor v0.31.1", "bytemuck,serde"),
];

/// The same for an editor and a plugin that were built from the same code by the same compiler.
pub fn stamp() -> u64 {
    env!("CURIO_EDITOR_STAMP").parse().unwrap_or_default()
}
