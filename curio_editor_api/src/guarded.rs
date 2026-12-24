use crate::{Asset, AssetEditor};
use egui::Ui;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// An `AssetEditor` whose panics come back as errors. They have to be caught in the plugin: each library has a standard
/// library of its own, and one cannot catch what another threw.
pub trait Guarded {
    fn extensions(&self) -> Result<Vec<String>, String>;
    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) -> Result<(), String>;
    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) -> Result<(), String>;
    fn starting_points(&self) -> Result<Vec<(String, String)>, String>;
}

impl<T: AssetEditor> Guarded for T {
    fn extensions(&self) -> Result<Vec<String>, String> {
        guard(|| {
            AssetEditor::extensions(self)
                .iter()
                .map(|x| x.trim_start_matches('.').to_lowercase())
                .collect()
        })
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) -> Result<(), String> {
        guard(|| AssetEditor::show(self, ui, asset))
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) -> Result<(), String> {
        guard(|| AssetEditor::show_inspector(self, ui, asset))
    }

    fn starting_points(&self) -> Result<Vec<(String, String)>, String> {
        guard(|| AssetEditor::starting_points(self))
    }
}

pub(crate) fn guard<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|panic| {
        panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|x| x.to_string()))
            .unwrap_or_else(|| "it panicked without a message".to_string())
    })
}
