#[cfg(test)]
mod tests {
    use curio_core::{Color, FieldState, RecordOverride, Vector3};
    use gameplay::traits::field_override::FieldOverride;
    use lighting::{AmbientLightSettings, DrawCallLight, Light, LightType, PointShadowSettings, SysRecordAmbient, SysRecordLights, SysRecordPointShadows, SysRecordSun, MAX_POINT_SHADOWS};

    fn state<'a>(fields: &'a [FieldState], name: &str) -> &'a serde_json::Value {
        fields
            .iter()
            .find(|f| f.field_name == name)
            .map(|f| &f.data)
            .unwrap_or_else(|| panic!("field '{}' missing from get_state", name))
    }

    // ---------- builder ----------

    #[test]
    fn builder_defaults() {
        let light = Light::builder().build();
        assert_eq!(light.light_type, LightType::Directional);
        assert_eq!(light.direction, Vector3::down());
        assert_eq!(light.color, Color::white());
        assert_eq!(light.radius, 5.0);
        assert_eq!(light.falloff, 1.0);
        assert_eq!(light.intensity, 1.0);
    }

    #[test]
    fn builder_sets_falloff_and_never_below_zero() {
        assert_eq!(Light::builder().falloff(2.5).build().falloff, 2.5);
        assert_eq!(Light::builder().falloff(-1.0).build().falloff, 0.0);
    }

    #[test]
    fn apply_falloff() {
        let mut light = Light::builder().build();
        light.apply("falloff", "3");
        assert_eq!(light.falloff, 3.0);
        light.apply("falloff", "-2");
        assert_eq!(light.falloff, 0.0, "a negative falloff clamps to 0");
        light.apply("falloff", "steep");
        assert_eq!(light.falloff, 0.0, "a bad falloff keeps the current one");
        assert_eq!(state(&light.get_state(), "falloff").as_f64(), Some(0.0));
    }

    #[test]
    fn a_draw_call_light_defaults_to_the_default_falloff() {
        assert_eq!(DrawCallLight::default().falloff, 1.0);
        assert_eq!(SysRecordSun::default().get_draw_call().falloff, 1.0);
    }

    #[test]
    fn builder_sets_every_field() {
        let light = Light::builder()
            .light_type(LightType::Point)
            .direction(Vector3::new(0.0, 1.0, 0.0))
            .radius(12.0)
            .intensity(0.5)
            .build();
        assert_eq!(light.light_type, LightType::Point);
        assert_eq!(light.direction, Vector3::new(0.0, 1.0, 0.0));
        assert_eq!(light.radius, 12.0);
        assert_eq!(light.intensity, 0.5);
    }

    // ---------- apply / get_state ----------

    #[test]
    fn apply_type() {
        let mut light = Light::builder().build();
        light.apply("type", "point");
        assert_eq!(light.light_type, LightType::Point);
        light.apply("type", "DIRECTIONAL");
        assert_eq!(light.light_type, LightType::Directional);
    }

    #[test]
    fn apply_type_bad_keeps_current() {
        let mut light = Light::builder().light_type(LightType::Point).build();
        light.apply("type", "spotlight");
        assert_eq!(light.light_type, LightType::Point);
    }

    #[test]
    fn apply_direction() {
        let mut light = Light::builder().build();
        light.apply("direction", "(0, 1, 0)");
        assert_eq!(light.direction, Vector3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn apply_direction_bad_keeps_current() {
        let mut light = Light::builder().build();
        let before = light.direction;
        light.apply("direction", "not a vector");
        assert_eq!(light.direction, before);
    }

    #[test]
    fn apply_radius_and_intensity() {
        let mut light = Light::builder().build();
        light.apply("radius", "3.5");
        light.apply("intensity", "0.25");
        assert_eq!(light.radius, 3.5);
        assert_eq!(light.intensity, 0.25);
    }

    #[test]
    fn apply_radius_bad_keeps_current() {
        // a radius of 0 breaks point light falloff
        let mut light = Light::builder().radius(5.0).build();
        light.apply("radius", "zero");
        assert_eq!(light.radius, 5.0);
    }

    #[test]
    fn apply_color_hex() {
        let mut light = Light::builder().build();
        light.apply("color", "#ff0000");
        assert_eq!(light.color, Color::new_hex("ff0000"));
    }

    #[test]
    fn get_state_exposes_all_fields() {
        let light = Light::builder()
            .light_type(LightType::Point)
            .radius(7.0)
            .intensity(2.0)
            .build();
        let fields = light.get_state();
        assert_eq!(state(&fields, "type").as_str(), Some("point"));
        assert_eq!(state(&fields, "radius").as_f64(), Some(7.0));
        assert_eq!(state(&fields, "intensity").as_f64(), Some(2.0));
    }

    #[test]
    fn get_state_apply_round_trip() {
        // what get_state writes must be re-appliable
        let mut light = Light::builder().build();
        for field in light.get_state() {
            light.apply(&field.field_name.clone(), &field.data.to_string());
        }
        assert!(light.radius > 0.0);
    }

    // ---------- sun ----------

    #[test]
    fn sun_draw_call_maps_fields() {
        let mut sun = SysRecordSun::default();
        sun.direction = Vector3::new(-0.25, -1.0, -0.15);
        sun.color = Color::white();
        let draw = sun.get_draw_call();
        assert_eq!(draw.light_type, LightType::Directional);
        assert_eq!(draw.direction, [-0.25, -1.0, -0.15]);
        assert_eq!(draw.position, [0.0, 0.0, 0.0]);
        assert_eq!(draw.intensity, 1.0);
    }

    #[test]
    fn sun_cast_shadows_flag() {
        let mut sun = SysRecordSun::default();
        assert!(!sun.cast_shadows);
        sun.cast_shadows = true;
        assert!(sun.cast_shadows);
    }

    // ---------- ambient record ----------

    #[test]
    fn ambient_defaults_to_the_old_built_in_white_tenth() {
        let record = SysRecordAmbient::default();
        assert_eq!(record.settings, AmbientLightSettings::default());
        assert_eq!(record.settings.color, Color::white());
        assert_eq!(record.settings.strength, 0.1);
    }

    #[test]
    fn ambient_state_round_trips_through_set_state() {
        let mut record = SysRecordAmbient::default();
        record.settings.color = Color::new_hex("#3366CCFF");
        record.settings.strength = 0.25;
        let fields = record.get_state();
        assert_eq!(state(&fields, "color").as_str(), Some("#3366CCFF"));
        assert_eq!(state(&fields, "strength").as_f64(), Some(0.25));

        let mut copy = SysRecordAmbient::default();
        for field in &fields {
            let value = field
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| field.data.to_string());
            copy.set_state(&field.field_name, &value);
        }
        assert_eq!(copy.settings, record.settings);
    }

    #[test]
    fn ambient_set_state_ignores_bad_values() {
        let mut record = SysRecordAmbient::default();
        record.set_state("strength", "lots");
        record.set_state("color", "gloomy");
        record.set_state("nonsense", "1");
        assert_eq!(record.settings, AmbientLightSettings::default());
    }

    // ---------- point light shadows ----------

    #[test]
    fn a_light_casts_no_shadow_unless_asked() {
        assert!(!Light::builder().build().cast_shadows);
        assert!(!DrawCallLight::default().cast_shadows);
        assert_eq!(DrawCallLight::default().shadow_layer, -1);
        assert!(Light::builder().cast_shadows(true).build().cast_shadows);
    }

    #[test]
    fn cast_shadows_round_trips_through_field_state() {
        let mut light = Light::builder().light_type(LightType::Point).build();
        light.apply("cast_shadows", "true");
        assert!(light.cast_shadows);
        assert_eq!(state(&light.get_state(), "cast_shadows").as_bool(), Some(true));
        light.apply("cast_shadows", "maybe");
        assert!(light.cast_shadows, "a bad value keeps the current one");
        light.apply("cast_shadows", "false");
        assert!(!light.cast_shadows);
    }

    #[test]
    fn point_shadow_settings_default_to_four_lights_at_256() {
        let record = SysRecordPointShadows::default();
        assert_eq!(record.settings, PointShadowSettings::default());
        assert_eq!(record.settings.max_lights, 4);
        assert_eq!(record.settings.resolution, 256);
        assert_eq!(record.settings.fade_distance, 2.0);
    }

    #[test]
    fn point_shadow_settings_round_trip_through_set_state() {
        let mut record = SysRecordPointShadows::default();
        record.settings = PointShadowSettings { max_lights: 2, resolution: 512, fade_distance: 0.5 };
        let fields = record.get_state();
        assert_eq!(state(&fields, "max_lights").as_u64(), Some(2));
        assert_eq!(state(&fields, "resolution").as_u64(), Some(512));
        assert_eq!(state(&fields, "fade_distance").as_f64(), Some(0.5));
        let mut copy = SysRecordPointShadows::default();
        for field in &fields {
            copy.set_state(&field.field_name, &field.data.to_string());
        }
        assert_eq!(copy.settings, record.settings);
    }

    #[test]
    fn point_shadow_settings_are_clamped_and_ignore_bad_values() {
        let mut record = SysRecordPointShadows::default();
        record.set_state("max_lights", "99");
        record.set_state("resolution", "1");
        record.set_state("fade_distance", "-3");
        assert_eq!(
            record.settings,
            PointShadowSettings {
                max_lights: MAX_POINT_SHADOWS,
                resolution: 16,
                fade_distance: 0.0
            }
        );
        record.set_state("max_lights", "lots");
        record.set_state("resolution", "huge");
        assert_eq!(record.settings.max_lights, MAX_POINT_SHADOWS);
        assert_eq!(record.settings.resolution, 16);
    }

    // ---------- lights record ----------

    #[test]
    fn lights_record_starts_empty() {
        let record = SysRecordLights::default();
        assert!(record.all_lights.is_empty());
    }

    #[test]
    fn draw_call_light_defaults() {
        let light = DrawCallLight::default();
        assert_eq!(light.light_type, LightType::Point);
        assert_eq!(light.position, [0.0, 0.0, 0.0]);
    }
}

