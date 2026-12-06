use crate::ParticleEmitter;

pub struct ParticleEmitterBuilder {
    emitter: ParticleEmitter,
}
impl Default for ParticleEmitterBuilder {
    fn default() -> Self {
        ParticleEmitterBuilder::new()
    }
}
impl ParticleEmitterBuilder {
    pub fn new() -> ParticleEmitterBuilder {
        ParticleEmitterBuilder { emitter: ParticleEmitter::default() }
    }
    pub fn effect(mut self, uid: i16) -> ParticleEmitterBuilder {
        self.emitter.effect = Some(uid);
        self
    }
    pub fn play_on_spawn(mut self, play_on_spawn: bool) -> ParticleEmitterBuilder {
        self.emitter.play_on_spawn = play_on_spawn;
        self
    }
    pub fn looping(mut self, looping: bool) -> ParticleEmitterBuilder {
        self.emitter.looping = Some(looping);
        self
    }
    pub fn follow(mut self, follow: bool) -> ParticleEmitterBuilder {
        self.emitter.follow = Some(follow);
        self
    }
    pub fn scale(mut self, scale: f32) -> ParticleEmitterBuilder {
        self.emitter.scale = Some(scale);
        self
    }
    pub fn build(self) -> ParticleEmitter {
        self.emitter
    }
}
