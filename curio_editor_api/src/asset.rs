use crate::AssetView;
use std::path::Path;

/// An asset file open in the editor.
pub struct Asset<'a> {
    pub path: &'a Path,
    /// The project's folder.
    pub project: &'a Path,
    /// What is in the file. Change it to edit the asset: the editor saves it, and does undo and unsaved changes.
    pub text: &'a mut String,
    /// Shows a 3D view of what the editor draws; none where there is no GPU, and in the inspector.
    pub view: Option<&'a mut dyn AssetView>,
}
