use crate::GlobalImpulses;
use crate::GlobalRecords;
use crate::Services;
use crate::{engine::metadata::identity::Identity, ButtonCode, ButtonPressed, Commands, CurioBuilder, CurioNetwork, CurioNetworkParticipant, Nerve, PluginGroupState, Random};
use crate::{
    engine::{curio_common::CurioCommon, serialization::plugin_group_state::CurioState},
    input::axis_code::AxisCode,
    EditTarget, EditableField, FieldEdit, Formation, FrameProfile, GpuProfile, Ledger, PassCounts, PluginCommon, Portal, ProfileSample, Severity, Vector3, Version,
};
use egui_wgpu::wgpu::{Texture, TextureView};
use std::{collections::HashMap, time::Instant};

/// An object that will be imbued with the logic of your application.
/// You can redesign Curio by implenting CurioCommon and passing it into the CurioCabinet'.
pub struct Curio {
    pub identity: Identity,
    pub plugins: Vec<Box<dyn PluginCommon>>,
    pub nerves: Vec<Nerve>,
    pub ledgers: Vec<Ledger>,
    pub formation: Formation,
    /// The current view into this Curio. Updated when Plugins issue window management Commands
    pub portal: Portal,
    command_buffer: Vec<Commands>,
    frame: u64,
    profile: FrameProfile,
}

// impl -Pub Crate fns
impl Curio {
    pub(crate) fn new(builder: CurioBuilder) -> Self {
        // log
        Curio::log(Severity::Info, "Imbuing Curio...");

        // log ledger starting values
        Curio::log_ledger();

        // log nerve starting values
        Curio::log_nerve();

        // // populate all ids
        let network_instances: Vec<_> = builder
            .gamemode
            .seats
            .iter()
            .map(|inst| CurioNetworkParticipant::new(Random::guid(6), inst.network))
            .collect();

        // create empty vecs with capacities based on number of game modes
        let mut all_ledgers = Vec::with_capacity(builder.gamemode.seats.len());
        let mut all_nerves: Vec<Nerve> = Vec::with_capacity(builder.gamemode.seats.len());

        // populate all ledgers and nerves
        for i in 0..builder.gamemode.seats.len() {
            //create the network
            let network = CurioNetwork::new(network_instances.clone(), i);

            // create all ledgers
            all_ledgers.push(Ledger::new(network.clone()));

            // create all nerves
            all_nerves.push(Nerve::new(network));
        }

        // order components - this is only done on creation
        let mut sorted = Vec::new();
        sorted.extend(builder.plugins);
        sorted.sort_by(|a, b| a.order().cmp(&b.order()));

        //
        Curio::log(Severity::Info, "Sorting Plugins...");

        // create and return the instance
        Curio {
            identity: builder.metadata,
            command_buffer: vec![],
            plugins: sorted,
            ledgers: all_ledgers,
            nerves: all_nerves,
            formation: builder.gamemode,
            portal: Portal::fullscreen_1080(),
            frame: 0,
            profile: FrameProfile::default(),
        }
    }
}

// impl - Public fns
impl Curio {
    /// Log a system wide message
    pub fn log(severity: Severity, contents: &str) {
        // a host may log before it has set Services (the cabinet does), so that goes straight to stdout
        let Some(services) = Services::try_get() else {
            println!("[SYS]: {}", contents);
            return;
        };
        services
            .logger()
            .log(0, severity, &format!("[SYS]: {}", contents));
    }

    /// Create a new Curio by editing a CurioBuilder
    pub fn create() -> CurioBuilder {
        CurioBuilder {
            metadata: Identity::new("", "", Version::new(0, 0, 0)),
            plugins: Vec::new(),
            gamemode: Formation::custom(Vec::new()),
        }
    }
}
// impl - Editing a running game
impl Curio {
    /// The fields of an object from `serializable` that take new values.
    pub fn editable_fields(&self, target: &EditTarget) -> Vec<EditableField> {
        let ledger = self
            .ledgers
            .iter()
            .find(|x| x.instance_name() == target.instance);
        if let Some(fields) = ledger.and_then(|x| x.editable_fields(&target.object)) {
            return fields;
        }
        self.plugins
            .iter()
            .flat_map(|x| x.editable_fields(&self.ledgers, target))
            .collect()
    }

