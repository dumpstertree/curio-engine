use curio_core::{EditableField, ImpulseCommon, Ledger, Nerve, PluginState, ProfileSample};
use hecs::World;
use std::{cell::RefCell, collections::HashMap, marker::PhantomData, rc::Rc, time::Instant, vec};

use crate::{
    built_in::{facet::transform::transform3d::Transform3D, impulse::ui_events::UIEvents},
    context_2d::Context2D,
    context_3d::Context3D,
    form::Form,
    static_data::global_components::COMPONENT_REGISTRY,
    static_data::{global_ecs::get_global_ecs_instances, global_event_recievers::get_global_event_receivers},
    traits::{facet_common::FacetCommon, habit::Habit, impulse::Impulse, ui_events::IUIEvent, ui_panel::UIPanel},
    traits_internal::world_context_common::ContextCommon,
};

pub struct GameplayInstance<T, U>
where
    T: ImpulseCommon + 'static,
    U: IUIEvent + Clone + 'static,
{
    phantom_u: PhantomData<U>,
    has_been_init: bool,
    context_32: Context3D,
    context_2d: Context2D,
    ecs_systems: Vec<(Box<dyn Habit>, bool)>,
    event_recievers: Vec<Box<dyn Impulse<T>>>,

    ui: HashMap<U, Box<dyn UIPanel>>,
    // time spent per habit, impulses and ui since the last drain_profile
    profile: ProfileSample,
}

