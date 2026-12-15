#[cfg(test)]
mod tests {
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
}
