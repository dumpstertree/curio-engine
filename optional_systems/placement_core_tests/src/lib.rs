//! Tests of `placement_core`, by the module they test, and the checks they share.
pub mod checks;
pub mod format {
    mod placement_file;
    mod read;
    mod write;
}
pub mod space {
    mod space_file;
}
pub mod place {
    mod filler;
    mod games;
    mod maps;
    mod report;
    mod rules;
}
pub mod starters {
    mod starting_points;
}
