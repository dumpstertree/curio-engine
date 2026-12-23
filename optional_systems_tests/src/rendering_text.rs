#[cfg(test)]
mod tests {
    use curio_core::{Color, FieldState, Vector2};
    use gameplay::traits::field_override::FieldOverride;
    use rendering_text::{AligmentHorizontal, AligmentVertical, RendererText};

    fn state<'a>(fields: &'a [FieldState], name: &str) -> &'a serde_json::Value {
        fields
            .iter()
            .find(|f| f.field_name == name)
            .map(|f| &f.data)
            .unwrap_or_else(|| panic!("field '{}' missing from get_state", name))
    }

    // most RendererText fields are private, so everything is asserted through get_state

    // ---------- defaults ----------

    #[test]
    fn defaults() {
        let text = RendererText::default();
        let fields = text.get_state();
        assert_eq!(state(&fields, "contents").as_str(), Some("Lorum ipsum..."));
        // f32 -> JSON -> f64 widens 0.05, so compare with tolerance
        let font_size = state(&fields, "font_size").as_f64().unwrap() as f32;
        assert!((font_size - 0.05).abs() < 0.0001, "font_size {}", font_size);
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("center"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("center"));
    }

    // ---------- builder ----------

    #[test]
    fn builder_sets_every_field() {
        let text = RendererText::builder()
            .contents("hello")
            .font_size(1.5)
            .bounds(Vector2::new(2.0, 3.0))
            .enabled(false)
            .tint(Color::new_hex("ff0000"))
            .horizontal_alignment(AligmentHorizontal::Left)
            .vertical_alignment(AligmentVertical::Top)
            .build();
        let fields = text.get_state();
        assert_eq!(state(&fields, "contents").as_str(), Some("hello"));
        assert_eq!(state(&fields, "font_size").as_f64(), Some(1.5));
        assert_eq!(state(&fields, "bounds")["x"].as_f64(), Some(2.0));
        assert_eq!(state(&fields, "bounds")["y"].as_f64(), Some(3.0));
        assert_eq!(state(&fields, "enabled").as_bool(), Some(false));
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("left"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("top"));
        assert_eq!(text.tint, Color::new_hex("ff0000"));
    }

    // ---------- apply ----------

    #[test]
    fn apply_contents() {
        let mut text = RendererText::default();
        text.apply("contents", "42");
        assert_eq!(state(&text.get_state(), "contents").as_str(), Some("42"));
        text.apply("contents", "42");
        assert_eq!(state(&text.get_state(), "contents").as_str(), Some("42"));
    }

    #[test]
    fn apply_font_size_valid_and_bad() {
        let mut text = RendererText::builder().font_size(2.0).build();
        text.apply("font_size", "0.75");
        assert_eq!(state(&text.get_state(), "font_size").as_f64(), Some(0.75));
        // a bad parse must not zero the font size
        text.apply("font_size", "big");
        assert_eq!(state(&text.get_state(), "font_size").as_f64(), Some(0.75));
    }

    #[test]
    fn apply_bounds_valid_and_bad() {
        let mut text = RendererText::default();
        text.apply("bounds", "(2, 4)");
        assert_eq!(state(&text.get_state(), "bounds")["x"].as_f64(), Some(2.0));
        // a bad parse must not zero the bounds
        text.apply("bounds", "(2, 4, 0)");
        text.apply("bounds", "garbage");
        let fields = text.get_state();
        assert_eq!(state(&fields, "bounds")["x"].as_f64(), Some(2.0));
        assert_eq!(state(&fields, "bounds")["y"].as_f64(), Some(4.0));
    }

    #[test]
    fn apply_tint_valid_and_bad() {
        let mut text = RendererText::default();
        text.apply("tint", "#00ff00");
        assert_eq!(text.tint, Color::new_hex("00ff00"));
        text.apply("tint", "not a color");
        assert_eq!(text.tint, Color::new_hex("00ff00"));
    }

    #[test]
    fn apply_alignments() {
        let mut text = RendererText::default();
        text.apply("align_horizontal", "left");
        text.apply("align_vertical", "top");
        let fields = text.get_state();
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("left"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("top"));

        text.apply("align_horizontal", "RIGHT");
        text.apply("align_vertical", "bottom");
        let fields = text.get_state();
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("right"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("bottom"));

        // anything else falls back to center
        text.apply("align_horizontal", "middle-ish");
        text.apply("align_vertical", "middle-ish");
        let fields = text.get_state();
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("center"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("center"));
    }

    #[test]
    fn apply_enabled() {
        let mut text = RendererText::default();
        text.apply("enabled", "false");
        assert!(!text.enabled);
    }

    // ---------- get_state round trips ----------

    #[test]
    fn get_state_values_reapply() {
        let text = RendererText::builder()
            .contents("round")
            .font_size(3.0)
            .horizontal_alignment(AligmentHorizontal::Right)
            .vertical_alignment(AligmentVertical::Bottom)
            .build();

        let mut other = RendererText::default();
        for field in text.get_state() {
            other.apply(&field.field_name.clone(), &field.data.to_string().trim_matches('"').to_string());
        }
        let fields = other.get_state();
        assert_eq!(state(&fields, "contents").as_str(), Some("round"));
        assert_eq!(state(&fields, "font_size").as_f64(), Some(3.0));
        assert_eq!(state(&fields, "align_horizontal").as_str(), Some("right"));
        assert_eq!(state(&fields, "align_vertical").as_str(), Some("bottom"));
    }

    // ---------- cast_shadows ----------

    #[test]
    fn casts_shadows_by_default() {
        assert!(RendererText::default().cast_shadows);
        assert!(RendererText::builder().build().cast_shadows);
        assert_eq!(state(&RendererText::default().get_state(), "cast_shadows").as_bool(), Some(true));
    }

    #[test]
    fn builder_turns_cast_shadows_off() {
        let renderer = RendererText::builder().cast_shadows(false).build();
        assert!(!renderer.cast_shadows);
        assert_eq!(state(&renderer.get_state(), "cast_shadows").as_bool(), Some(false));
    }

    #[test]
    fn apply_cast_shadows_valid_and_bad() {
        let mut renderer = RendererText::default();
        renderer.apply("cast_shadows", "false");
        assert!(!renderer.cast_shadows);
        renderer.apply("cast_shadows", "nope");
        assert!(!renderer.cast_shadows, "a bad value should keep the current setting");
        renderer.apply("cast_shadows", " true ");
        assert!(renderer.cast_shadows);
    }

    #[test]
    fn cast_shadows_round_trips_through_field_state() {
        let source = RendererText::builder().cast_shadows(false).build();
        let mut copy = RendererText::default();
        for field in source.get_state() {
            copy.apply(&field.field_name, field.data.to_string().trim_matches('"'));
        }
        assert!(!copy.cast_shadows);
    }
}

