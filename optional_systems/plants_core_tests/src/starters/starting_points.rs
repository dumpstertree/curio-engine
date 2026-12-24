#[cfg(test)]
mod tests {
    use plants_core::{STARTING_POINTS, test_corner};

    #[test]
    fn all_starting_points_ship() {
        let names: Vec<&str> = STARTING_POINTS.iter().map(|(x, _)| *x).collect();
        for name in ["Oak", "Birch", "Pine", "Willow", "Blossom tree", "Dead tree", "Palm", "Fern", "Bush", "Shrub", "Sapling", "Ivy", "Hanging vine"] {
            assert!(names.contains(&name), "{name}");
        }
    }

    #[test]
    fn the_test_corner_can_leave_out_each_surface() {
        assert_eq!(test_corner([true; 4]).len(), 4);
        assert_eq!(test_corner([true, false, true, false]).len(), 2);
    }
}
