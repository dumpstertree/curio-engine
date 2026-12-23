#[cfg(test)]
mod tests {
    use camera::Camera;
    use curio_core::{Color, CurioNetwork, CurioNetworkParticipant, Ledger, NetworkModes, ObjectState, Vector3};
    use ext_rendering::{SysRecordFog, SysRecordToneMapping};
    use gameplay::context_3d::Context3D;
    use gameplay::form::Form;
    use gameplay::static_data::global_components::COMPONENT_REGISTRY;
    use hecs::World;
    use lighting::{Light, SysRecordSun};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn ledger() -> Ledger {
        Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalPeer)], 0))
    }

    fn record(ledger: &Ledger, name: &str) -> ObjectState {
        let (_, state) = ledger.serializable();
        state
            .objects
            .into_iter()
            .find(|x| x.object_name == name)
            .unwrap_or_else(|| panic!("no record {name}"))
    }

    fn fields(ledger: &Ledger, name: &str) -> Vec<String> {
        ledger
            .editable_fields(&record(ledger, name).id)
            .unwrap()
            .into_iter()
            .map(|x| x.field)
            .collect()
    }

    #[test]
    fn a_records_fields_can_be_found_and_set() {
        let mut ledger = ledger();
        assert_eq!(fields(&ledger, "Fog"), ["enabled", "color", "start", "end"]);
        let fog = record(&ledger, "Fog").id;
        for (field, value) in [("enabled", "true"), ("color", "#ff0000ff"), ("end", "12.5")] {
            assert!(ledger.edit_field(&fog, field, value));
        }
        let fog = ledger.read::<SysRecordFog>();
        assert!(fog.enabled, "a read after the edit sees it");
        assert_eq!((fog.settings.color, fog.settings.end), (Color::red(), 12.5));
    }

    #[test]
    fn the_sun_takes_edits_but_never_loses_its_direction() {
        let mut ledger = ledger();
        ledger.write::<SysRecordSun>(|sun| sun.direction = Vector3::down());
        assert_eq!(fields(&ledger, "Sun"), ["cast_shadows", "direction", "color", "shadow_distance"]);
        let sun = record(&ledger, "Sun").id;
        ledger.edit_field(&sun, "direction", "(0, 0, 0)");
        assert_eq!(ledger.read::<SysRecordSun>().direction, Vector3::down());
        ledger.edit_field(&sun, "direction", "(1, -1, 0.5)");
        assert_eq!(ledger.read::<SysRecordSun>().direction, Vector3::new(1.0, -1.0, 0.5));
    }

    #[test]
    fn every_choice_offered_is_one_the_setter_takes() {
        let mut ledger = ledger();
        let id = record(&ledger, "ToneMapping").id;
        let operator = ledger
            .editable_fields(&id)
            .unwrap()
            .into_iter()
            .find(|x| x.field == "operator")
            .unwrap();
        assert_eq!(operator.options.len(), 3);
        for option in &operator.options {
            ledger.edit_field(&id, "operator", option);
            assert_eq!(format!("{:?}", ledger.read::<SysRecordToneMapping>().settings.operator), *option);
        }
    }

    #[test]
    fn records_that_ignore_edits_and_ids_that_mean_nothing_are_left_alone() {
        let mut ledger = ledger();
        assert!(fields(&ledger, "Input").is_empty());
        assert!(fields(&ledger, "Rendering").is_empty());
        for id in ["record:9999", "record:x", "form:0", ""] {
            assert!(ledger.editable_fields(id).is_none(), "{id}");
            assert!(!ledger.edit_field(id, "enabled", "true"), "{id}");
        }
    }

    // ── Forms ───────────────────────────────────────────────────────────────

    fn lamp() -> Form {
        Context3D::new(Rc::new(RefCell::new(World::new())))
            .spawner("lamp")
            .position(1.0, 2.0, 3.0)
            .facet(Light::builder().build())
            .spawn()
    }

    fn set(form: &Form, component: &str, field: &str, value: &str) -> bool {
        let set = COMPONENT_REGISTRY.read().unwrap().set_field[component];
        set(form, field, value)
    }

    #[test]
    fn a_facets_fields_can_be_found_and_set() {
        // the gameplay plugin does this when a game starts
        gameplay::static_fns::register_built_in_facets::register_built_in_component();
        let lamp = lamp();
        let found = COMPONENT_REGISTRY.read().unwrap().editable_fields["light"](&lamp);
        let names: Vec<&str> = found.iter().map(|x| x.field.as_str()).collect();
        assert_eq!(names, ["type", "direction", "color", "radius", "falloff", "intensity", "cast_shadows"]);

        assert!(set(&lamp, "light", "radius", "8.5"));
        assert!(set(&lamp, "light", "type", "point"));
        assert_eq!(lamp.get_facet::<Light>().unwrap().radius, 8.5);
        assert!(set(&lamp, "transform3d", "position", "(4, 5, 6)"));
        assert_eq!(lamp.transform_position().unwrap(), Vector3::new(4.0, 5.0, 6.0));
    }

    #[test]
    fn an_edit_never_adds_a_facet_the_object_does_not_have() {
        let lamp = lamp();
        // registered by using it, as a game does
        let _ = Camera::builder();
        assert!(COMPONENT_REGISTRY.read().unwrap().editable_fields["camera"](&lamp).is_empty());
        assert!(!set(&lamp, "camera", "fov", "40"));
        assert!(!lamp.has_facet::<Camera>());
    }

    #[test]
    fn an_object_keeps_its_id() {
        let lamp = lamp();
        let before = lamp.get_state().id;
        let other = self::lamp();
        other.set_parent(None);
        assert_eq!(lamp.get_state().id, before);
        assert_ne!(other.get_state().id, before);
    }
}
