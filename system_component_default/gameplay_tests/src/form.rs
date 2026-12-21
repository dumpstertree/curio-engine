#[cfg(test)]
mod tests {
    use curio_core::{Composition, CompositionFacet, Vector3};
    use gameplay::built_in::facet::transform::transform3d::Transform3D;
    use gameplay::context_3d::Context3D;
    use gameplay::form::Form;
    use gameplay::form_ref::FormRef;
    use hecs::World;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    fn make_form(name: &str, world: &Rc<RefCell<World>>) -> Form {
        let entity = world.borrow_mut().spawn(());
        FormRef::new(name, world.clone(), entity)
    }

    #[test]
    fn enabled_in_hierachy_is_false_when_ancestor_disabled() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut parent = make_form("parent", &world);
        let child = make_form("child", &world);
        let grandchild = make_form("grandchild", &world);

        FormRef::set_parent(child.clone(), Some(parent.clone()));
        FormRef::set_parent(grandchild.clone(), Some(child.clone()));

        parent.set_enabled(false);

        assert!(!child.enabled_in_hierachy());
        assert!(!grandchild.enabled_in_hierachy());
    }

    #[test]
    fn enabled_in_hierachy_respects_own_flag() {
        let world = Rc::new(RefCell::new(World::new()));
        let parent = make_form("parent", &world);
        let mut child = make_form("child", &world);

        FormRef::set_parent(child.clone(), Some(parent));

        child.set_enabled(false);

        assert!(!child.enabled_in_hierachy());
    }

    #[test]
    fn enabled_in_hierachy_true_when_all_enabled() {
        let world = Rc::new(RefCell::new(World::new()));
        let parent = make_form("parent", &world);
        let child = make_form("child", &world);

        FormRef::set_parent(child.clone(), Some(parent));

        assert!(child.enabled_in_hierachy());
    }

    #[test]
    fn spawner_applies_enabled_and_children() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world);
        let kid = ctx.spawner("kid").spawn();
        let parent = ctx.spawner("p").enabled(false).child(kid.clone()).spawn();

        assert!(!parent.enabled());
        assert!(parent.children() == vec![kid.clone()]);
        assert!(kid.parent() == Some(parent));
    }

    #[test]
    fn spawner_defaults_to_enabled_without_children() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world);
        let form = ctx.spawner("solo").spawn();

        assert!(form.enabled());
        assert!(form.children().is_empty());
    }

    fn transformed_composition() -> Arc<Composition> {
        gameplay::static_fns::register_built_in_facets::register_built_in_component();
        let transform = || CompositionFacet {
            r#type: "Transform3D".to_owned(),
            fields: vec!["position:(5,6,7)".to_owned(), "scale:(2,2,2)".to_owned()],
        };
        let child = Composition {
            enabled: true,
            base: String::new(),
            name: "child".to_owned(),
            components: vec![transform()],
            children: Vec::new(),
        };
        Arc::new(Composition {
            enabled: true,
            base: String::new(),
            name: "root".to_owned(),
            components: vec![transform()],
            children: vec![child],
        })
    }

    fn position_and_scale(form: &Form) -> (Vector3, Vector3) {
        let transform = form.get_facet::<Transform3D>().unwrap();
        (transform.position, transform.scale)
    }

    #[test]
    fn spawner_keeps_the_composition_root_transform() {
        let mut ctx = Context3D::new(Rc::new(RefCell::new(World::new())));
        let root = ctx
            .spawner("root")
            .composition(Some(transformed_composition()))
            .spawn();

        assert_eq!(position_and_scale(&root), (Vector3::new(5.0, 6.0, 7.0), Vector3::new(2.0, 2.0, 2.0)));
        assert_eq!(position_and_scale(&root.children()[0]), (Vector3::new(5.0, 6.0, 7.0), Vector3::new(2.0, 2.0, 2.0)));
    }

    #[test]
    fn spawner_overrides_only_the_set_parts_of_a_composition_root_transform() {
        let mut ctx = Context3D::new(Rc::new(RefCell::new(World::new())));
        let root = ctx
            .spawner("root")
            .composition(Some(transformed_composition()))
            .position(1, 2, 3)
            .spawn();

        assert_eq!(position_and_scale(&root), (Vector3::new(1.0, 2.0, 3.0), Vector3::new(2.0, 2.0, 2.0)));
    }

    #[test]
    fn spawner_without_composition_defaults_to_origin_and_unit_scale() {
        let mut ctx = Context3D::new(Rc::new(RefCell::new(World::new())));
        let form = ctx.spawner("plain").spawn();

        assert_eq!(position_and_scale(&form), (Vector3::zero(), Vector3::one()));
    }

    #[test]
    fn destroy_detaches_child_from_parent() {
        let world = Rc::new(RefCell::new(World::new()));
        let parent = make_form("parent", &world);
        let keep = make_form("keep", &world);
        let gone = make_form("gone", &world);
        FormRef::set_parent(keep.clone(), Some(parent.clone()));
        FormRef::set_parent(gone.clone(), Some(parent.clone()));

        gone.destroy();

        assert!(parent.children() == vec![keep]);
        assert!(gone.parent().is_none());
        assert!(world.borrow().contains(parent.entity()));
        assert!(!world.borrow().contains(gone.entity()));
    }

    #[test]
    fn destroy_despawns_descendants_and_frees_the_hierarchy() {
        let world = Rc::new(RefCell::new(World::new()));
        let parent = make_form("parent", &world);
        let child = make_form("child", &world);
        let grandchild = make_form("grandchild", &world);
        FormRef::set_parent(child.clone(), Some(parent.clone()));
        FormRef::set_parent(grandchild.clone(), Some(child.clone()));
        let weak_child = Rc::downgrade(&child.form_ref());
        let grandchild_entity = grandchild.entity();
        drop(grandchild);

        child.destroy();
        drop(child);

        assert!(parent.children().is_empty());
        assert!(!world.borrow().contains(grandchild_entity));
        assert!(weak_child.upgrade().is_none());
    }

    #[test]
    fn set_parent_keeps_sibling_with_same_name() {
        let world = Rc::new(RefCell::new(World::new()));
        let old = make_form("old", &world);
        let new = make_form("new", &world);
        let a = make_form("twin", &world);
        let b = make_form("twin", &world);
        FormRef::set_parent(a.clone(), Some(old.clone()));
        FormRef::set_parent(b.clone(), Some(old.clone()));

        FormRef::set_parent(a.clone(), Some(new.clone()));

        assert_eq!(old.children().len(), 1);
        assert!(Rc::ptr_eq(&old.children()[0].form_ref(), &b.form_ref()));
        assert_eq!(new.children().len(), 1);
    }
}
