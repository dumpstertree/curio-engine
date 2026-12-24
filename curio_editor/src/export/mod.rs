//! Turns the open project into something that plays without the editor. `Job` builds the game and its player (`curio_engine`),
//! which is the same for every platform; a `Platform` packs them the way its players expect. A new one goes in `platforms`.
mod cargo;
mod export_event;
mod export_settings;
mod export_state;
mod exported;
mod game_files;
mod icon;
mod job;
pub mod linux;
mod planned;
mod platform;

pub use export_event::ExportEvent;
pub use export_settings::ExportSettings;
pub use export_state::ExportState;
pub use exported::Exported;
pub use game_files::GameFiles;
pub use icon::icon;
pub use job::Job;
pub use platform::{own_platform, platform, platforms, Platform};
