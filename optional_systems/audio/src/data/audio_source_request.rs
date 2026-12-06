/// A control call on an `AudioSource` facet, carried out by its habit on the next tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSourceRequest {
    Play,
    Pause,
    Resume,
    Stop,
}
