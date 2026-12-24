//! Editor plugins: packages that are built into libraries of their own and loaded into the editor. Some come with the
//! engine, others are the open project's. What a plugin is made of lives in `curio_editor_api`.
pub mod build;
mod engine_plugins;
mod loaded_plugin;
mod loader;
mod plugin_entry;
mod plugin_event;
mod plugin_host;
mod plugin_list;
mod plugin_services;
mod plugin_settings;
mod plugin_state;
mod plugin_views;
mod trusted_projects;

pub use build::build;
pub use engine_plugins::engine_plugins;
pub use loaded_plugin::LoadedPlugin;
pub use loader::load;
pub use plugin_entry::PluginEntry;
pub use plugin_event::PluginEvent;
pub use plugin_host::PluginHost;
pub use plugin_list::PluginList;
pub use plugin_services::PluginServices;
pub use plugin_settings::PluginSettings;
pub use plugin_state::PluginState;
pub use plugin_views::PluginViews;
pub use trusted_projects::TrustedProjects;
