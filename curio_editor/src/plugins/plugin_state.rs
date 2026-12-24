/// How far a plugin is.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginState {
    /// Switched off by the user.
    Off,
    /// To be built, or not allowed to run yet.
    Waiting,
    Building,
    Loaded,
    /// And why.
    Failed(String),
}
