#[cfg(test)]
mod tests {
    use curio_core::{AssetCommon, Color, FieldState, RecordOverride};
    use ext_rendering::data::material::ShaderDesc;
    use ext_rendering::data::mesh::Vertex;
    use ext_rendering::MaterialShader;
    use ext_rendering::{
        AmbientOcclusionSettings, AntiAliasingSettings, BloomSettings, ColorGradingSettings, FogSettings, OutlineSettings, SysRecordAmbientOcclusion, SysRecordAntiAliasing, SysRecordBloom, SysRecordColorGrading, SysRecordFog, SysRecordOutline, SysRecordRendering, SysRecordToneMapping,
        SysRecordWorldCurvature, ToneMappingOperator, ToneMappingSettings, WorldCurvatureSettings,
    };
    use ext_rendering::{PaintVertex, PaintVolumes, PainterlySettings, RenderScaleSettings, SysRecordPainterly, SysRecordRenderScale};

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
        assert_eq!(MaterialShader::from_path("shader_module_painterly"), MaterialShader::Painterly);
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
        assert!(record.settings.threshold > 0.0 && record.settings.threshold < 1.0);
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
        assert!(state(&fields, "radius").is_number());
    }

    #[test]
    fn bloom_set_state_edits_fields_and_ignores_bad_values() {
        let mut record = SysRecordBloom::default();
        record.set_state("enabled", "true");
        record.set_state("threshold", "0.5");
        record.set_state("intensity", "3");
        record.set_state("radius", "2.25");
        assert!(record.enabled);
        assert_eq!(record.settings, BloomSettings { threshold: 0.5, intensity: 3.0, radius: 2.25 });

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

    // ---------- painterly stroke data ----------

    fn vertex(p: [f32; 3], n: [f32; 3], uv0: [f32; 2], uv1: [f32; 2]) -> Vertex {
        Vertex::new(p, n, [1.0; 4], uv0, uv1)
    }

    // a flat quad in the xz plane facing +y, `size` across, with UV2 laid out by `uv2`
    fn quad(origin: [f32; 3], size: f32, uv2: impl Fn(f32, f32) -> [f32; 2]) -> Vec<Vertex> {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .iter()
            .map(|&(x, z)| vertex([origin[0] + x * size, origin[1], origin[2] + z * size], [0.0, 1.0, 0.0], [x, z], uv2(x, z)))
            .collect()
    }
    const QUAD: [u32; 6] = [0, 2, 1, 0, 3, 2];

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.0e-3
    }

    #[test]
    fn paint_direction_follows_uv2_u() {
        // U grows along z, so the stroke's long axis is z
        let vertices = quad([0.0; 3], 1.0, |x, z| [z, x]);
        let paint = PaintVertex::bake(&vertices, &QUAD);
        for p in &paint {
            assert!(close(p.direction[2].abs(), 1.0), "direction {:?} should run along z", p.direction);
            assert!(close(p.stretch[0], 1.0) && close(p.stretch[1], 1.0), "a uniform layout has unit stretch, got {:?}", p.stretch);
        }
    }

    #[test]
    fn paint_without_uv2_falls_back_to_a_random_direction() {
        let vertices = quad([0.0; 3], 1.0, |_, _| [0.0, 0.0]);
        let paint = PaintVertex::bake(&vertices, &QUAD);
        assert!(paint
            .iter()
            .all(|p| p.direction == [0.0; 3] && p.stretch == [1.0, 1.0]));
    }

    #[test]
    fn paint_stretch_is_relative_to_the_mesh_mean() {
        // two separate quads: the second packs twice as much U into the same surface
        let mut vertices = quad([0.0; 3], 1.0, |x, z| [x, z]);
        vertices.extend(quad([5.0, 0.0, 0.0], 1.0, |x, z| [x * 2.0, z]));
        let indices: Vec<u32> = QUAD
            .iter()
            .chain(QUAD.iter().map(|i| i + 4).collect::<Vec<_>>().iter())
            .copied()
            .collect();
        let paint = PaintVertex::bake(&vertices, &indices);
        let (a, b) = (paint[0].stretch[0], paint[4].stretch[0]);
        assert!(close(b / a, 2.0), "U stretch ratio should be 2, got {} / {}", b, a);
        assert!(close(a * b, 1.0), "the geometric mean should be 1, got {} and {}", a, b);
        assert!(close(paint[0].stretch[1], 1.0) && close(paint[4].stretch[1], 1.0));
    }

    #[test]
    fn paint_smoothing_treats_a_flipped_direction_as_the_same_line() {
        // two quads meeting along x = 1, the second with U running the other way: averaging must not cancel to zero
        let mut vertices = quad([0.0; 3], 1.0, |x, z| [x, z]);
        vertices.extend(quad([1.0, 0.0, 0.0], 1.0, |x, z| [1.0 - x, z]));
        let indices: Vec<u32> = QUAD
            .iter()
            .chain(QUAD.iter().map(|i| i + 4).collect::<Vec<_>>().iter())
            .copied()
            .collect();
        let paint = PaintVertex::bake(&vertices, &indices);
        for p in &paint {
            assert!(close(p.direction[0].abs(), 1.0), "direction {:?} should stay along x", p.direction);
        }
    }

    #[test]
    fn paint_smoothing_blends_directions_across_a_seam() {
        // a strip of two quads whose U directions differ by 90 degrees: the shared edge takes a direction between them
        let mut vertices = quad([0.0; 3], 1.0, |x, z| [x, z]);
        vertices.extend(quad([1.0, 0.0, 0.0], 1.0, |x, z| [z, x]));
        let indices: Vec<u32> = QUAD
            .iter()
            .chain(QUAD.iter().map(|i| i + 4).collect::<Vec<_>>().iter())
            .copied()
            .collect();
        let paint = PaintVertex::bake(&vertices, &indices);
        // vertex 1 sits on the seam in the first quad, vertex 4 is the same point in the second
        assert_eq!(paint[1].direction, paint[4].direction, "welded vertices share one direction");
        let d = paint[1].direction;
        assert!(d[0].abs() > 0.2 && d[2].abs() > 0.2, "the seam direction {:?} should lie between x and z", d);
    }

    fn cube() -> (Vec<Vertex>, Vec<u32>) {
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for (f, (n, u, v)) in faces.iter().enumerate() {
            let base = vertices.len() as u32;
            for (a, b) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let p = [0, 1, 2].map(|i| n[i] * 0.5 + u[i] * a + v[i] * b);
                // each face gets its own palette column, so the picked UV says which face a cell belongs to
                vertices.push(vertex(p, *n, [f as f32 / 6.0, 0.5], [0.0, 0.0]));
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        (vertices, indices)
    }

    #[test]
    fn paint_volumes_hold_the_face_normal_and_palette_uv_near_each_face() {
        let (vertices, indices) = cube();
        let volumes = PaintVolumes::bake(&vertices, &indices, PaintVolumes::RESOLUTION);
        assert_eq!(volumes.normals.len(), 32 * 32 * 32);
        let n = volumes.normal_at([0.5, 0.1, -0.2]);
        assert!(n[0] > 0.99, "a cell on the +x face should face +x, got {:?}", n);
        assert_eq!(volumes.uv_at([0.5, 0.1, -0.2]), [0.0, 0.5]);
        let n = volumes.normal_at([0.1, -0.5, 0.2]);
        assert!(n[1] < -0.99, "a cell on the -y face should face -y, got {:?}", n);
        assert!(close(volumes.uv_at([0.1, -0.5, 0.2])[0], 3.0 / 6.0));
    }

    #[test]
    fn paint_volumes_bevel_the_normal_on_an_edge() {
        let (vertices, indices) = cube();
        let volumes = PaintVolumes::bake(&vertices, &indices, PaintVolumes::RESOLUTION);
        let n = volumes.normal_at([0.5, 0.5, 0.0]);
        assert!(n[0] > 0.3 && n[1] > 0.3, "the +x/+y edge should average both faces, got {:?}", n);
    }

    #[test]
    fn paint_volumes_fill_every_cell_and_never_blend_palette_uvs() {
        let (vertices, indices) = cube();
        let volumes = PaintVolumes::bake(&vertices, &indices, 8);
        assert!(
            volumes
                .normals
                .iter()
                .all(|n| (n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1.0e-3),
            "every cell, inside too, has a unit normal"
        );
        let columns: Vec<f32> = (0..6).map(|f| f as f32 / 6.0).collect();
        assert!(
            volumes
                .uvs
                .iter()
                .all(|uv| columns.iter().any(|&c| close(uv[0], c))),
            "every picked UV is one face's own palette column"
        );
    }

    #[test]
    fn paint_volumes_cover_a_flat_plane() {
        let vertices = quad([-1.0, 0.0, -1.0], 2.0, |_, _| [0.0, 0.0]);
        let volumes = PaintVolumes::bake(&vertices, &QUAD, PaintVolumes::RESOLUTION);
        assert!(volumes.bounds_size.iter().all(|&s| s > 0.0), "a flat mesh still gets a grid, got {:?}", volumes.bounds_size);
        let n = volumes.normal_at([0.3, 0.0, 0.4]);
        assert!(n[1] > 0.99, "the plane faces +y, got {:?}", n);
    }

    #[test]
    fn paint_bake_handles_an_empty_mesh() {
        assert!(PaintVertex::bake(&[], &[]).is_empty());
        let volumes = PaintVolumes::bake(&[], &[], 4);
        assert_eq!(volumes.normals.len(), 64);
        assert!(volumes.normals.iter().all(|n| *n == [0.0, 1.0, 0.0]));
    }

    // ---------- painterly and render scale records ----------

    #[test]
    fn painterly_defaults_are_the_settings_export() {
        let s = SysRecordPainterly::default().settings;
        assert_eq!(s, PainterlySettings::default());
        assert_eq!((s.stroke_density, s.stroke_variance, s.direction_offset, s.stretch_amount), (1.55, 0.73, 0.4, 0.49));
        assert_eq!((s.facet_amount, s.color_smear, s.color_shift, s.light_wrap, s.per_stroke_light), (1.0, 1.0, 0.42, 0.57, 0.5));
    }

    #[test]
    fn painterly_state_lists_and_edits_every_setting() {
        let mut record = SysRecordPainterly::default();
        let fields = record.get_state();
        for name in [
            "stroke_density",
            "stroke_variance",
            "direction_offset",
            "direction_rotation",
            "stretch_amount",
            "facet_amount",
            "color_smear",
            "color_shift",
            "light_wrap",
            "per_stroke_light",
            "shadow_tint",
            "light_tint",
        ] {
            state(&fields, name);
        }
        record.set_state("stroke_density", "3.0");
        record.set_state("per_stroke_light", "not a number");
        record.set_state("light_tint", "#ff0000");
        assert_eq!(record.settings.stroke_density, 3.0);
        assert_eq!(record.settings.per_stroke_light, 0.5);
        assert_eq!(record.settings.light_tint, Color::new_hex("#ff0000"));
    }

    #[test]
    fn render_scale_starts_at_full_resolution_and_clamps() {
        let mut record = SysRecordRenderScale::default();
        assert_eq!(record.settings.clamped(), 1.0);
        record.set_state("scale", "0.75");
        assert_eq!(*state(&record.get_state(), "scale"), serde_json::json!(0.75));
        assert_eq!(record.settings.clamped(), 0.75);
        assert_eq!(RenderScaleSettings { scale: 0.0 }.clamped(), RenderScaleSettings::MIN);
        assert_eq!(RenderScaleSettings { scale: 3.0 }.clamped(), 1.0);
        assert_eq!(RenderScaleSettings { scale: f32::NAN }.clamped(), 1.0);
    }
}
