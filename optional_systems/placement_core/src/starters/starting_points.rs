//! The files New Placement offers, each an ordinary `.placement` file.

/// Names and files, in the order offered.
pub const STARTING_POINTS: &[(&str, &str)] = &[
    ("Even scatter", include_str!("../../starters/even_scatter.placement")),
    ("Clusters", include_str!("../../starters/clusters.placement")),
    ("Along lines", include_str!("../../starters/along_lines.placement")),
    ("Layered", include_str!("../../starters/layered.placement")),
];
