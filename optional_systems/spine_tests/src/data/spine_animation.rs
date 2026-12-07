#[cfg(test)]
mod tests {
    use spine::{SpineAnimation, SpineFrame, SpineMesh};
    use std::sync::Arc;

    fn frame(x: f32) -> Arc<SpineFrame> {
        Arc::new(SpineFrame::new(vec![SpineMesh::new(vec![[x, 0.0, 0.0], [x + 1.0, 1.0, 0.0]], vec![[0.0, 0.0]; 2], vec![])]))
    }
    fn animation(count: usize) -> SpineAnimation {
        SpineAnimation::new((0..count).map(|i| frame(i as f32)).collect())
    }

    #[test]
    fn looping_wraps_and_a_one_shot_holds_the_last_frame() {
        let anim = animation(24);
        assert_eq!(anim.frame_index_for_time(0.0, true), 0);
        assert_eq!(anim.frame_index_for_time(0.5, true), 12);
        assert_eq!(anim.frame_index_for_time(1.5, true), 12);
        assert_eq!(anim.frame_index_for_time(1.5, false), 23);
        assert_eq!(anim.frame_index_for_time(-1.0, true), 0);
        assert_eq!(anim.frame_index_for_time(f32::NAN, true), 0);
    }

    #[test]
    fn an_empty_animation_never_indexes_out_of_range() {
        let anim = animation(0);
        assert_eq!(anim.frame_index_for_time(3.0, true), 0);
        assert!(anim.frame(0).is_none());
        assert_eq!(anim.bounds(), None);
    }

    #[test]
    fn bounds_are_the_union_of_every_frame() {
        assert_eq!(animation(3).bounds(), Some([0.0, 0.0, 3.0, 1.0]));
        assert!((animation(12).duration() - 0.5).abs() < 0.0001);
    }
}
