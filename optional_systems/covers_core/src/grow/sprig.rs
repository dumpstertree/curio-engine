use crate::{Form, Root};

/// One element: everything about it that its place, its layer and the seed decide, before any mesh is made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprig {
    /// Its layer's place in the file.
    pub layer: u16,
    pub root: Root,
    pub form: Form,
    /// Which column of the layer's colours, from 0 at its first pair.
    pub hue: u8,
    pub shade: u8,
    /// Which of the ground's colours its foot takes: of all of them, and of the few cards have.
    pub ground: [u8; 2],
    /// From 0 to 1: the higher, the sooner it is gone with distance. Its own for good, so those that stay never move.
    pub rank: f32,
    /// From 0 to 1, for wind to put neighbours out of step by.
    pub phase: f32,
    /// How hard it is to move.
    pub stiffness: f32,
}