#[cfg(test)]
mod habit_tests {
    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, Nerve, NetworkModes, Services, Severity, Vector3};
    use gameplay::{
        built_in::facet::transform::transform3d::{update_transform3d, Transform3D},
        context_3d::Context3D,
        form::Form,
        static_data::global_ecs::get_global_ecs_instances,
    };
    use lighting::{DrawCallLight, Light, SysRecordLights};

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

    fn light_form(context: &mut Context3D) -> Form {
        context
            .spawner("lamp")
            .facet(Transform3D::default())
            .facet(Light::builder().build())
            .spawn()
    }

    // the lights habit is crate private, so it is picked from the global registry by type path
    fn lights_after_one_tick(context: &mut Context3D) -> usize {
        drawn_lights(context).len()
    }

    // the transform tick stores world matrices before the lights habit reads them in did_tick
    fn drawn_lights(context: &mut Context3D) -> Vec<DrawCallLight> {
        update_transform3d(context);
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledger = Ledger::new(network.clone());
        let mut nerve = Nerve::new(network);
        let mut habits: Vec<_> = get_global_ecs_instances()
            .into_iter()
            .filter(|h| h.name() == "lighting::habit::update_lights::Instance")
            .collect();
        assert_eq!(habits.len(), 1, "lights habit not registered");
        habits[0].did_tick(&mut ledger, context, &mut nerve);
        ledger.read::<SysRecordLights>().all_lights.clone()
    }

    #[test]
    fn a_shadow_casting_light_facet_draws_a_shadow_casting_light() {
        let mut context = new_context();
        context
            .spawner("lamp")
            .facet(Transform3D::default())
            .facet(
                Light::builder()
                    .light_type(lighting::LightType::Point)
                    .cast_shadows(true)
                    .build(),
            )
            .spawn();
        let lights = drawn_lights(&mut context);
        assert!(lights[0].cast_shadows);
    }

    #[test]
    fn enabled_form_lights_the_scene() {
        let mut context = new_context();
        light_form(&mut context);
        assert_eq!(lights_after_one_tick(&mut context), 1);
    }

    #[test]
    fn disabled_form_does_not_light_the_scene() {
        let mut context = new_context();
        let mut form = light_form(&mut context);
        form.set_enabled(false);
        assert_eq!(lights_after_one_tick(&mut context), 0);
    }

    #[test]
    fn form_under_disabled_parent_does_not_light_the_scene() {
        let mut context = new_context();
        let mut parent = context.spawner("group").spawn();
        let child = light_form(&mut context);
        child.set_parent(Some(parent.clone()));
        parent.set_enabled(false);
        assert_eq!(lights_after_one_tick(&mut context), 0);
    }

    #[test]
    fn light_under_moved_parent_is_placed_in_world_space() {
        let mut context = new_context();
        let parent = context.spawner("platform").position(10.0, 0.0, 0.0).spawn();
        let child = context
            .spawner("lamp")
            .position(0.0, 2.0, 0.0)
            .facet(Light::builder().build())
            .spawn();
        child.set_parent(Some(parent));
        let lights = drawn_lights(&mut context);
        assert_eq!(lights.len(), 1);
        let p = lights[0].position;
        assert!((Vector3::new(p[0], p[1], p[2]) - Vector3::new(10.0, 2.0, 0.0)).magnitude() < 0.0001, "light drawn at {:?}", p);
    }
}

