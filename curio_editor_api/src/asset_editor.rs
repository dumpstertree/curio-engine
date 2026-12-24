use crate::Asset;
use egui::Ui;

/// Shows and edits one or more types of asset. Lives as long as the project is open, whichever asset is shown.
pub trait AssetEditor {
    /// The file extensions it opens, as in `card`.
    fn extensions(&self) -> &[&str];

    /// The middle of the Asset tab. Called every frame, so keep nothing of `asset` that may change under it.
    fn show(&mut self, ui: &mut Ui, asset: &mut Asset);

    /// The inspector, under the asset's name and id. Optional.
    fn show_inspector(&mut self, _ui: &mut Ui, _asset: &mut Asset) {}

    /// Files a new asset can start from, offered under New in the Asset tab: each one's name and what is in it.
    fn starting_points(&self) -> Vec<(String, String)> {
        vec![]
    }
}
