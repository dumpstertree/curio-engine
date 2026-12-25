//! A program of its own, so no other test runs beside it and takes the machine's cores.
use covers_core::{Cover, CoverFile, CoverOptions, Ground, STARTING_POINTS};
use std::time::Instant;

#[test]
fn a_floor_builds_in_under_a_tenth_of_a_second() {
    // 40 by 40 metres, all of it grown over and in reach
    let file = CoverFile::read(STARTING_POINTS[1].1).0;
    let ground = Ground::patch(40.0, 40.0);
    let mut best = f32::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let cover = Cover::new(&file, &ground, &CoverOptions::default());
        let tiles = cover.in_reach([0.0, 1.7, 0.0]);
        let meshes = cover.build(&tiles);
        let stain = cover.stain([-20.0; 2], [20.0; 2], 4.0);
        best = best.min(start.elapsed().as_secs_f32());
        assert!(meshes.len() == 100 && !stain.picture.rgba.is_empty());
    }
    println!("a floor of meadow and its stain in {:.1} ms", best * 1000.0);
    assert!(best < 0.1, "{best} s");
}
