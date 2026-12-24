//! Makes one file out of the open project that plays without the editor: on Linux an AppImage, which holds the player
//! (`curio_engine`), the game's library, its assets and the shared libraries both need.
mod app_dir;
mod app_image;
mod cargo;
mod export_event;
mod export_settings;
mod export_state;
mod exported;
mod icon;
mod job;
mod shared_libraries;

pub use app_dir::AppDir;
pub use app_image::write_app_image;
pub use export_event::ExportEvent;
pub use export_settings::ExportSettings;
pub use export_state::ExportState;
pub use exported::Exported;
pub use icon::icon;
pub use job::Job;
pub use shared_libraries::SharedLibraries;
