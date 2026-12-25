#[cfg(test)]
mod tests {
    use crate::checks::starter;
    use covers_core::{Cover, CoverOptions, Ground, STARTING_POINTS};

    #[test]
    fn every_starting_point_is_a_whole_cover_within_its_budget() {
        for (name, _) in STARTING_POINTS {
            let file = starter(name);
            let grown = Cover::new(&file, &Ground::endless(), &CoverOptions::default());
            assert!(grown.fixes.is_empty(), "{name}: {:?}", grown.fixes);
            let mut triangles = 0;
            for i in 0..16 {
                let mesh = grown.mesh(&grown.square([i * 7, i * -5]), [0.0; 3], 0);
                triangles += mesh.triangles();
            }
            assert!(triangles / 16 <= file.number("max_triangles") as usize, "{name}: {} to a square metre", triangles / 16);
            // it hides most of the ground, or it would not be a surface
            let thick = (0..100)
                .map(|i| grown.at(i as f32 * 1.7, i as f32 * -0.9).thick)
                .sum::<f32>()
                / 100.0;
            assert!(thick > 0.45, "{name}: {thick}");
        }
    }
}
