//! Editor plugins: packages of the open project that are built into libraries of their own and loaded into the editor.
//! What a plugin is made of lives in `curio_editor_api`.
pub mod build;
mod loader;
mod plugin_event;
mod plugin_host;
mod plugin_list;
mod trusted_projects;

pub use build::build;
pub use loader::load;
pub use plugin_event::PluginEvent;
pub use plugin_host::PluginHost;
pub use plugin_list::PluginList;
pub use trusted_projects::TrustedProjects;
