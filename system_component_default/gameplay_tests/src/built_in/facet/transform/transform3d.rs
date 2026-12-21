#[cfg(test)]
mod tests {
    use curio_core::Vector3;
    use gameplay::built_in::facet::transform::transform3d::{update_transform3d, Transform3D};
    use gameplay::context_3d::Context3D;
    use gameplay::form::Form;
    use gameplay::form_ref::FormRef;
    use hecs::World;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn plain_form(name: &str, world: &Rc<RefCell<World>>) -> Form {
        let entity = world.borrow_mut().spawn(());
        FormRef::new(name, world.clone(), entity)
    }

    fn ws_position(form: &Form) -> Vector3 {
        form.get_facet::<Transform3D>()
            .unwrap()
            .ws_matrix
            .extract_position()
    }

    fn assert_near(a: Vector3, b: Vector3) {
        assert!((a - b).magnitude() < 0.0001, "{:?} != {:?}", (a.x, a.y, a.z), (b.x, b.y, b.z));
    }

    #[test]
    fn default_ws_matrix_is_identity() {
        let m = Transform3D::default().ws_matrix;
        for i in 0..4 {
            for j in 0..4 {
                assert_eq!(m.model[i][j], if i == j { 1.0 } else { 0.0 });
            }
        }
    }

    #[test]
    fn child_of_plain_parent_gets_world_matrix() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world.clone());
        let parent = plain_form("parent", &world);
        let kid = ctx.spawner("kid").position(1.0, 2.0, 3.0).spawn();
        FormRef::set_parent(kid.clone(), Some(parent));

        update_transform3d(&mut ctx);

        assert_near(ws_position(&kid), Vector3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn transformed_grandparent_reaches_through_plain_parent() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world.clone());
        let root = ctx.spawner("root").position(10.0, 0.0, 0.0).spawn();
        let middle = plain_form("middle", &world);
        let kid = ctx.spawner("kid").position(1.0, 2.0, 3.0).spawn();
        FormRef::set_parent(middle.clone(), Some(root.clone()));
        FormRef::set_parent(kid.clone(), Some(middle.clone()));

        update_transform3d(&mut ctx);

        assert_near(ws_position(&root), Vector3::new(10.0, 0.0, 0.0));
        assert_near(ws_position(&kid), Vector3::new(11.0, 2.0, 3.0));
        assert!(!middle.has_facet::<Transform3D>());
    }

    #[test]
    fn plain_root_with_nested_transforms_composes() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world.clone());
        let top = plain_form("top", &world);
        let a = ctx.spawner("a").position(0.0, 5.0, 0.0).spawn();
        let b = ctx.spawner("b").position(0.0, 0.0, 7.0).spawn();
        FormRef::set_parent(a.clone(), Some(top));
        FormRef::set_parent(b.clone(), Some(a.clone()));

        update_transform3d(&mut ctx);

        assert_near(ws_position(&a), Vector3::new(0.0, 5.0, 0.0));
        assert_near(ws_position(&b), Vector3::new(0.0, 5.0, 7.0));
    }

    #[test]
    fn destroyed_child_does_not_break_the_next_walk() {
        let world = Rc::new(RefCell::new(World::new()));
        let mut ctx = Context3D::new(world.clone());
        let root = ctx.spawner("root").position(1.0, 0.0, 0.0).spawn();
        let gone = ctx.spawner("gone").position(0.0, 1.0, 0.0).spawn();
        let keep = ctx.spawner("keep").position(0.0, 0.0, 1.0).spawn();
        FormRef::set_parent(gone.clone(), Some(root.clone()));
        FormRef::set_parent(keep.clone(), Some(root.clone()));
        update_transform3d(&mut ctx);

        gone.destroy();
        update_transform3d(&mut ctx);

        assert_near(ws_position(&keep), Vector3::new(1.0, 0.0, 1.0));
        assert!(root.children() == vec![keep]);
    }
}
