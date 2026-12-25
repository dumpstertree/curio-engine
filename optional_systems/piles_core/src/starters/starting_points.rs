//! The piles New Pile offers, each an ordinary `.pile` file.

/// Names and files, in the order offered.
pub const STARTING_POINTS: &[(&str, &str)] = &[
    ("Boulder", include_str!("../../starters/boulder.pile")),
    ("Rockfall", include_str!("../../starters/rockfall.pile")),
    ("Fallen wall", include_str!("../../starters/fallen_wall.pile")),
    ("Bone pile", include_str!("../../starters/bone_pile.pile")),
    ("Skeleton", include_str!("../../starters/skeleton.pile")),
    ("Planks", include_str!("../../starters/planks.pile")),
    ("Coins", include_str!("../../starters/coins.pile")),
    ("Scrap", include_str!("../../starters/scrap.pile")),
];
