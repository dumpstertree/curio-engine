//! The file behind the Input tab: named schemes of actions, and each player's keys for them.
//! Only the editor knows it for now. Games still set their keys in code; the engine side is a request of its own (f-4hwu).

pub mod input_code;
pub mod input_player;
pub mod input_scheme;
#[allow(clippy::module_inception)]
pub mod input_schemes;

pub use input_code::InputCode;
pub use input_player::InputPlayer;
pub use input_scheme::InputScheme;
pub use input_schemes::InputSchemes;