#[cfg(test)]
mod habit_tests {
    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, Nerve, NetworkModes, Services, Severity};
    use ext_rendering::SysRecordRendering;
    use gameplay::{built_in::facet::transform::transform3d::Transform3D, context_3d::Context3D, form::Form, static_data::global_ecs::get_global_ecs_instances};
    use rendering_text::RendererText;

    // the ledger logs through the Services singleton
    fn stand_up_services() {
        static SERVICES: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let null_void: *const () = std::ptr::null();
            let services: *mut Services = Box::into_raw(Box::new(Services {
                logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
                assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
                gpu: Gpu {
                    device: null_void,
                    queue: null_void,
                    capture_texture: null_void,
                    capture_width: 0,
                    capture_height: 0,
                },
                fixed_delta_time: 0.0,
            }));
            Services::set(services);
            true
        });
        assert!(*SERVICES);
    }

    fn new_context() -> Context3D {
        stand_up_services();
        Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new())))
    }

    fn text_form(context: &mut Context3D) -> Form {
        context
            .spawner("label")
            .facet(Transform3D::default())
            .facet(RendererText::builder().contents("x").build())
            .spawn()
    }

    // drawing an enabled label needs the font asset and a gpu, so only the skip path is covered here
    fn draw_calls_after_one_tick(context: &mut Context3D) -> usize {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledger = Ledger::new(network.clone());
        let mut nerve = Nerve::new(network);
        let mut habits: Vec<_> = get_global_ecs_instances()
            .into_iter()
            .filter(|h| h.name() == "rendering_text::habit::habit_update::Instance")
            .collect();
        assert_eq!(habits.len(), 1, "text habit not registered");
        habits[0].did_tick(&mut ledger, context, &mut nerve);
        ledger.read::<SysRecordRendering>().draw_calls.len()
    }

    #[test]
    fn disabled_form_draws_no_text() {
        let mut context = new_context();
        let mut form = text_form(&mut context);
        form.set_enabled(false);
        assert_eq!(draw_calls_after_one_tick(&mut context), 0);
    }

    #[test]
    fn form_under_disabled_parent_draws_no_text() {
        let mut context = new_context();
        let mut parent = context.spawner("group").spawn();
        let child = text_form(&mut context);
        child.set_parent(Some(parent.clone()));
        parent.set_enabled(false);
        assert_eq!(draw_calls_after_one_tick(&mut context), 0);
    }
}
