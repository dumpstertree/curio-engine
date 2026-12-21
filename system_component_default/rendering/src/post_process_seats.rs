use crate::shadow_system::ShadowSystem;
use curio_core::{GraphicsMapping, Ledger};

/// Every seat of the frame, for the post-process features that draw per seat rather than from the first seat's settings alone.
pub struct PostProcessSeats<'a> {
    pub ledgers: &'a [Ledger],
    pub mappings: &'a [GraphicsMapping],
    pub shadows: &'a ShadowSystem,
    /// The frame size, in pixels.
    pub size: (u32, u32),
}
