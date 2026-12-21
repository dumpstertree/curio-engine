use crate::{form::Form, form_guid::FormGuid, traits::facet_common::FacetCommon};
use hecs::{Entity, Query, World};
use std::{any::type_name, cell::RefCell, hash::Hash, rc::Rc};

/// Representation of an object in the world
pub struct FormRef {
    world: Rc<RefCell<World>>,
    entity: Entity,
    name: String,
    children: Vec<Form>,
    parent: Vec<Form>,
    instance_id: FormGuid,
    enabled: bool,
}
impl FormRef {
    /// Createa a new form. This should only be called by a context
    pub fn new(name: &str, world: Rc<RefCell<World>>, entity: Entity) -> Form {
        Form::new(Rc::new(RefCell::new(FormRef {
            world,
            entity,
            name: name.to_string(),
            children: vec![],
            parent: vec![],
            instance_id: FormGuid::new(),
            enabled: true,
        })))
    }

    pub fn id(&self) -> FormGuid {
        self.instance_id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub fn enabled_in_hierachy(&self) -> bool {
        if !self.enabled {
            return false;
        }
        let mut current = self.parent();
        let mut depth = 0;
        while let Some(form) = current {
            if depth >= 1024 {
                return false;
            }
            depth += 1;
            let parent_ref = form.form_ref();
            let parent = parent_ref.borrow();
            if !parent.enabled {
                return false;
            }
            current = parent.parent();
        }
        true
    }
    pub fn children(&self) -> Vec<Form> {
        self.children.clone()
    }
    pub fn parent(&self) -> Option<Form> {
        self.parent.get(0).cloned()
    }
    /// Get the HECS entity. This will eventually be made deprecated
    pub fn entity(&self) -> Entity {
        self.entity
    }
    /// Set the parent - reparenting is currently shaky at best
    pub fn set_parent(child_form: Form, parent_form: Option<Form>) {
        // if we already have a parent remove from old parent's children
        if let Some(old_parent) = child_form.parent() {
            // get the old parent ref
            let old_parent_ref = old_parent.form_ref();
            // borrow mut
            let mut borrow = old_parent_ref.borrow_mut();
            // remove this as child
            // match by pointer: instance ids can collide and would drop a sibling
            borrow
                .children
                .retain(|child| !Rc::ptr_eq(&child.form_ref(), &child_form.form_ref()));
        }
        // if we were given a new parent set it
        if let Some(parent_form) = parent_form {
            // add as child to parent
            parent_form
                .form_ref()
                .borrow_mut()
                .children
                .push(child_form.clone());
            // add as parent to child
            child_form.form_ref().borrow_mut().parent = vec![parent_form];
        } else {
            // add as parents as empty
            child_form.form_ref().borrow_mut().parent = vec![];
        }
    }

    /// Add a component T using its default value.
    pub fn add_facet_default<T>(form: &Form)
    where
        T: FacetCommon + Default,
    {
        Self::add_facet(form, T::default());
    }

    /// Add a specific component instance.
    pub fn add_facet<T>(form: &Form, value: T)
    where
        T: FacetCommon,
    {
        let mut value = value;
        value.set_ownership(form.clone());
        let form_ref = form.form_ref();
        let form_ref_borrow = form_ref.borrow();
        form_ref_borrow
            .world
            .borrow_mut()
            .insert_one(form_ref_borrow.entity, value)
            .expect("Failed to insert component");
    }

    pub fn try_edit_facet_group<T>(&self, f: impl for<'a> FnOnce(<T::Query<'a> as Query>::Item<'a>))
    where
        T: MutQuery,
    {
        let mut world = self.world.borrow_mut();

        let Ok(item) = world.query_one_mut::<T::Query<'_>>(self.entity) else {
            return;
        };

        f(item);
    }
    pub fn edit_facet_group<T>(&self, f: impl for<'a> FnOnce(<T::Query<'a> as Query>::Item<'a>))
    where
        T: MutQuery,
    {
        let mut world = self.world.borrow_mut();

        let item = world
            .query_one_mut::<T::Query<'_>>(self.entity)
            .unwrap_or_else(|_| panic!("Form '{}' does not contain required facet group", self.name));

        f(item);
    }
    /// Modify a component in-place.
    pub fn edit_facet<T: FacetCommon + 'static>(&self, edit_fn: impl FnOnce(&mut T)) {
        let world = self.world.borrow_mut();
        let mut borrow = world
            .get::<&mut T>(self.entity)
            .unwrap_or_else(|_| panic!("Form '{}' does not contain Facet {}", self.name, type_name::<T>(),));
        edit_fn(&mut *borrow);
    }
    /// Modify a component in-place.
    pub fn try_edit_facet<T: FacetCommon + 'static>(&self, edit_fn: impl FnOnce(&mut T)) {
        let world = self.world.borrow_mut();
        let borrow = world.get::<&mut T>(self.entity);
        if let Ok(mut borrow) = borrow {
            edit_fn(&mut *borrow);
        }
    }

    /// Get a cloned component value (Unity style).
    pub fn get_facet<T: FacetCommon + Clone + 'static>(&self) -> Option<T> {
        let cloned = {
            let world = self.world.borrow();
            let borrow = world.get::<&T>(self.entity).ok()?;
            let cloned = (*borrow).clone();
            drop(borrow);
            cloned
        }; // borrow ends here

        Some(cloned)
    }

    /// Returns true if the object contains component T.
    pub fn has_facet<T: FacetCommon + 'static>(&self) -> bool {
        self.world.borrow().get::<&T>(self.entity).is_ok()
    }

    /// Destroy this form and its children, detaching it from its parent so no walk reaches a dead form
    pub fn destroy(form: &Form) {
        if let Some(parent) = form.parent() {
            parent
                .form_ref()
                .borrow_mut()
                .children
                .retain(|child| !Rc::ptr_eq(&child.form_ref(), &form.form_ref()));
        }
        Self::destroy_detached(form);
    }
    // clearing the edges also breaks the parent/child Rc cycle so the hierarchy can be freed
    fn destroy_detached(form: &Form) {
        let form_ref = form.form_ref();
        let (children, world, entity) = {
            let mut borrow = form_ref.borrow_mut();
            borrow.parent.clear();
            (std::mem::take(&mut borrow.children), borrow.world.clone(), borrow.entity)
        };
        let _ = world.borrow_mut().despawn(entity);
        for child in &children {
            Self::destroy_detached(child);
        }
    }
}
impl Eq for FormRef {}
impl PartialEq for FormRef {
    fn eq(&self, other: &Self) -> bool {
        // currently doesnt check world
        self.entity == other.entity && self.name == other.name
    }
}
impl Hash for FormRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.entity.hash(state);
        self.name.hash(state);
    }
}

pub trait MutQuery {
    type Query<'a>: Query
    where
        Self: 'a;
}

macro_rules! impl_mut_query {
    ($($T:ident),+) => {
        impl<$($T: hecs::Component),+> MutQuery for ($($T,)+) {
            type Query<'a> = ($(&'a mut $T,)+);
        }
    };
}
impl_mut_query!(A);
impl_mut_query!(A, B);
impl_mut_query!(A, B, C);
impl_mut_query!(A, B, C, D);
impl_mut_query!(A, B, C, D, E);
