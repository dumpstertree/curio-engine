use crate::{AudioCommand, AudioHandle, AudioState, AudioVoice, Sound, SoundPosition};
use curio_core::{FieldState, Quaternion, RecordOverride, RecordScope, Vector3};
use record::record;

/// Every sound this instance has asked for: a queue of commands for the audio system component, and the sounds still playing.
/// Use `ledger.audio()` (from `ExtensionsLedger`) rather than editing it by hand.
#[record(name = "Audio", ownership = RecordScope::Instance)]
pub struct SysRecordAudio {
    pub next_handle: u64,
    pub commands: Vec<AudioCommand>,
    pub voices: Vec<AudioVoice>,
    pub listener_position: Vector3,
    pub listener_rotation: Quaternion,
}
impl SysRecordAudio {
    pub fn play(&mut self, sound: Sound) -> AudioHandle {
        self.next_handle += 1;
        let handle = AudioHandle(self.next_handle);
        let position = match sound.position {
            SoundPosition::At(position) => Some(position),
            // filled in by the follow habit; the sound waits until then
            SoundPosition::Follow(_) | SoundPosition::Flat => None,
        };
        self.voices.push(AudioVoice {
            handle,
            sound: sound.clone(),
            state: AudioState::Playing,
            position,
        });
        self.commands.push(AudioCommand::Play { handle, sound });
        handle
    }
    pub fn pause(&mut self, handle: AudioHandle, fade: f32) {
        if self.set_state_if(handle, AudioState::Playing, AudioState::Paused) {
            self.commands.push(AudioCommand::Pause { handle, fade });
        }
    }
    pub fn resume(&mut self, handle: AudioHandle, fade: f32) {
        if self.set_state_if(handle, AudioState::Paused, AudioState::Playing) {
            self.commands.push(AudioCommand::Resume { handle, fade });
        }
    }
    /// Stops the sound; it reads as `Stopped` straight away and is removed once the audio system has seen the command.
    pub fn stop(&mut self, handle: AudioHandle, fade: f32) {
        if let Some(voice) = self
            .voices
            .iter_mut()
            .find(|v| v.handle == handle && v.state != AudioState::Stopped)
        {
            voice.state = AudioState::Stopped;
            self.commands.push(AudioCommand::Stop { handle, fade });
        }
    }
    pub fn set_volume(&mut self, handle: AudioHandle, volume: f32, fade: f32) {
        if let Some(voice) = self
            .voices
            .iter_mut()
            .find(|v| v.handle == handle && v.state != AudioState::Stopped)
        {
            voice.sound.volume = volume;
            self.commands
                .push(AudioCommand::SetVolume { handle, volume, fade });
        }
    }
    /// `Stopped` for sounds that finished or were never played.
    pub fn state(&self, handle: AudioHandle) -> AudioState {
        self.voice(handle)
            .map(|v| v.state)
            .unwrap_or(AudioState::Stopped)
    }
    pub fn voice(&self, handle: AudioHandle) -> Option<&AudioVoice> {
        self.voices.iter().find(|v| v.handle == handle)
    }
    pub fn set_listener(&mut self, position: Vector3, rotation: Quaternion) {
        self.listener_position = position;
        self.listener_rotation = rotation;
    }
    fn set_state_if(&mut self, handle: AudioHandle, from: AudioState, to: AudioState) -> bool {
        match self
            .voices
            .iter_mut()
            .find(|v| v.handle == handle && v.state == from)
        {
            Some(voice) => {
                voice.state = to;
                true
            }
            None => false,
        }
    }
}
impl RecordOverride for SysRecordAudio {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("voices", &self.voices), //
            FieldState::new("pending_commands", &self.commands),
            FieldState::new("listener_position", self.listener_position),
        ]
    }
}
