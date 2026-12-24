// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod asset_files;
mod asset_manifest;
mod asset_state;
mod build;
mod crystal_ball;
mod design;
mod dock_tab;
mod entry_type;
mod export;
mod field_value;
mod figma;
mod frame_stats;
mod fs_ops;
mod git;
mod icons;
mod input_codes;
mod input_schemes;
mod input_state;
mod leave;
mod log_level;
mod log_line;
mod manifest_entry;
mod meta_file;
mod new_project;
mod pane;
mod panels;
mod penpot;
mod plugins;
mod png_viewer;
mod prefab_facets;
mod prefab_gizmo;
mod prefab_history;
mod prefab_picker;
mod prefab_preview;
mod prefab_resolver;
mod prefab_state;
mod prefab_step;
mod prefab_transforms;
mod prefab_types;
mod preview;
mod recent_projects;
mod runner;
mod screenshot;
mod start_state;
mod state;
mod text;
mod theme;
mod yaml;

use app::CurioEditorApp;
use curio_core::Project;
use std::path::{Path, PathBuf};

fn main() -> eframe::Result<()> {
    // A game plugin (or the editor itself) panicking on a runner thread used
    // to abort with nothing but a one-line message lost in wgpu noise. Print
    // a banner with the real location + message so crashes are findable.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("\n================ CURIO PANIC ================");
        if let Some(loc) = info.location() {
            eprintln!("at {}:{}", loc.file(), loc.line());
        }
        let msg = info
            .payload()
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| info.payload().downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic with no message".to_string());
        eprintln!("{msg}");
        eprintln!("(set RUST_BACKTRACE=1 for a backtrace)");
        eprintln!("=============================================\n");
        default_hook(info);
    }));

    // a project given on the command line, else one in the working directory, else the start screen
    let project: Option<PathBuf> = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| Project::find_file(Path::new(".")));

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([640.0, 360.0])
            .with_title("Curio Editor"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native("curio-editor", native_options, Box::new(|cc| Ok(Box::new(CurioEditorApp::new(cc, project)))))
}
