#[cfg(test)]
mod tests {
    use gameplay::context_3d::Context3D;
    use gameplay::form::Form;
    use gameplay::form_ref::FormRef;
    use hecs::World;
    use std::cell::RefCell;
    use std::rc::Rc;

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
}