#[cfg(test)]
mod visible_lights_tests {
    use curio_core::{FrustrumPlanes, Matrix4x4, Vector3};
    use lighting::{visible_lights, DrawCallLight, LightType};

    // a box view volume: x and y within 10, z from 0.1 to 100
    fn box_volume() -> FrustrumPlanes {
        FrustrumPlanes::from_view_proj(Matrix4x4::orthographic_lh_zo(-10.0, 10.0, -10.0, 10.0, 0.1, 100.0).model)
    }

    fn point(x: f32, z: f32, radius: f32) -> DrawCallLight {
        DrawCallLight {
            light_type: LightType::Point,
            position: [x, 0.0, z],
            radius,
            ..Default::default()
        }
    }

    #[test]
    fn point_lights_whose_radius_misses_the_view_are_culled() {
        let lights = vec![point(0.0, 10.0, 1.0), point(15.0, 10.0, 6.0), point(15.0, 10.0, 4.0), point(0.0, -5.0, 3.0)];
        let (visible, culled) = visible_lights(&lights, Some(&box_volume()), Vector3::zero(), 15);
        let kept: Vec<[f32; 3]> = visible.iter().map(|l| l.position).collect();
        assert_eq!(kept, vec![lights[0].position, lights[1].position], "only the light inside and the one whose radius reaches in should stay");
        assert_eq!(culled, 2);
    }

