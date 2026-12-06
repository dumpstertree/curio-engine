use kira::{listener::ListenerHandle, track::TrackHandle};
use std::collections::HashMap;

/// One instance's part of the mixer: its listener, a track carrying its master volume, and a sub-track per bus.
pub struct InstanceTracks {
    pub listener: ListenerHandle,
    pub track: TrackHandle,
    pub buses: HashMap<String, TrackHandle>,
}