    /// Change a field of an object from `serializable`; false when there is no such object any more.
    pub fn edit_field(&mut self, edit: &FieldEdit) -> bool {
        let ledger = self
            .ledgers
            .iter_mut()
            .find(|x| x.instance_name() == edit.target.instance);
        if ledger.is_some_and(|x| x.edit_field(&edit.target.object, &edit.field, &edit.value)) {
            return true;
        }
        let ledgers = &mut self.ledgers;
        self.plugins.iter_mut().any(|x| x.edit_field(ledgers, edit))
    }
}
// impl -Private fns
impl Curio {
    fn log_ledger() {
        // get all being added
        let all = GlobalRecords::get_all_registrations();

        //create empty string
        let mut ledger_record_log = String::new();

        //append all update
        for x in &all {
            ledger_record_log += &format!("     Found 'Record' for: {}\n", x.0);
        }
        ledger_record_log += &format!("'Ledger(s)' built with {} 'Record(s)'", all.len());

        //log
        Curio::log(Severity::Info, &ledger_record_log);
    }
    fn log_nerve() {
        // get all being added
        let all = GlobalImpulses::get_all_registrations();

        // create empty string
        let mut nerve_impulse_log = String::new();

        // append all update
        nerve_impulse_log += "Initializing 'Nerve(s)'...\n";
        for x in &all {
            nerve_impulse_log += &format!("     Found 'Impulse' for: {}\n", x.0);
        }
        nerve_impulse_log += &format!("'Nerve(s)' built with {} 'Impulse(s)'", all.len());

        // log
        Curio::log(Severity::Info, &nerve_impulse_log);
    }
}
// impl - Private profiling fns
impl Curio {
    // each plugin's passes go under its name, like the cpu `render` breakdown
    fn collect_gpu_profile(&mut self) {
        for x in self.plugins.iter_mut() {
            let Some(plugin_gpu) = x.drain_gpu_profile() else {
                continue;
            };
            let gpu = self.profile.gpu.get_or_insert_with(GpuProfile::unavailable);
            gpu.available |= plugin_gpu.available;
            if plugin_gpu.is_measured() {
                let mut sample = ProfileSample::new(&x.name(), plugin_gpu.total_micros);
                sample.children = plugin_gpu.samples;
                gpu.set(sample);
            }
        }
    }
}
// impl - CurioCommon fns
impl CurioCommon for Curio {
    /// Render the Curio to the provided Texuture. Render will be called on all plugins in order and can be edited/overwritten.
    fn render(&mut self, output_texture: &Texture, output_view: &TextureView, mut encoder: &mut egui_wgpu::wgpu::CommandEncoder) {
        let render_start = Instant::now();
        let mut render = ProfileSample::new("render", 0.0);
        for x in self.plugins.iter_mut() {
            let start = Instant::now();
            x.render(output_texture, output_view, &mut encoder, &mut self.ledgers, &mut self.nerves);
            render.add_child(ProfileSample::since(&x.name(), start));
            for counts in x.drain_pass_counts() {
                PassCounts::merge_into(&mut self.profile.passes, counts);
            }
        }
        render.micros = ProfileSample::elapsed_micros(render_start);
        self.profile.add(render);
        self.collect_gpu_profile();
    }
    fn render_submitted(&mut self) {
        for x in self.plugins.iter_mut() {
            x.render_submitted();
        }
        self.collect_gpu_profile();
    }
    fn profile(&self) -> FrameProfile {
        self.profile.clone()
    }

