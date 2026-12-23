use std::{
    any::type_name,
    collections::HashMap,
    sync::{LazyLock, RwLock},
};

use curio_core::{ComponentState, Curio, EditableField, Severity};

use crate::{
    form::Form,
    traits::{facet_common::FacetCommon, field_override::FieldOverride},
};

/// Function that creates a boxed untyped value (what register stores)
type AddComponentFn = fn(&mut Form, &Vec<String>) -> bool;
type GetStateFn = fn(&Form) -> Option<ComponentState>;
type EditableFieldsFn = fn(&Form) -> Vec<EditableField>;
/// False when the Form does not have the facet
type SetFieldFn = fn(&Form, &str, &str) -> bool;

pub struct ReceiverRegistry {
    pub add_component: HashMap<String, AddComponentFn>,
    pub get_state: HashMap<String, GetStateFn>,
    pub get_def_state: HashMap<String, ComponentState>,
    pub editable_fields: HashMap<String, EditableFieldsFn>,
    pub set_field: HashMap<String, SetFieldFn>,
}

pub static COMPONENT_REGISTRY: LazyLock<RwLock<ReceiverRegistry>> = LazyLock::new(|| {
    RwLock::new(ReceiverRegistry {
        add_component: HashMap::new(),
        get_state: HashMap::new(),
        get_def_state: HashMap::new(),
        editable_fields: HashMap::new(),
        set_field: HashMap::new(),
    })
});

pub fn register_global_component<T>()
where
    T: Default + Clone + FacetCommon + FieldOverride,
{
    let key = type_name::<T>()
        .split("::")
        .last()
        .filter(|_x| true)
        .unwrap()
        .to_lowercase();
    let mut reg: std::sync::RwLockWriteGuard<'_, ReceiverRegistry> = COMPONENT_REGISTRY.write().expect("Registry poisoned");

    // Curio::log(Severity::Info, &format!("Registered Global Habit: {}", type_name::<T>()));

    let x = ComponentState {
        component_name: key.clone(),
        fields: T::default().get_state(),
    };
    reg.get_def_state.insert(key.clone(), x);
    reg.get_state.insert(key.clone(), |x: &Form| {
        let key = type_name::<T>()
            .split("::")
            .last()
            .filter(|_x| true)
            .unwrap()
            .to_lowercase();
        if let Some(f) = x.get_facet::<T>() {
            return Some(ComponentState { component_name: key, fields: f.get_state() });
        }
        return None;
    });
    reg.editable_fields.insert(key.clone(), |x: &Form| {
        let Some(facet) = x.get_facet::<T>() else { return vec![] };
        let name = type_name::<T>()
            .split("::")
            .last()
            .unwrap_or_default()
            .to_lowercase();
        EditableField::find(
            &name,
            &facet.get_state(),
            |field| facet.options(field),
            |field, value| {
                let mut copy = facet.clone();
                copy.apply(field, value);
                copy.get_state()
            },
        )
    });
    reg.set_field.insert(key.clone(), |x, field, value| {
        let has_facet = x.has_facet::<T>();
        if has_facet {
            x.edit_facet::<T>(|facet| facet.apply(field, value));
        }
        has_facet
    });
    reg.add_component.insert(key, |x, y| {
        if x.has_facet::<T>() {
            x.edit_facet::<T>(|f| {
                for e in y {
                    if let Some((field, value)) = split_field_line::<T>(e) {
                        f.apply(field, value);
                    }
                }
            });
        } else {
            let mut val = T::default();
            for e in y {
                if let Some((field, value)) = split_field_line::<T>(e) {
                    val.apply(field, value);
                }
            }
            // let asset = serde_yaml::from_str::<T>(&serialized);
            // if let Err(e) = asset {
            //     panic!("{}", e);
            // }

            x.clone().add_facet::<T>(val);
        }

        return true;
    });
}
// Splits on the first ':' only, so a value may itself hold colons.
fn split_field_line<T>(line: &str) -> Option<(&str, &str)> {
    let split = line.split_once(':');
    if split.is_none() {
        Curio::log(Severity::Warning, &format!("Skipped field line '{}' on {}: expected 'field:value'", line, type_name::<T>()));
    }
    split
}
pub fn get_global_ecs_instances(name: &str) -> Option<AddComponentFn>
where {
    let reg = COMPONENT_REGISTRY.read().expect("Registry poisoned");
    let val = reg.add_component.get(&name.to_lowercase());

    let Some(val) = val else {
        Curio::log(Severity::Error, &format!("Unknown Habit with name '{}'", name));
        return None;
    };
    // take any for testing
    return Some(*val);
}
