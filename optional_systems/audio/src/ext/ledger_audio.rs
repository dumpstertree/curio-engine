use crate::{AudioHandle, AudioState, Sound, SysRecordAudio, SysRecordAudioMixer};
use curio_core::Ledger;

/// Plays and controls sounds through this instance's `SysRecordAudio`. Get one with `ledger.audio()`.
pub struct LedgerAudio<'a> {
    ledger: &'a mut Ledger,
}
impl<'a> LedgerAudio<'a> {
    pub fn new(ledger: &'a mut Ledger) -> LedgerAudio<'a> {
        LedgerAudio { ledger }
    }
    pub fn play(&mut self, sound: Sound) -> AudioHandle {
        let mut handle = AudioHandle::default();
        self.ledger
            .write::<SysRecordAudio>(|a| handle = a.play(sound));
        handle
    }
    pub fn pause(&mut self, handle: AudioHandle) {
        self.pause_fade(handle, 0.0);
    }
    pub fn pause_fade(&mut self, handle: AudioHandle, seconds: f32) {
        self.ledger
            .write::<SysRecordAudio>(|a| a.pause(handle, seconds));
    }
    pub fn resume(&mut self, handle: AudioHandle) {
        self.resume_fade(handle, 0.0);
    }
    pub fn resume_fade(&mut self, handle: AudioHandle, seconds: f32) {
        self.ledger
            .write::<SysRecordAudio>(|a| a.resume(handle, seconds));
    }
    pub fn stop(&mut self, handle: AudioHandle) {
        self.stop_fade(handle, 0.0);
    }
    pub fn stop_fade(&mut self, handle: AudioHandle, seconds: f32) {
        self.ledger
            .write::<SysRecordAudio>(|a| a.stop(handle, seconds));
    }
    pub fn set_volume(&mut self, handle: AudioHandle, volume: f32) {
        self.ledger
            .write::<SysRecordAudio>(|a| a.set_volume(handle, volume, 0.0));
    }
    pub fn state(&self, handle: AudioHandle) -> AudioState {
        self.ledger.read::<SysRecordAudio>().state(handle)
    }
    pub fn is_playing(&self, handle: AudioHandle) -> bool {
        self.state(handle) == AudioState::Playing
    }
    pub fn set_master_volume(&mut self, volume: f32) {
        self.ledger
            .write::<SysRecordAudioMixer>(|m| m.master_volume = volume);
    }
    pub fn set_bus_volume(&mut self, bus: &str, volume: f32) {
        self.ledger
            .write::<SysRecordAudioMixer>(|m| m.set_bus_volume(bus, volume));
    }
}
