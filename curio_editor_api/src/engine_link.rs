/// Gives a plugin that uses engine code the project's assets and the editor's GPU device, as a game gets them.
#[derive(Debug, Clone, Copy)]
pub struct EngineLink {
    /// `curio_core::engine_stamp()` of the plugin's copy.
    pub stamp: u64,
    /// Takes a pointer to a `curio_core::Services`.
    pub set_services: fn(*const ()),
}
