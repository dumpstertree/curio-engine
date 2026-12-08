#[cfg(test)]
mod tests {
    use curio_core::Vector2;
    use gameplay::traits::field_override::FieldOverride;
    use std::f32::consts::FRAC_PI_2;
    use ui_overlay::{UiKind, UiNode, UiRect};

    #[test]
    fn a_built_node_starts_upright() {
        let node = UiNode::builder()
            .kind(UiKind::Block)
            .size(10.0, 10.0)
            .build();
        assert_eq!((node.rotation, node.scale, node.depth), (0.0, Vector2::one(), 0.0));
    }

    #[test]
    fn hit_test_uses_the_resolved_turn_and_scale() {
        let mut node = UiNode::builder().kind(UiKind::Button).build();
        node.rect = UiRect::new(0.0, 45.0, 100.0, 10.0);
        assert!(node.hit_test(95.0, 50.0));
        node.rotation = FRAC_PI_2;
        assert!(!node.hit_test(95.0, 50.0));
        assert!(node.hit_test(50.0, 95.0));
        node.rotation = 0.0;
        node.scale = Vector2::new(0.5, 1.0);
        assert!(!node.hit_test(95.0, 50.0));
    }

    #[test]
    fn the_vector_kind_path_and_fill_rule_round_trip() {
        let mut node = UiNode::builder().build();
        node.apply("kind", "vector");
        node.apply("path", "M0 0 H10 V10 Z");
        node.apply("even_odd", "true");
        assert_eq!((node.kind, node.path.as_str(), node.even_odd), (UiKind::Vector, "M0 0 H10 V10 Z", true));
        let state = node.get_state();
        let field = |name: &str| {
            state
                .iter()
                .find(|f| f.field_name == name)
                .map(|f| f.data.clone())
        };
        assert_eq!(field("kind"), Some(serde_json::Value::String("vector".to_string())));
        assert_eq!(field("path"), Some(serde_json::Value::String("M0 0 H10 V10 Z".to_string())));
        assert_eq!(field("even_odd"), Some(serde_json::Value::Bool(true)));
    }

    #[test]
    fn the_image_field_takes_a_uid_and_round_trips() {
        let mut node = UiNode::builder().kind(UiKind::Image).build();
        assert_eq!(node.image, None);
        node.apply("image", " 42 ");
        assert_eq!(node.image, Some(42));
        let state = node.get_state();
        let image = state
            .iter()
            .find(|field| field.field_name == "image")
            .expect("image is serialized");
        assert_eq!(image.data, serde_json::Value::String("42".to_string()));
        node.apply("image", "");
        assert_eq!(node.image, None);
    }

    #[test]
    fn a_spine_node_takes_its_asset_animation_and_looping() {
        assert_eq!(UiKind::parse("Spine"), Some(UiKind::Spine));
        assert_eq!(UiKind::Spine.serialize(), "spine");
        let built = UiNode::builder()
            .kind(UiKind::Spine)
            .spine(7, "walk", false)
            .build();
        assert_eq!((built.spine, built.animation.as_str(), built.looping, built.spine_time), (Some(7), "walk", false, 0.0));

        let mut node = UiNode::builder().kind(UiKind::Spine).build();
        assert!(node.looping, "ui animations loop unless told otherwise");
        node.apply("spine", "12");
        node.apply("animation", "run");
        node.apply("looping", "false");
        let state = node.get_state();
        let field = |name: &str| {
            state
                .iter()
                .find(|field| field.field_name == name)
                .map(|field| field.data.clone())
        };
        assert_eq!(field("spine"), Some(serde_json::Value::String("12".to_string())));
        assert_eq!(field("animation"), Some(serde_json::Value::String("run".to_string())));
        assert_eq!(field("looping"), Some(serde_json::Value::Bool(false)));
        node.apply("spine", "");
        assert_eq!(node.spine, None);
    }

    #[test]
    fn a_new_animation_restarts_but_reapplying_the_same_one_does_not() {
        let mut node = UiNode::builder()
            .kind(UiKind::Spine)
            .spine(7, "walk", true)
            .build();
        node.spine_time = 2.0;
        // FormBuilder re-applies every field onto an existing facet, which must not rewind it
        node.apply("animation", "walk");
        assert_eq!(node.spine_time, 2.0);
        node.apply("animation", "jump");
        assert_eq!((node.animation.as_str(), node.spine_time), ("jump", 0.0));
        node.spine_time = 1.0;
        node.play("land", false);
        assert_eq!((node.animation.as_str(), node.looping, node.spine_time), ("land", false, 0.0));
    }

    #[test]
    fn the_clip_flag_defaults_off_and_round_trips() {
        let mut node = UiNode::builder().build();
        assert!(!node.clip, "a panel clips nothing unless asked");
        assert!(UiNode::builder().clip(true).build().clip);
        node.apply("clip", "true");
        assert!(node.clip);
        node.apply("clip", "maybe");
        assert!(node.clip, "a bad value keeps the current one");
        let state = node.get_state();
        assert!(
            state
                .iter()
                .any(|field| field.field_name == "clip" && field.data == serde_json::Value::Bool(true))
        );
    }
}
