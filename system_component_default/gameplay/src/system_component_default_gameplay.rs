use crate::{
    gameplay_instance::GameplayInstance,
    static_data::global_components::COMPONENT_REGISTRY,
    static_fns::{register_built_in_facets::register_built_in_component, register_built_in_habits::register_built_in_ecs},
    traits::ui_events::IUIEvent,
};
use curio_core::{AxisCode, ButtonCode, ButtonPressed, EditTarget, EditableField, FieldEdit, Formation, ImpulseCommon, Ledger, Nerve, PluginCommon, PluginState, ProfileSample, Vector3};
use std::vec;

pub struct SystemComponentDefaultGameplay<T, U>
where
    T: ImpulseCommon + 'static,
    U: IUIEvent + 'static,
{
    game_instance: Vec<GameplayInstance<T, U>>,
}

impl<T, U> SystemComponentDefaultGameplay<T, U>
where
    T: ImpulseCommon + 'static,
    U: IUIEvent + 'static,
{
    pub fn new() -> Box<SystemComponentDefaultGameplay<T, U>> {
        // register any built in components to static data

        register_built_in_ecs();
        register_built_in_component();

        // return instance
        Box::new(SystemComponentDefaultGameplay::<T, U> { game_instance: vec![] })
    }
}
// impl<T, U> SystemComponentGameplay for SystemComponentDefaultGameplay<T, U>
// where
//     T: IGameEvent + Display + 'static + Clone,
//     U: IUIEvent + 'static,
// {
//     // fn set_systems(&mut self, _ecs_systems_eventless: Vec<fn() -> Box<dyn ECsystemEventless>>) {}
// }
impl<T, U> PluginCommon for SystemComponentDefaultGameplay<T, U>
where
    T: ImpulseCommon + 'static + Clone,
    U: IUIEvent + 'static,
{
    fn name(&self) -> String {
        "Gameplay".to_owned()
    }
    fn input_button(&mut self, _ledger: &mut Vec<Ledger>, _key_code: ButtonCode, _val: ButtonPressed) {}
    fn input_axis(&mut self, _ledgere: &mut Vec<Ledger>, _axis_code: AxisCode, _val: Vector3) {}
    fn order(&self) -> i32 {
        5000
    }
    fn init(&mut self, _: &mut Vec<Ledger>) {}
    fn set_formation(&mut self, _ledger: &mut Vec<Ledger>, game_mode: &Formation) {
        for _ in &game_mode.seats {
            self.game_instance.push(GameplayInstance::new());
        }
    }
    fn tick(&mut self, ledger: &mut Vec<Ledger>, event_queue: &mut Vec<Nerve>) {
        // iterate over each gamestate
        for i in 0..ledger.len() {
            // get this index values
            let ledger = &mut ledger[i];
            let event_queue = &mut event_queue[i];

            // tick the instance
            self.game_instance[i].tick(ledger, event_queue);
        }
    }
    fn drain_profile(&mut self) -> Vec<ProfileSample> {
        // one seat shows its habits directly; several are split per seat
        if self.game_instance.len() == 1 {
            return self.game_instance[0].drain_profile();
        }
        let mut seats = vec![];
        for i in 0..self.game_instance.len() {
            let mut seat = ProfileSample::new(&format!("seat {}", i), 0.0);
            for child in self.game_instance[i].drain_profile() {
                seat.micros += child.micros;
                seat.add_child(child);
            }
            seats.push(seat);
        }
        seats
    }
    fn peek(&self) -> Vec<curio_core::ComponentState> {
        let reg = COMPONENT_REGISTRY.read().expect("Registry poisoned");
        reg.get_def_state.iter().map(|x| x.1.clone()).collect()
    }
    fn editable_fields(&self, ledger: &Vec<Ledger>, target: &EditTarget) -> Vec<EditableField> {
        self.game_instance
            .iter()
            .zip(ledger)
            .find(|(_, ledger)| ledger.instance_name() == target.instance)
            .map(|(instance, _)| instance.editable_fields(&target.object))
            .unwrap_or_default()
    }
    fn edit_field(&mut self, ledger: &mut Vec<Ledger>, edit: &FieldEdit) -> bool {
        self.game_instance
            .iter_mut()
            .zip(ledger)
            .find(|(_, ledger)| ledger.instance_name() == edit.target.instance)
            .is_some_and(|(instance, _)| instance.edit_field(&edit.target.object, &edit.component, &edit.field, &edit.value))
    }
    fn serializable(&self, ledger: &Vec<Ledger>) -> Vec<(String, PluginState)> {
        let mut result = Vec::new();
        for i in 0..self.game_instance.len() {
            let state = self.game_instance[i].get_state();
            result.push((ledger[i].instance_name(), state));
        }
        result
    }
}
