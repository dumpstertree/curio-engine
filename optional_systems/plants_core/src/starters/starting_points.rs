//! The plants New Plant offers, each an ordinary `.plant` file.
use crate::Surface;

/// Names and files, in the order offered.
pub const STARTING_POINTS: &[(&str, &str)] = &[
    ("Oak", include_str!("../../starters/oak.plant")),
    ("Birch", include_str!("../../starters/birch.plant")),
    ("Pine", include_str!("../../starters/pine.plant")),
    ("Willow", include_str!("../../starters/willow.plant")),
    ("Blossom tree", include_str!("../../starters/blossom.plant")),
    ("Dead tree", include_str!("../../starters/dead_tree.plant")),
    ("Palm", include_str!("../../starters/palm.plant")),
    ("Fern", include_str!("../../starters/fern.plant")),
    ("Bush", include_str!("../../starters/bush.plant")),
    ("Shrub", include_str!("../../starters/shrub.plant")),
    ("Sapling", include_str!("../../starters/sapling.plant")),
    ("Ivy", include_str!("../../starters/ivy.plant")),
    ("Hanging vine", include_str!("../../starters/hanging_vine.plant")),
];

/// The corner the editor shows a climber on, its root at the foot of the back wall: the back wall, the floor, a side wall
/// and the ceiling, each left out where `walls` says.
pub fn test_corner(walls: [bool; 4]) -> Vec<Surface> {
    let all = [
        // back wall at z = 0, facing +z
        Surface::new([-2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 3.0, 0.0]),
        // floor at y = 0, facing up
        Surface::new([-2.0, 0.0, 0.0], [0.0, 0.0, 3.0], [4.0, 0.0, 0.0]),
        // side wall at x = -2, facing +x
        Surface::new([-2.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 3.0]),
        // ceiling at y = 3, facing down
        Surface::new([-2.0, 3.0, 0.0], [4.0, 0.0, 0.0], [0.0, 0.0, 3.0]),
    ];
    walls
        .iter()
        .zip(all)
        .filter(|(on, _)| **on)
        .map(|(_, x)| x)
        .collect()
}
