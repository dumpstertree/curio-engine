#[cfg(test)]
mod checks;
pub mod format {
    pub mod fields;
    pub mod part_file;
    pub mod read;
    pub mod reference;
    pub mod surface_file;
    pub mod write;
}
pub mod place {
    pub mod column;
    pub mod face;
    pub mod floor;
    pub mod skin;
}
pub mod pieces {
    pub mod pattern_plan;
}
pub mod make {
    pub mod age;
    pub mod corners;
    pub mod covers;
    pub mod layers;
    pub mod maps;
    pub mod marks;
    pub mod over;
    pub mod sheets;
    pub mod stains;
    pub mod surface;
}
pub mod starters {
    pub mod designs;
    pub mod starting_points;
}
