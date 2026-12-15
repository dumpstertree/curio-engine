use crate::{AudioHandle, AudioSourceBuilder, AudioSourceRequest, Sound, SoundPosition, SoundSource};
use curio_core::FieldState;
use facet::facet;
use gameplay::{form_guid::FormGuid, traits::field_override::FieldOverride};

/// Plays a clip or group from its Form, in 3D at the Form's position unless `spatial` is false.
/// Optional fields fall back to: volume 1, pitch 1, spatial true, distances 1 and 50.
#[facet]
pub struct AudioSource {
    pub sound: Option<SoundSource>,
    pub play_on_spawn: bool,
    pub looping: bool,
    pub spatial: Option<bool>,
    pub volume: Option<f32>,
    pub pitch: Option<f32>,
    pub min_distance: Option<f32>,
    pub max_distance: Option<f32>,
    pub bus: String,
    pub handle: Option<AudioHandle>,
    pub started: bool,
    pub request: Option<AudioSourceRequest>,
    pub paused_by_disable: bool,
}
impl AudioSource {
    pub fn builder() -> AudioSourceBuilder {
        AudioSourceBuilder::new()
    }
    pub fn play(&mut self) {
        self.request = Some(AudioSourceRequest::Play);
    }
    pub fn pause(&mut self) {
        self.request = Some(AudioSourceRequest::Pause);
    }
    pub fn resume(&mut self) {
        self.request = Some(AudioSourceRequest::Resume);
    }
    pub fn stop(&mut self) {
        self.request = Some(AudioSourceRequest::Stop);
    }
    pub fn is_spatial(&self) -> bool {
        self.spatial.unwrap_or(true)
    }
    /// The `Sound` this facet plays, or `None` with no clip or group set.
    pub fn to_sound(&self, form_id: FormGuid) -> Option<Sound> {
        let mut sound = Sound::new(self.sound?);
        sound.looping = self.looping;
        sound.volume = self.volume.unwrap_or(1.0);
        sound.pitch = self.pitch.unwrap_or(1.0);
        sound.min_distance = self.min_distance.unwrap_or(1.0);
        sound.max_distance = self.max_distance.unwrap_or(50.0);
        sound.bus = self.bus.clone();
        if self.is_spatial() {
            sound.position = SoundPosition::Follow(form_id);
        }
        Some(sound)
    }
}
impl FieldOverride for AudioSource {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            "clip" => self.sound = value.parse().ok().map(SoundSource::Clip).or(self.sound),
            "group" => self.sound = value.parse().ok().map(SoundSource::Group).or(self.sound),
            "play_on_spawn" => self.play_on_spawn = value.parse().unwrap_or(self.play_on_spawn),
            "looping" => self.looping = value.parse().unwrap_or(self.looping),
            "spatial" => self.spatial = value.parse().ok().or(self.spatial),
            "volume" => self.volume = value.parse().ok().or(self.volume),
            "pitch" => self.pitch = value.parse().ok().or(self.pitch),
            "min_distance" => self.min_distance = value.parse().ok().or(self.min_distance),
            "max_distance" => self.max_distance = value.parse().ok().or(self.max_distance),
            "bus" => self.bus = value.to_string(),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let (clip, group) = match self.sound {
            Some(SoundSource::Clip(uid)) => (Some(uid), None),
            Some(SoundSource::Group(uid)) => (None, Some(uid)),
            None => (None, None),
        };
        vec![
            FieldState::new("clip", clip),
            FieldState::new("group", group),
            FieldState::new("play_on_spawn", self.play_on_spawn),
            FieldState::new("looping", self.looping),
            FieldState::new("spatial", self.is_spatial()),
            FieldState::new("volume", self.volume.unwrap_or(1.0)),
            FieldState::new("pitch", self.pitch.unwrap_or(1.0)),
            FieldState::new("min_distance", self.min_distance.unwrap_or(1.0)),
            FieldState::new("max_distance", self.max_distance.unwrap_or(50.0)),
            FieldState::new("bus", &self.bus),
        ]
    }
}