    fn serializable(&self) -> CurioState {
        let mut id_for_tabs = HashMap::new();

        // get all the ledger tabs
        for x in &self.ledgers {
            let s = x.serializable();
            let key = &s.0;
            if !id_for_tabs.contains_key(key) {
                id_for_tabs.insert(key.clone(), Vec::new());
            }
            if let Some(rr) = id_for_tabs.get_mut(key) {
                rr.push(s.1);
            }
        }

        // get all the plugin tabs
        for x in &self.plugins {
            let y = x.serializable(&self.ledgers);
            for r in y {
                if !id_for_tabs.contains_key(&r.0) {
                    id_for_tabs.insert(r.0.clone(), Vec::new());
                }
                if let Some(rr) = id_for_tabs.get_mut(&r.0) {
                    rr.push(r.1);
                }
            }
        }
        CurioState {
            identity: self.identity.clone(),
            formation: self.formation.clone(),
            plugin_group_state: PluginGroupState { id_for_tabs: id_for_tabs },
        }
    }
    fn update(&mut self) {
        // each update starts a new frame in the profile; a render after it adds to the same frame
        self.frame += 1;
        self.profile = FrameProfile::new(self.frame);

        // clear buffer before use
        self.command_buffer.clear();

        // iterate over each component calling refresh and gathering the returned commands and adding them to the buffer
        let update_start = Instant::now();
        let mut update = ProfileSample::new("update", 0.0);
        for c in &mut self.plugins {
            let start = Instant::now();
            self.command_buffer
                .extend(c.update(&mut self.ledgers, &mut self.nerves));
            update.add_child(ProfileSample::since(&c.name(), start));
        }
        update.micros = ProfileSample::elapsed_micros(update_start);
        self.profile.add(update);

        // call fn on each command in the buffer
        for command in &self.command_buffer {
            match command {
                Commands::Tick => {
                    // iterate over each component
                    let tick_start = Instant::now();
                    let mut tick = ProfileSample::new("tick", 0.0);
                    for c in &mut self.plugins {
                        let start = Instant::now();
                        c.tick(&mut self.ledgers, &mut self.nerves);
                        let mut sample = ProfileSample::since(&c.name(), start);
                        for child in c.drain_profile() {
                            sample.add_child(child);
                        }
                        tick.add_child(sample);
                    }
                    tick.micros = ProfileSample::elapsed_micros(tick_start);
                    self.profile.add(tick);
                }
                Commands::Exit => {
                    // alert each component that the application should exit
                    Curio::log(Severity::Info, "Command: Exit - alerting plugins");
                    for c in &mut self.plugins {
                        c.application_quit();
                    }
                }
                Commands::Resize(size) => {
                    // alert each component that the application should resize
                    Curio::log(Severity::Info, &format!("Command: Resize to {}", size));
                    self.portal.width = size.x as i32;
                    self.portal.height = size.y as i32;
                    for c in &mut self.plugins {
                        c.application_resize(size.x, size.y);
                    }
                }
                Commands::Fullscreen(is_fullscreen) => {
                    // window mgmt settings are host owned - record the request for the host to apply
                    Curio::log(Severity::Info, &format!("Command: Fullscreen set to {}", is_fullscreen));
                    self.portal.fullscreen = *is_fullscreen;
                }
                Commands::Resizable(is_resizeable) => {
                    Curio::log(Severity::Info, &format!("Command: Resizable set to {}", is_resizeable));
                    self.portal.resizeable = *is_resizeable;
                }
                Commands::Cursor(is_visible) => {
                    Curio::log(Severity::Info, &format!("Command: Cursor visibility set to {}", is_visible));
                    self.portal.show_cursor = *is_visible;
                }
            }
        }
    }
    fn input_axis(&mut self, axis: AxisCode, state: Vector3) {
        // log
        Curio::log(Severity::Info, "Input: Axis");

        for c in &mut self.plugins {
            c.input_axis(&mut self.ledgers, axis, state);
        }
    }
    fn input_button(&mut self, button: ButtonCode, state: ButtonPressed) {
        // log
        Curio::log(Severity::Info, "Input: Button");

        for c in &mut self.plugins {
            c.input_button(&mut self.ledgers, button, state);
        }
    }
    fn window_opened(&mut self) {
        // log
        Curio::log(Severity::Info, "Window: Opened");

        // init all plugins
        for plugin in &mut self.plugins {
            // log
            Curio::log(Severity::Info, &format!("Init Plugin: {}", &plugin.name()));

            // init the state
            plugin.init(&mut self.ledgers);
        }

        // set all plugins
        for plugin in &mut self.plugins {
            // log
            Curio::log(Severity::Info, &format!("Set Gamemode Plugin: {}", &plugin.name()));

            //set the gamemode the state will start with
            plugin.set_formation(&mut self.ledgers, &self.formation);
        }
    }
    fn window_closed(&mut self) {
        // log
        Curio::log(Severity::Info, "Window: Closed");

        // alert plugins
        for plugin in &mut self.plugins {
            plugin.application_quit();
        }
    }
    fn window_resized(&mut self) {
        Curio::log(Severity::Info, "Window: Resized");
    }
    fn window_moved(&mut self) {
        Curio::log(Severity::Info, "Window: Moved");
    }
    fn window_focused(&mut self, is_focused: bool) {
        Curio::log(Severity::Info, &format!("Window: Focused set to {}", is_focused));
    }
    fn window_occluded(&mut self, is_occluded: bool) {
        Curio::log(Severity::Info, &format!("Window: Occluded set to {}", is_occluded));
    }
}
