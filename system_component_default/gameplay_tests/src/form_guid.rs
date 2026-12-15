#[cfg(test)]
mod tests {
    use curio_core::FieldState;
    use gameplay::context_3d::Context3D;
    use gameplay::form_guid::FormGuid;
    use hecs::World;
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::rc::Rc;

    #[test]
    fn many_forms_never_share_an_instance_id() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world);
        // the old 10..9999 range collided almost surely by about 600 forms
        let ids: HashSet<FormGuid> = (0..5000)
            .map(|_| ctx.spawner("leaf").spawn().instance_id())
            .collect();
        assert_eq!(ids.len(), 5000);
    }

    #[test]
    fn a_form_keeps_its_instance_id() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world);
        let form = ctx.spawner("leaf").spawn();
        assert_eq!(form.instance_id(), form.instance_id());
    }

    #[test]
    fn a_fixed_guid_round_trips_and_prints_as_hex() {
        let guid = FormGuid::from_u128(0xab);
        assert_eq!(guid.as_u128(), 0xab);
        assert_eq!(guid.to_string(), "000000000000000000000000000000ab");
    }

    #[test]
    fn a_guid_above_u64_max_becomes_a_field_state() {
        let guid = FormGuid::from_u128(u128::MAX - 7);
        let field = FieldState::new("x", guid);
        assert_eq!(field.data, serde_json::json!("fffffffffffffffffffffffffffffff8"));
    }

    #[test]
    fn a_guid_above_u64_max_round_trips_through_json() {
        let guid = FormGuid::from_u128(0x0123_4567_89ab_cdef_fedc_ba98_7654_3210);
        let text = serde_json::to_string(&guid).unwrap();
        assert_eq!(text, "\"0123456789abcdeffedcba9876543210\"");
        assert_eq!(serde_json::from_str::<FormGuid>(&text).unwrap(), guid);
    }

    #[test]
    fn a_random_guid_round_trips_through_a_json_value() {
        let guid = FormGuid::new();
        let value = serde_json::to_value(guid).unwrap();
        assert_eq!(serde_json::from_value::<FormGuid>(value).unwrap(), guid);
    }

    #[test]
    fn a_guid_that_is_not_hex_does_not_deserialize() {
        assert!(serde_json::from_str::<FormGuid>("\"not a guid\"").is_err());
        assert!(serde_json::from_str::<FormGuid>("12").is_err());
    }
}
