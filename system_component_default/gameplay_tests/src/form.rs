#[cfg(test)]
mod tests {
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
}