impl<T, U> GameplayInstance<T, U>
where
    T: ImpulseCommon + Clone + 'static,
    U: IUIEvent + Clone + 'static,
{
    pub fn get_state(&self) -> PluginState {
        PluginState {
            tab_name: String::from("Context"),
            objects: self.roots().iter().map(|x| x.get_state()).collect(),
        }
    }
    fn roots(&self) -> Vec<Form> {
        self.context_32
            .get::<Transform3D>()
            .iter()
            .map(|x| x.form())
            .filter(|x| x.parent().is_none())
            .collect()
    }
    fn find(&self, object: &str) -> Option<Form> {
        self.roots().iter().find_map(|x| x.find_by_edit_id(object))
    }
    /// The fields that take edits of the Form with this `ObjectState::id`.
    pub fn editable_fields(&self, object: &str) -> Vec<EditableField> {
        let Some(form) = self.find(object) else { return vec![] };
        let registry = COMPONENT_REGISTRY.read().expect("Registry poisoned");
        registry
            .editable_fields
            .values()
            .flat_map(|fields| fields(&form))
            .collect()
    }
    /// Set a field of a facet on the Form with this `ObjectState::id`; false when either is gone.
    pub fn edit_field(&mut self, object: &str, component: &str, field: &str, value: &str) -> bool {
        let Some(form) = self.find(object) else { return false };
        // copied out, so the setter runs without the registry locked
        let set_field = {
            let registry = COMPONENT_REGISTRY.read().expect("Registry poisoned");
            registry.set_field.get(component).copied()
        };
        set_field.is_some_and(|set_field| set_field(&form, field, value))
    }
    pub fn new() -> GameplayInstance<T, U> {
        // create the base world for our contexts
        let hecs_world = Rc::new(RefCell::new(World::new()));

        //create the world everything is in
        let context_3d = Context3D::new(hecs_world.clone());
        let context_2d = Context2D::new(hecs_world.clone());

        // get all ecs instances
        let mut ecs_systems = vec![];
        for x in get_global_ecs_instances() {
            ecs_systems.push((x, false));
        }

        //get all reciever instances
        let mut event_recievers = vec![];
        for x in get_global_event_receivers::<T>() {
            event_recievers.push(x);
        }

        // create the instance
        GameplayInstance::<T, U> {
            context_32: context_3d,
            context_2d,
            ecs_systems,
            event_recievers,
            has_been_init: false,
            ui: HashMap::new(),
            phantom_u: PhantomData::default(),
            profile: ProfileSample::default(),
        }
    }
    /// The breakdown of every tick since the last call, then start over.
    pub fn drain_profile(&mut self) -> Vec<ProfileSample> {
        std::mem::take(&mut self.profile.children)
    }
    pub fn tick(&mut self, ledger: &mut Ledger, event_queue: &mut Nerve) {
        // if not init -> init
        if !self.has_been_init {
            // flip flag
            self.has_been_init = true;

            // initialize each
            for x in self.ecs_systems.iter_mut() {
                let start = Instant::now();
                x.0.init(ledger, &mut self.context_32, event_queue);
                self.profile
                    .add_child(ProfileSample::since(&x.0.name(), start));
            }
        }

        // if not enabled -> enable
        for ecs_system in self.ecs_systems.iter_mut() {
            // do a network mode check
            let run_on_network_modes = ecs_system.0.run_on_instance(ledger);
            let this_network_mode = &ledger.network_capabilities.clone().privilege;

            // ignore if doesnt run on this instance
            if !run_on_network_modes.contains(this_network_mode) {
                continue;
            }
            let start = Instant::now();

            // get cur state of enable
            let is_enabled = ecs_system.1;
            let should_be_enabled = ecs_system.0.is_enabled(ledger);

            // enable
            if should_be_enabled && !is_enabled {
                ecs_system
                    .0
                    .enable(ledger, &mut self.context_32, event_queue);
            }

            // disable
            if !should_be_enabled && is_enabled {
                ecs_system
                    .0
                    .disable(ledger, &mut self.context_32, event_queue);
            }

            // save the new value
            ecs_system.1 = should_be_enabled;
            self.profile
                .add_child(ProfileSample::since(&ecs_system.0.name(), start));
        }

        let this_network_mode = &ledger.network_capabilities.clone().privilege;

        // update any timed events to get added to the queu before we pull anything
        let impulses_start = Instant::now();
        event_queue.update_timed_events();
        //
        let event = event_queue.drain_queued_events::<UIEvents<U>>();
        for e in event {
            match e {
                UIEvents::Open(x) => {
                    let mut i = x.new_instance();
                    i.init();
                    i.present(ledger, event_queue, &mut self.context_2d);
                    //
                    self.ui.insert(x, i);
                }
                UIEvents::Close(u) => {
                    if let Some(mut x) = self.ui.remove(&u) {
                        x.dismiss(ledger, event_queue, &mut self.context_2d);
                    }
                }
            }
        }

        //
        let mut event = event_queue.drain_queued_events::<T>();

        while event.len() > 0 {
            // dequeue the next event
            let Some(this_event) = event.get(0) else {
                continue;
            };

            // apply the event to each of our recievers
            for event_reciever in &mut self.event_recievers {
                // make sure reciever is enabled
                if !event_reciever.is_enabled(ledger) {
                    continue;
                }

                // make sure reciever can run on this instance type
                if !event_reciever
                    .run_on_instance(ledger)
                    .contains(this_network_mode)
                {
                    continue;
                }

                // apply the event to the reciever
                event_reciever.dequeue_event(ledger, &mut self.context_32, event_queue, this_event);
            }

            // remove
            event.remove(0);

            // add any new events that were added during the application of events
            event.extend(event_queue.drain_queued_events::<T>());
            // event.splice(0..0, event_queue.drain_queued_events::<T>());

            // let mut e = event_queue.drain_queued_events();
            // e.reverse();
            // for x in e {
            //     event.insert(0, x);
            // }
        }
        self.profile
            .add_child(ProfileSample::since("impulses", impulses_start));

        for ecs_system in self.ecs_systems.iter_mut() {
            if !ecs_system.1 {
                continue;
            }
            // do a network mode check
            let run_on_network_modes = ecs_system.0.run_on_instance(ledger);
            let this_network_mode = &ledger.network_capabilities.clone().privilege;

            // ignore if doesnt run on this instance
            if !run_on_network_modes.contains(this_network_mode) {
                continue;
            }
            let start = Instant::now();
            // debug
            ecs_system
                .0
                .debug(ledger, &mut self.context_32, event_queue);
            // tick
            ecs_system
                .0
                .will_tick(ledger, &mut self.context_32, event_queue);
            ecs_system.0.tick(ledger, &mut self.context_32, event_queue);
            ecs_system
                .0
                .did_tick(ledger, &mut self.context_32, event_queue);
            self.profile
                .add_child(ProfileSample::since(&ecs_system.0.name(), start));
        }

        let ui_start = Instant::now();
        for x in self.ui.iter_mut() {
            x.1.tick(ledger, event_queue, &mut self.context_2d);
        }
        self.profile.add_child(ProfileSample::since("ui", ui_start));

        // dequeue events
    }
}