    #[test]
    fn directional_lights_are_never_culled() {
        let sun = DrawCallLight {
            light_type: LightType::Directional,
            position: [500.0, 0.0, -500.0],
            ..Default::default()
        };
        let (visible, culled) = visible_lights(&[sun.clone()], Some(&box_volume()), Vector3::zero(), 15);
        assert!(visible == vec![sun], "the directional light should be kept");
        assert_eq!(culled, 0);
    }

    #[test]
    fn without_a_frustrum_nothing_is_culled() {
        let lights = vec![point(500.0, 10.0, 1.0)];
        let (visible, culled) = visible_lights(&lights, None, Vector3::zero(), 15);
        assert_eq!(visible.len(), 1);
        assert_eq!(culled, 0);
    }

    #[test]
    fn over_the_slots_the_nearest_lights_are_kept() {
        // twenty visible lights, farthest first, so a plain truncation would keep the wrong ones
        let lights: Vec<DrawCallLight> = (0..20)
            .rev()
            .map(|i| point(0.0, 1.0 + i as f32 * 4.0, 1.0))
            .collect();
        let (visible, culled) = visible_lights(&lights, Some(&box_volume()), Vector3::zero(), 15);
        assert_eq!(culled, 0);
        assert_eq!(visible.len(), 15);
        let farthest_kept = visible.iter().map(|l| l.position[2]).fold(0.0, f32::max);
        assert_eq!(farthest_kept, 1.0 + 14.0 * 4.0, "the five farthest lights should be the ones dropped");
    }
}

#[cfg(test)]
mod shadowed_point_lights_tests {
    use curio_core::{FrustrumPlanes, Matrix4x4, Vector3};
    use lighting::{shadowed_point_lights, DrawCallLight, LightType, PointShadowSettings};

