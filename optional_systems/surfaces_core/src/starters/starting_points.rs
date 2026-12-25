//! The surfaces New Surface offers, each an ordinary `.surface` file.

/// Names and files, in the order offered.
pub const STARTING_POINTS: &[(&str, &str)] = &[
    ("Slabs", include_str!("../../starters/slabs.surface")),
    ("Chequered tiles", include_str!("../../starters/chequered_tiles.surface")),
    ("Cobbles", include_str!("../../starters/cobbles.surface")),
    ("Bricks", include_str!("../../starters/bricks.surface")),
    ("Planks", include_str!("../../starters/planks.surface")),
    ("Metal plates", include_str!("../../starters/metal_plates.surface")),
    ("Bare earth", include_str!("../../starters/bare_earth.surface")),
    ("Ageing only", include_str!("../../starters/ageing_only.surface")),
];
