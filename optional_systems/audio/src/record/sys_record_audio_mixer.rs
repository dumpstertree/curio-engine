use crate::AudioBus;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Master and per-bus volumes. The audio system component sets `master_volume` to 1.0 on init; buses not listed play at 1.0.
#[record(name = "AudioMixer", ownership = RecordScope::Instance)]
pub struct SysRecordAudioMixer {
    pub master_volume: f32,
    pub muted: bool,
    pub buses: Vec<AudioBus>,
}
impl SysRecordAudioMixer {
    pub fn set_bus_volume(&mut self, name: &str, volume: f32) {
        self.bus_mut(name).volume = volume;
    }
    pub fn set_bus_muted(&mut self, name: &str, muted: bool) {
        self.bus_mut(name).muted = muted;
    }
    /// Gain for a bus after its mute; 1.0 for an empty name or a bus that was never set.
    pub fn bus_gain(&self, name: &str) -> f32 {
        match self.buses.iter().find(|b| b.name == name) {
            Some(bus) if bus.muted => 0.0,
            Some(bus) => bus.volume,
            None => 1.0,
        }
    }
    pub fn master_gain(&self) -> f32 {
        if self.muted { 0.0 } else { self.master_volume }
    }
    fn bus_mut(&mut self, name: &str) -> &mut AudioBus {
        if let Some(i) = self.buses.iter().position(|b| b.name == name) {
            return &mut self.buses[i];
        }
        self.buses.push(AudioBus::new(name));
        self.buses.last_mut().unwrap()
    }
}
impl RecordOverride for SysRecordAudioMixer {
    fn set_state(&mut self, field: &str, value: &str) {
        match field {
            "master_volume" => {
                self.master_volume = value
                    .parse::<f32>()
                    .map(|x| x.max(0.0))
                    .unwrap_or(self.master_volume)
            }
            "muted" => self.muted = value.parse().unwrap_or(self.muted),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("master_volume", self.master_volume), //
            FieldState::new("muted", self.muted),
            FieldState::new("buses", &self.buses),
        ]
    }
}
