#[cfg(test)]
mod tests {
    use curio_core::{AssetCommon, FieldState, RecordOverride};
    use ext_rendering::data::material::ShaderDesc;
    use ext_rendering::{AmbientOcclusionSettings, BloomSettings, SysRecordAmbientOcclusion, SysRecordBloom, SysRecordRendering};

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
}
