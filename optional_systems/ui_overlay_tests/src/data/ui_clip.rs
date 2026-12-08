#[cfg(test)]
mod tests {
    use curio_core::Vector2;
    use std::f32::consts::FRAC_PI_4;
    use ui_overlay::{UiClip, UiRect};

    fn square(x: f32, y: f32, size: f32) -> UiClip {
        UiClip::of_box(UiRect::new(x, y, size, size), 0.0, Vector2::one())
    }

    #[test]
    fn a_box_contains_its_inside_and_not_its_outside() {
        let clip = square(10.0, 10.0, 20.0);
        assert!(clip.contains(15.0, 25.0));
        assert!(clip.contains(10.0, 10.0), "edges count as inside");
        assert!(!clip.contains(5.0, 15.0));
        assert!(!clip.contains(15.0, 31.0));
    }

    #[test]
    fn a_turned_clip_follows_the_turned_box() {
        // a 20 px square turned an eighth about (20, 20) reaches about 14 px out along the axes
        let clip = UiClip::of_box(UiRect::new(10.0, 10.0, 20.0, 20.0), FRAC_PI_4, Vector2::one());
        assert!(clip.contains(20.0, 33.0), "the turned corner reaches below the upright box");
        assert!(!clip.contains(11.0, 11.0), "the upright corner is cut off");
        let scaled = UiClip::of_box(UiRect::new(10.0, 10.0, 20.0, 20.0), 0.0, Vector2::new(2.0, 1.0));
        assert!(scaled.contains(2.0, 20.0) && !scaled.contains(20.0, 5.0));
    }

    #[test]
    fn nested_clips_intersect() {
        let both = square(0.0, 0.0, 20.0).intersect(&square(10.0, 10.0, 20.0));
        assert!(both.contains(15.0, 15.0));
        assert!(!both.contains(5.0, 5.0) && !both.contains(25.0, 25.0));
        assert!(
            square(0.0, 0.0, 10.0)
                .intersect(&square(20.0, 20.0, 10.0))
                .is_empty(),
            "boxes that miss each other leave nothing"
        );
    }

    #[test]
    fn either_winding_cuts_the_same() {
        let flipped = UiClip::new(square(0.0, 0.0, 10.0).points.into_iter().rev().collect());
        assert!(flipped.contains(5.0, 5.0) && !flipped.contains(15.0, 5.0));
        assert!(UiClip::new(vec![Vector2::zero(), Vector2::one()]).is_empty());
        assert!(UiClip::of_box(UiRect::new(0.0, 0.0, 10.0, 10.0), 0.0, Vector2::new(0.0, 1.0)).is_empty(), "a box scaled to nothing hides everything");
    }

    #[test]
    fn cut_keeps_the_inside_and_carries_values_along_the_edge() {
        // a triangle with a value 0 at x = 0 and 1 at x = 20, cut at x = 10
        let triangle = vec![(Vector2::new(0.0, 0.0), 0.0), (Vector2::new(20.0, 0.0), 1.0), (Vector2::new(0.0, 20.0), 0.0)];
        let kept = square(-5.0, -5.0, 15.0).cut(triangle, |v| v.0, |a, b, t| (Vector2::lerp(a.0, b.0, t), a.1 + (b.1 - a.1) * t));
        assert!(kept.iter().all(|v| v.0.x <= 10.001 && v.0.y <= 10.001), "{:?}", kept);
        assert!(
            kept.iter()
                .any(|v| (v.0.x - 10.0).abs() < 0.001 && v.0.y.abs() < 0.001 && (v.1 - 0.5).abs() < 0.001),
            "{:?}",
            kept
        );
        assert!(
            square(30.0, 30.0, 5.0)
                .cut(vec![Vector2::zero(), Vector2::new(1.0, 0.0), Vector2::new(0.0, 1.0)], |p| *p, Vector2::lerp)
                .is_empty()
        );
    }
}
