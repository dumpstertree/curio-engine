use curio_core::ButtonPressed;
use curio_core::FieldState;
use curio_core::Formation;
use curio_core::InputMapped;
use curio_core::InputRaw;
use curio_core::Ledger;
use curio_core::Nerve;
use curio_core::PluginCommon;
use curio_core::RecordOverride;
use curio_core::RecordScope;
use curio_core::{AxisCode, ButtonCode, InputMapping, Severity, Vector2, Vector3};
use record::record;
use std::collections::HashMap;

pub struct SystemComponentDefaultInput {
    mappings_is_dirty: bool,
    state_axis: HashMap<AxisCode, Vector2>,
    state_button: HashMap<ButtonCode, bool>,
    active_mappings: Vec<Vec<InputMapping>>,
}

impl SystemComponentDefaultInput {
    pub fn new() -> Box<SystemComponentDefaultInput> {
        Box::new(SystemComponentDefaultInput {
            mappings_is_dirty: false,
            state_axis: HashMap::new(),
            state_button: HashMap::new(),
            active_mappings: Vec::new(),
        })
    }
}
// impl SystemComponentInput for SystemComponentDefaultInput {}
impl PluginCommon for SystemComponentDefaultInput {
    fn order(&self) -> i32 {
        1000
    }

    fn name(&self) -> String {
        "Input".to_owned()
    }
    fn tick(&mut self, ledger: &mut Vec<Ledger>, _: &mut Vec<Nerve>) {
        let mut cur_state = 0;
        // iterate over each
        for ledger in ledger {
            //
            ledger.write::<SysRecordInput>(|x| {
                // if mismatched map length we need to rebuild - this is actually an issue because what if same amount
                if self.mappings_is_dirty {
                    // clear old
                    x.mapped.clear();

                    // create new
                    if let Some(mappings) = self.active_mappings.get(cur_state) {
                        for mapping in mappings {
                            x.mapped.push(InputMapped::new(mapping.clone()));
                        }
                    }
                }

                // update raw input to include changes
                x.raw.update(&self.state_button, &self.state_axis);

                // iterate over each mapped
                for i in 0..x.mapped.len() {
                    // update mapped input to include changees
                    x.mapped
                        .get_mut(i)
                        .unwrap()
                        .update(&self.state_button, &self.state_axis);
                }
            });
            cur_state += 1;
        }
        // turn off flag
        self.mappings_is_dirty = false;
    }
    fn input_axis(&mut self, _: &mut Vec<Ledger>, code: AxisCode, val: Vector3) {
        self.state_axis.insert(code, val.to_vector2());
    }
    fn input_button(&mut self, _: &mut Vec<Ledger>, code: ButtonCode, val: ButtonPressed) {
        self.state_button.insert(code, val == ButtonPressed::Down);
    }
    fn set_formation(&mut self, ledger: &mut Vec<Ledger>, game_mode: &Formation) {
        let mut active_mappings = vec![];
        let mut index = 0;
        for game_instance in &game_mode.seats {
            active_mappings.push(game_instance.input.clone());
            ledger[index].log(Severity::Info, &format!("Set num of Inputs: {}", game_instance.input.len()));
            for mapping in &game_instance.input {
                if !mapping.unassigned.is_empty() {
                    ledger[index].log(Severity::Warning, &format!("Input scheme '{}' has no key for: {}", mapping.scheme, mapping.unassigned.join(", ")));
                }
            }
            index += 1;
        }
        self.active_mappings = active_mappings;
        self.mappings_is_dirty = true;
    }
}

#[record(name = "Input", ownership = RecordScope::Instance)]
pub struct SysRecordInput {
    pub mapped: Vec<InputMapped>,
    pub raw: InputRaw,
}

impl SysRecordInput {
    pub fn default() -> SysRecordInput {
        SysRecordInput { mapped: Vec::new(), raw: InputRaw::new() }
    }
    /// The active mapped input (first entry). None until the input plugin has produced one.
    #[inline]
    pub fn first_mapped(&self) -> Option<&InputMapped> {
        self.mapped.first()
    }
    /// This player's keys for one scheme: `input.scheme("menu").is_down("select")`. Every scheme is live at once.
    /// Reads as nothing pressed when no scheme has that name.
    pub fn scheme(&self, name: &str) -> &InputMapped {
        static NONE: std::sync::OnceLock<InputMapped> = std::sync::OnceLock::new();
        self.mapped
            .iter()
            .find(|m| m.scheme() == name)
            .unwrap_or_else(|| NONE.get_or_init(InputMapped::default))
    }
    /// Is the mapped action currently held down? False when unmapped.
    #[inline]
    pub fn is_down(&self, action: &str) -> bool {
        self.first_mapped().is_some_and(|m| m.is_down(action))
    }
    /// Did the mapped action transition to down this frame? False when unmapped.
    #[inline]
    pub fn is_pressed(&self, action: &str) -> bool {
        self.first_mapped().is_some_and(|m| m.is_pressed(action))
    }
    /// Did the mapped action transition to up this frame? False when unmapped.
    #[inline]
    pub fn is_released(&self, action: &str) -> bool {
        self.first_mapped().is_some_and(|m| m.is_released(action))
    }
    /// The mapped axis value. Zero when unmapped.
    #[inline]
    pub fn axis(&self, action: &str) -> Vector2 {
        self.first_mapped()
            .map(|m| m.axis(action))
            .unwrap_or_default()
    }
}

/// Read the input record off the ledger: `ledger.input().is_down("jump")`
pub trait ExtensionsLedger {
    fn input(&self) -> std::rc::Rc<SysRecordInput>;
}
impl ExtensionsLedger for Ledger {
    fn input(&self) -> std::rc::Rc<SysRecordInput> {
        self.read::<SysRecordInput>()
    }
}

impl RecordOverride for SysRecordInput {
    fn set_state(&mut self, _field: &str, _val: &str) {}
    fn get_state(&self) -> Vec<crate::FieldState> {
        vec![
            FieldState::new("mapped", &self.mapped), //
            FieldState::new("raw", &self.raw),
        ]
    }
}
