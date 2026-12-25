#[cfg(test)]
mod tests {
    use crate::checks::pile;
    use piles_core::{PileOptions, STARTING_POINTS, build};

    #[test]
    fn every_starting_point_ships_within_its_budget() {
        let names: Vec<&str> = STARTING_POINTS.iter().map(|x| x.0).collect();
        assert_eq!(names, ["Boulder", "Rockfall", "Fallen wall", "Bone pile", "Skeleton", "Planks", "Coins", "Scrap"]);
        for (name, text) in STARTING_POINTS {
            let pile = pile(text);
            for seed in 0..40 {
                let built = build(&pile, &PileOptions::seed(seed));
                let triangles = built.levels[0].mesh.triangles();
                assert!(triangles as f32 <= pile.number("max_triangles"), "{name} seed {seed}: {triangles}");
                assert!(built.fixes.is_empty());
                let lost: usize = built.left_out.iter().map(|x| x.count).sum();
                assert!(lost * 5 <= built.placed.len(), "{name} seed {seed}: {:?}", built.left_out);
            }
        }
    }
}