    fn box_volume() -> FrustrumPlanes {
        FrustrumPlanes::from_view_proj(Matrix4x4::orthographic_lh_zo(-10.0, 10.0, -10.0, 10.0, 0.1, 100.0).model)
    }

    fn point(z: f32, cast_shadows: bool) -> DrawCallLight {
        DrawCallLight {
            light_type: LightType::Point,
            position: [0.0, 0.0, z],
            radius: 1.0,
            cast_shadows,
            ..Default::default()
        }
    }

    fn settings(max_lights: usize, fade_distance: f32) -> PointShadowSettings {
        PointShadowSettings { max_lights, fade_distance, ..Default::default() }
    }

    #[test]
    fn only_shadow_casting_point_lights_get_a_shadow() {
        let mut lights = vec![
            point(5.0, false),
            point(6.0, true),
            DrawCallLight {
                light_type: LightType::Directional,
                cast_shadows: true,
                ..Default::default()
            },
        ];
        let shadowed = shadowed_point_lights(&mut lights, Some(&box_volume()), Vector3::zero(), &settings(4, 2.0));
        assert_eq!(shadowed, vec![1]);
        assert_eq!(lights[1].shadow_strength, 1.0, "with nothing over budget the shadow is at full strength");
        assert_eq!(lights[0].shadow_strength, 0.0);
    }

    #[test]
    fn over_budget_the_nearest_get_shadows_nearest_first() {
        let mut lights: Vec<DrawCallLight> = [9.0, 3.0, 7.0, 1.0, 5.0]
            .iter()
            .map(|&z| point(z, true))
            .collect();
        let shadowed = shadowed_point_lights(&mut lights, Some(&box_volume()), Vector3::zero(), &settings(2, 0.0));
        assert_eq!(shadowed, vec![3, 1], "the lights at 1 and 3 are nearest");
        assert!(lights.iter().all(|l| l.shadow_layer == -1), "layers are the renderer's to fill");
        assert_eq!(lights[3].shadow_strength, 1.0, "a fade distance of 0 switches at once");
        assert_eq!(lights[2].shadow_strength, 0.0);
    }

    #[test]
    fn a_shadow_fades_out_as_the_next_light_comes_as_near() {
        // budget 1: the light at 4 is in, the one at 5 is out, 1 unit apart over a fade of 2
        let mut lights = vec![point(5.0, true), point(4.0, true)];
        let shadowed = shadowed_point_lights(&mut lights, Some(&box_volume()), Vector3::zero(), &settings(1, 2.0));
        assert_eq!(shadowed, vec![1]);
        assert!((lights[1].shadow_strength - 0.5).abs() < 1e-6, "got {}", lights[1].shadow_strength);
        // as they cross, the strength reaches 0 from both sides, so neither shadow pops
        let mut level = vec![point(4.999, true), point(5.0, true)];
        shadowed_point_lights(&mut level, Some(&box_volume()), Vector3::zero(), &settings(1, 2.0));
        assert!(level[0].shadow_strength < 0.001);
    }

    #[test]
    fn lights_out_of_view_or_past_the_light_slots_get_no_shadow() {
        let mut lights = vec![point(-50.0, true)];
        assert!(shadowed_point_lights(&mut lights, Some(&box_volume()), Vector3::zero(), &settings(4, 2.0)).is_empty());
        // 15 nearer unshadowed lights fill every slot the 3D pass has, so the shadowed one is never drawn
        let mut crowded: Vec<DrawCallLight> = (0..15)
            .map(|i| point(1.0 + i as f32 * 0.1, false))
            .collect();
        crowded.push(point(20.0, true));
        assert!(shadowed_point_lights(&mut crowded, Some(&box_volume()), Vector3::zero(), &settings(4, 2.0)).is_empty());
    }

    #[test]
    fn a_light_left_over_from_last_frame_is_reset() {
        let mut lights = vec![DrawCallLight {
            shadow_layer: 3,
            shadow_strength: 1.0,
            ..point(5.0, false)
        }];
        shadowed_point_lights(&mut lights, Some(&box_volume()), Vector3::zero(), &settings(4, 2.0));
        assert_eq!(lights[0].shadow_layer, -1);
        assert_eq!(lights[0].shadow_strength, 0.0);
    }
}
