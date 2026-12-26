#[cfg(test)]
mod tests {
    use curio_core::{AssetCommon, Color, FieldState, RecordOverride};
    use ext_rendering::data::material::ShaderDesc;
    use ext_rendering::MaterialShader;
    use ext_rendering::{
        AmbientOcclusionSettings, AntiAliasingSettings, BloomSettings, ColorDepthSettings, ColorGradingSettings, FogScatteringResolution, FogScatteringSettings, FogSettings, GlobalIlluminationSettings, OutlineSettings, RenderSizeSettings, SunShaftsSettings, SysRecordAmbientOcclusion,
        SysRecordAntiAliasing, SysRecordBloom, SysRecordColorDepth, SysRecordColorGrading, SysRecordFog, SysRecordFogScattering, SysRecordGlobalIllumination, SysRecordOutline, SysRecordRenderSize, SysRecordRendering, SysRecordSunShafts, SysRecordToneMapping, SysRecordVignette, SysRecordWind,
        SysRecordWorldCurvature, ToneMappingOperator, ToneMappingSettings, UpscaleFilter, VegetationSettings, VegetationVertex, VignetteSettings, WindClock, WindSettings, WorldCurvatureSettings,
    };

    fn state<'a>(fields: &'a [FieldState], name: &str) -> &'a serde_json::Value {
        fields
            .iter()
            .find(|f| f.field_name == name)
            .map(|f| &f.data)
            .unwrap_or_else(|| panic!("field '{}' missing from get_state", name))
    }

    // ---------- shader descriptors ----------

    #[test]
    fn shader_desc_from_bits_parses_json() {
        let json = br#"{"shader_module_path":"shader_module_lit","textures":[{"label":"diffuse"}],"colors":[{"label":"base"}]}"#;
        let desc = ShaderDesc::from_bits(&json.to_vec());
        assert_eq!(desc.shader_module_path, "shader_module_lit");
        assert_eq!(desc.textures.len(), 1);
        assert_eq!(desc.colors.len(), 1);
    }

    #[test]
    fn shader_desc_from_bits_empty_lists() {
        let json = br#"{"shader_module_path":"shader_module_unlit","textures":[],"colors":[]}"#;
        let desc = ShaderDesc::from_bits(&json.to_vec());
        assert_eq!(desc.shader_module_path, "shader_module_unlit");
        assert!(desc.textures.is_empty());
        assert!(desc.colors.is_empty());
    }

    #[test]
    fn material_shader_from_path_resolves_built_in_shaders() {
        assert_eq!(MaterialShader::from_path("shader_module_lit"), MaterialShader::Lit);
        assert_eq!(MaterialShader::from_path("shader_module_unlit"), MaterialShader::Unlit);
        assert_eq!(MaterialShader::from_path("shader_module_vegetation"), MaterialShader::Vegetation);
        assert_eq!(MaterialShader::from_path("shader_module_nope"), MaterialShader::Unknown);
    }

    #[test]
    fn shader_desc_from_bits_rejects_garbage() {
        let garbage = b"this is not json".to_vec();
        let result = std::panic::catch_unwind(|| ShaderDesc::from_bits(&garbage));
        assert!(result.is_err());
    }

    // ---------- record ----------

    #[test]
    fn rendering_record_starts_empty() {
        let record = SysRecordRendering::default();
        assert!(record.draw_calls.is_empty());
    }

    #[test]
    fn rendering_record_state_shows_count() {
        let record = SysRecordRendering::default();
        let fields = record.get_state();
        assert_eq!(state(&fields, "num_calls").as_u64(), Some(0));
    }

    // ---------- bloom record ----------

    #[test]
    fn bloom_starts_off_with_visible_settings() {
        let record = SysRecordBloom::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still glow
        assert_eq!(record.settings, BloomSettings::default());
        assert!(record.settings.intensity > 0.0 && record.settings.radius > 0.0);
        assert!(record.settings.threshold > 0.0);
        assert!(record.settings.knee > 0.0 && record.settings.knee <= 1.0);
    }

    #[test]
    fn bloom_state_lists_every_setting() {
        let mut record = SysRecordBloom::default();
        record.enabled = true;
        record.settings.intensity = 2.5;
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "intensity").as_f64(), Some(2.5));
        assert!(state(&fields, "threshold").is_number());
        assert!(state(&fields, "knee").is_number());
        assert!(state(&fields, "radius").is_number());
    }

    #[test]
    fn bloom_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordBloom::default();
        record.set_state("enabled", "true");
        record.set_state("threshold", "0.5");
        record.set_state("knee", "0.25");
        record.set_state("intensity", "3");
        record.set_state("radius", "4.5");
        assert!(record.enabled);
        assert_eq!(
            record.settings,
            BloomSettings {
                threshold: 0.5,
                knee: 0.25,
                intensity: 3.0,
                radius: 4.5
            }
        );

        record.set_state("intensity", "lots");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings.intensity, 3.0);
    }

    // ---------- anti aliasing record ----------

    #[test]
    fn anti_aliasing_starts_off_with_visible_settings() {
        let record = SysRecordAntiAliasing::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still smooth edges
        assert_eq!(record.settings, AntiAliasingSettings::default());
        assert!(record.settings.edge_threshold > 0.0 && record.settings.edge_threshold < 1.0);
        assert!(record.settings.edge_threshold_min > 0.0 && record.settings.edge_threshold_min < record.settings.edge_threshold);
        assert!(record.settings.subpixel > 0.0 && record.settings.subpixel <= 1.0);
    }

    #[test]
    fn anti_aliasing_state_lists_every_setting() {
        let mut record = SysRecordAntiAliasing::default();
        record.enabled = true;
        record.settings.subpixel = 0.5;
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "subpixel").as_f64(), Some(0.5));
        assert!(state(&fields, "edge_threshold").is_number());
        assert!(state(&fields, "edge_threshold_min").is_number());
    }

    #[test]
    fn anti_aliasing_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordAntiAliasing::default();
        record.set_state("enabled", "true");
        record.set_state("edge_threshold", "0.25");
        record.set_state("edge_threshold_min", "0.0625");
        record.set_state("subpixel", "1");
        assert!(record.enabled);
        assert_eq!(
            record.settings,
            AntiAliasingSettings {
                edge_threshold: 0.25,
                edge_threshold_min: 0.0625,
                subpixel: 1.0
            }
        );

        record.set_state("subpixel", "lots");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings.subpixel, 1.0);
    }

    // ---------- ambient occlusion record ----------

    #[test]
    fn ambient_occlusion_starts_off_with_visible_settings() {
        let record = SysRecordAmbientOcclusion::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still shade creases
        assert_eq!(record.settings, AmbientOcclusionSettings::default());
        assert!(record.settings.radius > 0.0 && record.settings.intensity > 0.0);
        assert!(record.settings.bias >= 0.0 && record.settings.bias < record.settings.radius);
    }

    #[test]
    fn ambient_occlusion_state_lists_every_setting() {
        let mut record = SysRecordAmbientOcclusion::default();
        record.enabled = true;
        record.settings.radius = 1.5;
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "radius").as_f64(), Some(1.5));
        assert!(state(&fields, "intensity").is_number());
        assert!(state(&fields, "bias").is_number());
    }

    #[test]
    fn ambient_occlusion_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordAmbientOcclusion::default();
        record.set_state("enabled", "true");
        record.set_state("radius", "2");
        record.set_state("intensity", "0.5");
        record.set_state("bias", "0.125");
        assert!(record.enabled);
        assert_eq!(record.settings, AmbientOcclusionSettings { radius: 2.0, intensity: 0.5, bias: 0.125 });

        record.set_state("radius", "far");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings.radius, 2.0);
    }

    // ---------- global illumination record ----------

    #[test]
    fn global_illumination_starts_off_with_visible_settings() {
        let record = SysRecordGlobalIllumination::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still bounce light
        assert_eq!(record.settings, GlobalIlluminationSettings::default());
        assert!(record.settings.strength > 0.0 && record.settings.radius > 0.0);
        assert!((4..=32).contains(&record.settings.samples));
    }

    #[test]
    fn global_illumination_state_round_trips_every_setting() {
        let mut record = SysRecordGlobalIllumination::default();
        record.set_state("enabled", "true");
        record.set_state("strength", "0.5");
        record.set_state("radius", "2");
        record.set_state("samples", "24");
        assert!(record.enabled);
        assert_eq!(record.settings, GlobalIlluminationSettings { strength: 0.5, radius: 2.0, samples: 24 });

        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "strength").as_f64(), Some(0.5));
        assert_eq!(state(&fields, "radius").as_f64(), Some(2.0));
        assert_eq!(state(&fields, "samples").as_u64(), Some(24));

        let mut copy = SysRecordGlobalIllumination::default();
        for field in &fields {
            copy.set_state(&field.field_name, &field.data.to_string());
        }
        assert_eq!(copy.enabled, record.enabled);
        assert_eq!(copy.settings, record.settings);
    }

    #[test]
    fn global_illumination_set_state_ignores_bad_values() {
        let mut record = SysRecordGlobalIllumination::default();
        record.set_state("samples", "-3");
        record.set_state("radius", "far");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(!record.enabled);
        assert_eq!(record.settings, GlobalIlluminationSettings::default());
    }

    // ---------- tone mapping record ----------

    #[test]
    fn tone_mapping_starts_off_with_a_filmic_curve() {
        let record = SysRecordToneMapping::default();
        assert!(!record.enabled);
        assert_eq!(record.settings, ToneMappingSettings::default());
        assert_eq!(record.settings.operator, ToneMappingOperator::Aces);
        assert_eq!(record.settings.exposure, 0.0);
    }

    #[test]
    fn tone_mapping_state_lists_every_setting() {
        let record = SysRecordToneMapping {
            enabled: true,
            settings: ToneMappingSettings {
                operator: ToneMappingOperator::Reinhard,
                exposure: -1.5,
            },
        };
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "operator").as_str(), Some("Reinhard"));
        assert_eq!(state(&fields, "exposure").as_f64(), Some(-1.5));
    }

    #[test]
    fn tone_mapping_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordToneMapping::default();
        record.set_state("enabled", "true");
        record.set_state("operator", "reinhard");
        record.set_state("exposure", "1.25");
        assert!(record.enabled);
        assert_eq!(
            record.settings,
            ToneMappingSettings {
                operator: ToneMappingOperator::Reinhard,
                exposure: 1.25
            }
        );
        // the name get_state writes reads back
        record.set_state("operator", "None");
        assert_eq!(record.settings.operator, ToneMappingOperator::None);

        record.set_state("operator", "filmic");
        record.set_state("exposure", "bright");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, ToneMappingSettings { operator: ToneMappingOperator::None, exposure: 1.25 });
    }

    // ---------- color grading record ----------

    #[test]
    fn color_grading_starts_off_and_neutral() {
        let record = SysRecordColorGrading::default();
        assert!(!record.enabled);
        let s = record.settings;
        assert_eq!(s, ColorGradingSettings::default());
        assert_eq!((s.contrast, s.saturation, s.gamma, s.gain), (1.0, 1.0, 1.0, 1.0));
        assert_eq!((s.temperature, s.tint, s.lift), (0.0, 0.0, 0.0));
    }

    #[test]
    fn color_grading_state_lists_every_setting() {
        let record = SysRecordColorGrading {
            enabled: true,
            settings: ColorGradingSettings { saturation: 0.5, ..Default::default() },
        };
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "saturation").as_f64(), Some(0.5));
        for name in ["contrast", "temperature", "tint", "lift", "gamma", "gain"] {
            assert!(state(&fields, name).is_number(), "{name} is missing");
        }
    }

    #[test]
    fn color_grading_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordColorGrading::default();
        for (field, value) in [("enabled", "true"), ("contrast", "1.5"), ("saturation", "0"), ("temperature", "0.5"), ("tint", "-0.25"), ("lift", "0.125"), ("gamma", "2"), ("gain", "0.75")] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let graded = ColorGradingSettings {
            contrast: 1.5,
            saturation: 0.0,
            temperature: 0.5,
            tint: -0.25,
            lift: 0.125,
            gamma: 2.0,
            gain: 0.75,
        };
        assert_eq!(record.settings, graded);

        record.set_state("gamma", "steep");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, graded);
    }

    // ---------- fog record ----------

    #[test]
    fn fog_starts_off_with_the_old_built_in_fog() {
        let record = SysRecordFog::default();
        assert!(!record.enabled);
        // turning it on without touching the settings draws the fog the engine always drew
        assert_eq!(record.settings, FogSettings::default());
        assert_eq!(record.settings.color, Color::new_01(0.7, 0.8, 0.9, 1.0));
        assert_eq!((record.settings.start, record.settings.end), (15.0, 100.0));
    }

    #[test]
    fn fog_state_lists_every_setting() {
        let mut record = SysRecordFog::default();
        record.enabled = true;
        record.settings.color = Color::red();
        record.settings.end = 40.0;
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        // written as hex so it reads back through set_state
        assert_eq!(state(&fields, "color").as_str(), Some("#FF0000FF"));
        assert_eq!(state(&fields, "end").as_f64(), Some(40.0));
        assert!(state(&fields, "start").is_number());
    }

    #[test]
    fn fog_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordFog::default();
        record.set_state("enabled", "true");
        record.set_state("color", "#00FF00");
        record.set_state("start", "2");
        record.set_state("end", "8.5");
        assert!(record.enabled);
        assert_eq!(record.settings, FogSettings { color: Color::green(), start: 2.0, end: 8.5 });

        record.set_state("color", "(0.5, 0.25, 1)");
        assert_eq!(record.settings.color, Color::new_01(0.5, 0.25, 1.0, 1.0));

        record.set_state("color", "foggy");
        record.set_state("end", "far");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings.color, Color::new_01(0.5, 0.25, 1.0, 1.0));
        assert_eq!(record.settings.end, 8.5);
    }

    // ---------- fog scattering record ----------

    #[test]
    fn fog_scattering_starts_off_with_visible_settings() {
        let record = SysRecordFogScattering::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still blur the fog
        let s = record.settings;
        assert_eq!(s, FogScatteringSettings::default());
        assert!(s.intensity > 0.0 && s.radius > 0.0 && s.blur_weight > 0.0);
        assert_eq!(s.tint, Color::white());
        // the cheap choices by default
        assert_eq!(s.resolution, FogScatteringResolution::Quarter);
        assert!(s.fast_upsample);
        // no fade of its own: it follows the fog
        assert!(s.end <= s.start && s.start <= 0.0);
    }

    #[test]
    fn fog_scattering_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordFogScattering::default();
        for (field, value) in [
            ("enabled", "true"),
            ("intensity", "0.5"),
            ("radius", "4"),
            ("blur_weight", "1.5"),
            ("tint", "#FF0000"),
            ("start", "20"),
            ("end", "80"),
            ("resolution", "half"),
            ("fast_upsample", "false"),
        ] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let edited = FogScatteringSettings {
            intensity: 0.5,
            radius: 4.0,
            blur_weight: 1.5,
            tint: Color::red(),
            start: 20.0,
            end: 80.0,
            resolution: FogScatteringResolution::Half,
            fast_upsample: false,
        };
        assert_eq!(record.settings, edited);

        // what get_state writes reads back through set_state
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "tint").as_str(), Some("#FF0000FF"));
        let mut copy = SysRecordFogScattering::default();
        for f in &fields {
            let value = f
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| f.data.to_string());
            copy.set_state(&f.field_name, &value);
        }
        assert!(copy.enabled);
        assert_eq!(copy.settings, edited);

        record.set_state("blur_weight", "mushy");
        record.set_state("tint", "misty");
        record.set_state("resolution", "eighth");
        record.set_state("fast_upsample", "sometimes");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, edited);
    }

    // ---------- sun shafts record ----------

    #[test]
    fn sun_shafts_start_off_with_visible_settings() {
        let record = SysRecordSunShafts::default();
        assert!(!record.enabled);
        // turning them on without touching the settings must still draw shafts
        let s = record.settings;
        assert_eq!(s, SunShaftsSettings::default());
        assert!(s.intensity > 0.0 && s.density > 0.0);
        assert!(s.anisotropy > 0.0 && s.anisotropy < 1.0);
        assert_eq!(s.tint, Color::white());
        // 0 follows the sun's shadow distance, so every sample can be shadowed
        assert_eq!(s.max_distance, 0.0);
        assert!((16..=32).contains(&s.steps));
    }

    #[test]
    fn sun_shafts_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordSunShafts::default();
        for (field, value) in [("enabled", "true"), ("intensity", "1.5"), ("density", "0.05"), ("anisotropy", "0.7"), ("tint", "#FF0000"), ("max_distance", "45"), ("steps", "32")] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let edited = SunShaftsSettings {
            intensity: 1.5,
            density: 0.05,
            anisotropy: 0.7,
            tint: Color::red(),
            max_distance: 45.0,
            steps: 32,
        };
        assert_eq!(record.settings, edited);

        // what get_state writes reads back through set_state
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "tint").as_str(), Some("#FF0000FF"));
        assert_eq!(state(&fields, "steps").as_u64(), Some(32));
        let mut copy = SysRecordSunShafts::default();
        for f in &fields {
            let value = f
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| f.data.to_string());
            copy.set_state(&f.field_name, &value);
        }
        assert!(copy.enabled);
        assert_eq!(copy.settings, edited);

        record.set_state("density", "thick");
        record.set_state("tint", "golden");
        record.set_state("steps", "-3");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, edited);
    }

    // ---------- colour depth record ----------

    #[test]
    fn color_depth_starts_off_with_ps1_like_settings() {
        let record = SysRecordColorDepth::default();
        assert!(!record.enabled);
        // turning it on without touching the settings gives 5 bits per channel with a full dither, one cell per render pixel
        assert_eq!(record.settings, ColorDepthSettings::default());
        assert_eq!(record.settings.levels, 32);
        assert_eq!(record.settings.dither_strength, 1.0);
        assert_eq!(record.settings.dither_scale, 1);
    }

    #[test]
    fn color_depth_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordColorDepth::default();
        for (field, value) in [("enabled", "true"), ("levels", "8"), ("dither_strength", "0.5"), ("dither_scale", "3")] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let edited = ColorDepthSettings { levels: 8, dither_strength: 0.5, dither_scale: 3 };
        assert_eq!(record.settings, edited);

        // what get_state writes reads back through set_state
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "levels").as_u64(), Some(8));
        assert_eq!(state(&fields, "dither_scale").as_u64(), Some(3));
        let mut copy = SysRecordColorDepth::default();
        for f in &fields {
            let value = f
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| f.data.to_string());
            copy.set_state(&f.field_name, &value);
        }
        assert!(copy.enabled);
        assert_eq!(copy.settings, edited);

        record.set_state("levels", "-4");
        record.set_state("dither_strength", "lots");
        record.set_state("dither_scale", "1.5");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, edited);
    }

    // ---------- vignette record ----------

    #[test]
    fn vignette_starts_off_with_visible_settings() {
        let record = SysRecordVignette::default();
        assert!(!record.enabled);
        // turning it on without touching the settings must still darken the corners and leave the middle alone
        let s = record.settings;
        assert_eq!(s, VignetteSettings::default());
        assert!(s.strength > 0.0 && s.strength <= 1.0);
        assert!(s.radius > 0.0 && s.radius < 1.0);
        assert!(s.softness > 0.0);
        assert_eq!(s.color, Color::black());
    }

    #[test]
    fn vignette_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordVignette::default();
        for (field, value) in [("enabled", "true"), ("strength", "0.8"), ("radius", "0.3"), ("softness", "0.25"), ("color", "#FF0000"), ("roundness", "0")] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let edited = VignetteSettings {
            strength: 0.8,
            radius: 0.3,
            softness: 0.25,
            color: Color::red(),
            roundness: 0.0,
        };
        assert_eq!(record.settings, edited);

        // what get_state writes reads back through set_state
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "color").as_str(), Some("#FF0000FF"));
        let mut copy = SysRecordVignette::default();
        for f in &fields {
            let value = f
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| f.data.to_string());
            copy.set_state(&f.field_name, &value);
        }
        assert!(copy.enabled);
        assert_eq!(copy.settings, edited);

        record.set_state("strength", "dark");
        record.set_state("color", "dusk");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, edited);
    }

    // ---------- render size record ----------

    #[test]
    fn render_size_starts_at_full_size() {
        let record = SysRecordRenderSize::default();
        assert_eq!(record.settings, RenderSizeSettings::default());
        assert_eq!(record.settings.scale, 1.0);
        assert_eq!(record.settings.height, 0);
        assert_eq!(record.settings.filter, UpscaleFilter::Nearest);
        for output in [(1280, 720), (1, 1), (333, 77)] {
            assert_eq!(record.settings.size_for(output), output);
        }
    }

    #[test]
    fn render_size_follows_scale_or_fixed_height() {
        let scaled = RenderSizeSettings { scale: 0.25, ..Default::default() };
        assert_eq!(scaled.size_for((1280, 720)), (320, 180));
        // a fixed height wins over the scale, and the width follows the aspect ratio
        let fixed = RenderSizeSettings { scale: 0.5, height: 240, ..Default::default() };
        assert_eq!(fixed.size_for((1280, 720)), (427, 240));
        assert_eq!(fixed.size_for((1920, 1080)), (427, 240));
        assert_eq!(RenderSizeSettings { height: 180, ..Default::default() }.size_for((1920, 1080)), (320, 180));
        // never larger than the output, never empty, and a bad scale draws full size
        assert_eq!(RenderSizeSettings { height: 4000, ..Default::default() }.size_for((640, 360)), (640, 360));
        assert_eq!(RenderSizeSettings { scale: 3.0, ..Default::default() }.size_for((640, 360)), (640, 360));
        assert_eq!(RenderSizeSettings { scale: 0.0, ..Default::default() }.size_for((640, 360)), (1, 1));
        assert_eq!(RenderSizeSettings { scale: f32::NAN, ..Default::default() }.size_for((640, 360)), (640, 360));
        assert_eq!(scaled.size_for((0, 0)), (1, 1));
    }

    #[test]
    fn render_size_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordRenderSize::default();
        for (field, value) in [("scale", "0.5"), ("height", "240"), ("filter", "Linear")] {
            record.set_state(field, value);
        }
        let edited = RenderSizeSettings { scale: 0.5, height: 240, filter: UpscaleFilter::Linear };
        assert_eq!(record.settings, edited);

        let fields = record.get_state();
        assert_eq!(state(&fields, "height").as_u64(), Some(240));
        assert_eq!(state(&fields, "filter").as_str(), Some("Linear"));
        let mut copy = SysRecordRenderSize::default();
        for f in &fields {
            let value = f
                .data
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| f.data.to_string());
            copy.set_state(&f.field_name, &value);
        }
        assert_eq!(copy.settings, edited);

        record.set_state("scale", "tiny");
        record.set_state("height", "-3");
        record.set_state("filter", "bicubic");
        record.set_state("unknown", "1");
        assert_eq!(record.settings, edited);
        record.set_state("filter", " nearest ");
        assert_eq!(record.settings.filter, UpscaleFilter::Nearest);
    }

    // ---------- outline record ----------

    #[test]
    fn outline_starts_off_with_the_old_built_in_outline() {
        let record = SysRecordOutline::default();
        assert!(!record.enabled);
        let s = record.settings;
        assert_eq!(s, OutlineSettings::default());
        assert_eq!((s.threshold, s.color_edge_scale, s.depth_edge_scale, s.depth_threshold), (0.25, 0.25, 25.0, 0.1));
        // the old shader kept 30% of the colour under an edge
        assert!((s.darkness - 0.7).abs() < 1e-6);
    }

    #[test]
    fn outline_state_lists_every_setting() {
        let mut record = SysRecordOutline::default();
        record.enabled = true;
        record.settings.darkness = 1.0;
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "darkness").as_f64(), Some(1.0));
        for name in ["threshold", "color_edge_scale", "depth_edge_scale", "depth_threshold"] {
            assert!(state(&fields, name).is_number(), "{name} is missing");
        }
    }

    #[test]
    fn outline_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordOutline::default();
        for (field, value) in [("enabled", "true"), ("threshold", "0.5"), ("color_edge_scale", "0"), ("depth_edge_scale", "10"), ("depth_threshold", "0.25"), ("darkness", "1")] {
            record.set_state(field, value);
        }
        assert!(record.enabled);
        let edited = OutlineSettings {
            threshold: 0.5,
            color_edge_scale: 0.0,
            depth_edge_scale: 10.0,
            depth_threshold: 0.25,
            darkness: 1.0,
        };
        assert_eq!(record.settings, edited);

        record.set_state("darkness", "pitch");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings, edited);
    }

    // ---------- world curvature record ----------

    #[test]
    fn world_curvature_starts_off_and_bends_nothing() {
        let record = SysRecordWorldCurvature::default();
        assert!(!record.enabled);
        assert_eq!(record.settings, WorldCurvatureSettings::default());
        assert_eq!(record.strengths(), (0.0, 0.0));
    }

    #[test]
    fn world_curvature_strengths_follow_the_settings_while_on() {
        let mut record = SysRecordWorldCurvature::default();
        record.enabled = true;
        record.settings = WorldCurvatureSettings { strength_x: 0.02, strength_z: -0.5 };
        assert_eq!(record.strengths(), (0.02, -0.5));
    }

    #[test]
    fn world_curvature_state_round_trips_and_ignores_bad_values() {
        let mut record = SysRecordWorldCurvature::default();
        record.set_state("enabled", "true");
        record.set_state("strength_x", "0.25");
        record.set_state("strength_z", "0.125");
        assert!(record.enabled);
        assert_eq!(record.settings, WorldCurvatureSettings { strength_x: 0.25, strength_z: 0.125 });
        let fields = record.get_state();
        assert_eq!(state(&fields, "enabled").as_bool(), Some(true));
        assert_eq!(state(&fields, "strength_x").as_f64(), Some(0.25));
        assert_eq!(state(&fields, "strength_z").as_f64(), Some(0.125));

        record.set_state("strength_x", "round");
        record.set_state("enabled", "yes");
        record.set_state("unknown", "1");
        assert!(record.enabled);
        assert_eq!(record.settings.strength_x, 0.25);
    }

    // ---------- wind and vegetation ----------

    #[test]
    fn wind_has_defaults_and_round_trips_its_fields() {
        let mut record = SysRecordWind::default();
        assert_eq!(record.settings, WindSettings::default());
        for (field, value) in [("direction", "120"), ("strength", "0.8"), ("speed", "7"), ("gust_size", "3"), ("gust_strength", "0.25")] {
            record.set_state(field, value);
            assert_eq!(state(&record.get_state(), field).as_f64().unwrap() as f32, value.parse::<f32>().unwrap(), "{field}");
        }
        let before = record.settings;
        for (field, value) in [("strength", "strong"), ("speed", "NaN"), ("nonsense", "1")] {
            record.set_state(field, value);
        }
        assert_eq!(record.settings, before);
    }

    #[test]
    fn a_wind_blows_on_from_where_it_was_when_it_changes() {
        let mut wind = WindSettings {
            direction: 90.0,
            speed: 4.0,
            gust_size: 8.0,
            ..Default::default()
        };
        let mut clock = WindClock::default();
        // it begins when it is first asked, however late that is
        clock.advance(1000.0, &wind);
        assert_eq!(clock.uniform(&wind)[1][..2], [0.0, 0.0]);
        for i in 1..=10 {
            clock.advance(1000.0 + i as f64 * 0.1, &wind);
        }
        // half a gust toward +x in a second
        let [[x, z, strength, swayed], [far, aside, scale, _]] = clock.uniform(&wind);
        assert!((x - 1.0).abs() < 1e-6 && z.abs() < 1e-6 && strength == wind.strength && scale == 0.125);
        assert!((swayed - 1.0).abs() < 1e-4 && (far - 0.5).abs() < 1e-4 && aside.abs() < 1e-4);
        // a faster one goes on from there, and a pause or a clock set back does not move it far
        wind.speed = 40.0;
        assert_eq!(clock.uniform(&wind)[1][0], far);
        clock.advance(900.0, &wind);
        assert_eq!(clock.uniform(&wind)[1][0], far);
        clock.advance(5000.0, &wind);
        assert!(clock.uniform(&wind)[0][3] < 2.0);
        // nonsense is still air
        wind.strength = f32::NAN;
        assert_eq!(clock.uniform(&wind)[0][2], 0.0);
    }

    #[test]
    fn a_vegetation_vertex_keeps_what_is_packed_in_it() {
        let whole = VegetationVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.25, 0.75],
            root: [0.5, -1.5, 2.5],
            lean: 0.37,
            branch: 0.61,
            flutter: 0.043,
            phase: 0.8,
            inner: 0.2,
            layer: 31,
        };
        let read = VegetationVertex::read(&whole.vertex());
        assert_eq!((read.position, read.normal, read.uv, read.root, read.lean, read.layer), (whole.position, whole.normal, whole.uv, whole.root, whole.lean, whole.layer));
        assert!((read.branch - whole.branch).abs() < 2e-4 && (read.flutter - whole.flutter).abs() < 2e-4);
        assert!((read.phase - whole.phase).abs() < 3e-3 && (read.inner - whole.inner).abs() < 3e-3);
        // the ends of every range, all at once
        let full = VegetationVertex {
            lean: 1.0,
            branch: 1.0,
            flutter: 1.0,
            phase: 1.0,
            inner: 1.0,
            layer: 255,
            ..whole
        };
        assert_eq!(VegetationVertex::read(&full.vertex()), full);
        // a mesh with nothing in its colours is still
        assert_eq!(VegetationVertex::read(&VegetationVertex::default().vertex()).sway_reach(), 0.0);
    }

    #[test]
    fn vegetation_settings_have_the_documented_defaults_and_stay_in_range() {
        let settings = VegetationSettings::default();
        assert_eq!([settings.through, settings.wrap, settings.sheen, settings.inner_dark, settings.variation, settings.variation_size, settings.wind], [0.5, 0.4, 0.0, 0.5, 0.0, 6.0, 1.0]);
        let wild = VegetationSettings {
            through: 9.0,
            wrap: -1.0,
            sheen: f32::NAN,
            wind: 5.0,
            variation_size: 0.0,
            ..settings
        };
        let [first, second, third, _] = wild.uniform();
        assert_eq!((first[3], second[0], second[1], third[1]), (1.0, 0.0, 0.0, 2.0));
        assert!(third[0].is_finite());
        assert_eq!(settings.shade_from, 0.0);
        let row = |shade_from: f32| VegetationSettings { shade_from, ..settings }.uniform()[3];
        assert_eq!([row(6.0)[1], row(-1.0)[1], row(f32::NAN)[1]], [6.0, 0.0, 0.0]);
    }

    #[test]
    fn layers_alike_share_a_slot_and_there_are_only_so_many() {
        let mut layers = vec![];
        let of = |x: usize| VegetationSettings { variation_size: x as f32 + 1.0, ..Default::default() };
        let slots: Vec<u8> = (0..40)
            .map(|i| VegetationSettings::slot(&mut layers, of(i / 2)))
            .collect();
        assert_eq!((slots[0], slots[1], slots[39], layers.len()), (0, 0, 19, 20));
        (20..50).for_each(|i| {
            VegetationSettings::slot(&mut layers, of(i));
        });
        assert_eq!(layers.len(), VegetationSettings::MAX_LAYERS);
        assert_eq!(VegetationSettings::uniforms(&layers[..2]).len(), VegetationSettings::MAX_LAYERS);
    }
}
