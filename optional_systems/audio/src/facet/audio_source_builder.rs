use crate::{AudioSource, SoundSource};

pub struct AudioSourceBuilder {
    source: AudioSource,
}
impl Default for AudioSourceBuilder {
    fn default() -> Self {
        AudioSourceBuilder::new()
    }
}
impl AudioSourceBuilder {
    pub fn new() -> AudioSourceBuilder {
        AudioSourceBuilder { source: AudioSource::default() }
    }
    pub fn clip(mut self, uid: i16) -> AudioSourceBuilder {
        self.source.sound = Some(SoundSource::Clip(uid));
        self
    }
    pub fn group(mut self, uid: i16) -> AudioSourceBuilder {
        self.source.sound = Some(SoundSource::Group(uid));
        self
    }
    pub fn play_on_spawn(mut self, play_on_spawn: bool) -> AudioSourceBuilder {
        self.source.play_on_spawn = play_on_spawn;
        self
    }
    pub fn looping(mut self, looping: bool) -> AudioSourceBuilder {
        self.source.looping = looping;
        self
    }
    pub fn spatial(mut self, spatial: bool) -> AudioSourceBuilder {
        self.source.spatial = Some(spatial);
        self
    }
    pub fn volume(mut self, volume: f32) -> AudioSourceBuilder {
        self.source.volume = Some(volume);
        self
    }
    pub fn pitch(mut self, pitch: f32) -> AudioSourceBuilder {
        self.source.pitch = Some(pitch);
        self
    }
    pub fn distances(mut self, min_distance: f32, max_distance: f32) -> AudioSourceBuilder {
        self.source.min_distance = Some(min_distance);
        self.source.max_distance = Some(max_distance);
        self
    }
    pub fn bus(mut self, bus: &str) -> AudioSourceBuilder {
        self.source.bus = bus.to_string();
        self
    }
    pub fn build(self) -> AudioSource {
        self.source
    }
}
