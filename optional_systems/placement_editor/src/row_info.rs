use curio_editor_api::egui::Color32;

/// What each row shows beside its name.
pub struct RowInfo {
    pub count: String,
    pub colour: Option<Color32>,
    /// Why it placed nothing.
    pub warning: Option<String>,
}
