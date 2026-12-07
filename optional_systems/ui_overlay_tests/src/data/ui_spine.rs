#[cfg(test)]
mod tests {
    use ui_overlay::{UiRect, UiSpine};

    #[test]
    fn fit_centres_the_bounds_unstretched_and_flips_y() {
        // a 2:1 skeleton in a 120x24 box is height-bound: 48x24, centred on (64, 16)
        let rect = UiRect::new(4.0, 4.0, 120.0, 24.0);
        let bounds = [-1.0, -0.5, 1.0, 0.5];
        let top_left = UiSpine::fit(rect, bounds, -1.0, 0.5);
        let bottom_right = UiSpine::fit(rect, bounds, 1.0, -0.5);
        assert_eq!((top_left.x, top_left.y), (40.0, 4.0));
        assert_eq!((bottom_right.x, bottom_right.y), (88.0, 28.0));
        let centre = UiSpine::fit(rect, bounds, 0.0, 0.0);
        assert_eq!((centre.x, centre.y), (64.0, 16.0));
    }

    #[test]
    fn fit_handles_flat_and_point_bounds() {
        let rect = UiRect::new(0.0, 0.0, 100.0, 50.0);
        // a horizontal line scales to the box width
        let end = UiSpine::fit(rect, [0.0, 0.0, 2.0, 0.0], 2.0, 0.0);
        assert_eq!((end.x, end.y), (100.0, 25.0));
        // a single point lands on the centre instead of dividing by zero
        let point = UiSpine::fit(rect, [1.0, 1.0, 1.0, 1.0], 1.0, 1.0);
        assert_eq!((point.x, point.y), (50.0, 25.0));
    }
}
