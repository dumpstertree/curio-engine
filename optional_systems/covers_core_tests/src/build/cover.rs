#[cfg(test)]
mod tests {
    use crate::checks::starter;
    use covers_core::{Cover, CoverOptions, Ground};
    use placement_core::sample_space;

    #[test]
    fn the_same_file_ground_and_seed_always_grow_the_same() {
        let ground = Ground::new(sample_space("Street").unwrap());
        let file = starter("Meadow");
        let tiles: Vec<_> = Cover::new(&file, &ground, &CoverOptions::seed(5))
            .tiles()
            .into_iter()
            .enumerate()
            .map(|(i, x)| (x, i % 6))
            .collect();
        let build = |seed: u64| Cover::new(&file, &ground, &CoverOptions::seed(seed)).build(&tiles);
        let first = build(5);
        assert!(first == build(5));
        assert!(first != build(6));
        // shared out between cores or one by one
        let cover = Cover::new(&file, &ground, &CoverOptions::seed(5));
        assert!(
            tiles
                .iter()
                .zip(&first)
                .all(|((tile, step), mesh)| cover.tile(*tile, *step) == *mesh)
        );
    }
}
