#[cfg(test)]
mod tests {
    use curio_core::{Color, FieldState};
    use gameplay::traits::field_override::FieldOverride;
    use rendering_static::RendererStatic;

    fn state<'a>(fields: &'a [FieldState], name: &str) -> &'a serde_json::Value {
        fields
            .iter()
            .find(|f| f.field_name == name)
            .map(|f| &f.data)
            .unwrap_or_else(|| panic!("field '{}' missing from get_state", name))
    }

    #[test]
    fn defaults() {
        let renderer = RendererStatic::default();
        assert!(renderer.asset.is_none());
        assert_eq!(renderer.tint, Color::white());
    }

    #[test]
    fn builder_sets_tint() {
        let renderer = RendererStatic::builder()
            .tint(Color::new_hex("4488ff"))
            .build();
        assert_eq!(renderer.tint, Color::new_hex("4488ff"));
        assert!(renderer.asset.is_none());
    }

    #[test]
    fn builder_defaults_match_default() {
        let built = RendererStatic::builder().build();
        assert_eq!(built.tint, RendererStatic::default().tint);
    }

    #[test]
    fn apply_tint_valid() {
        let mut renderer = RendererStatic::default();
        renderer.apply("tint", "#010203");
        assert_eq!(renderer.tint, Color::new_hex("010203"));
    }

    #[test]
    fn apply_tint_bad_keeps_current() {
        let mut renderer = RendererStatic::builder()
            .tint(Color::new_hex("111111"))
            .build();
        renderer.apply("tint", "oops");
        assert_eq!(renderer.tint, Color::new_hex("111111"));
    }

    #[test]
    fn apply_unknown_field_ignored() {
        let mut renderer = RendererStatic::default();
        renderer.apply("bogus", "x");
        assert_eq!(renderer.tint, Color::white());
    }

    #[test]
    fn get_state_exposes_tint_and_cast_shadows() {
        let fields = RendererStatic::default().get_state();
        assert_eq!(fields.len(), 2);
        assert!(state(&fields, "tint").is_object() || state(&fields, "tint").is_string());
    }

    // ---------- cast_shadows ----------

    #[test]
    fn casts_shadows_by_default() {
        assert!(RendererStatic::default().cast_shadows);
        assert!(RendererStatic::builder().build().cast_shadows);
        assert_eq!(state(&RendererStatic::default().get_state(), "cast_shadows").as_bool(), Some(true));
    }

    #[test]
    fn builder_turns_cast_shadows_off() {
        let renderer = RendererStatic::builder().cast_shadows(false).build();
        assert!(!renderer.cast_shadows);
        assert_eq!(state(&renderer.get_state(), "cast_shadows").as_bool(), Some(false));
    }

    #[test]
    fn apply_cast_shadows_valid_and_bad() {
        let mut renderer = RendererStatic::default();
        renderer.apply("cast_shadows", "false");
        assert!(!renderer.cast_shadows);
        renderer.apply("cast_shadows", "nope");
        assert!(!renderer.cast_shadows, "a bad value should keep the current setting");
        renderer.apply("cast_shadows", " true ");
        assert!(renderer.cast_shadows);
    }

    #[test]
    fn cast_shadows_round_trips_through_field_state() {
        let source = RendererStatic::builder().cast_shadows(false).build();
        let mut copy = RendererStatic::default();
        for field in source.get_state() {
            copy.apply(&field.field_name, field.data.to_string().trim_matches('"'));
        }
        assert!(!copy.cast_shadows);
    }
}
