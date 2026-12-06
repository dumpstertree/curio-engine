/// A control call on a `ParticleEmitter` facet, carried out by its habit on the next tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleEmitterRequest {
    Play,
    Pause,
    Resume,
    Stop,
    Clear,
}
