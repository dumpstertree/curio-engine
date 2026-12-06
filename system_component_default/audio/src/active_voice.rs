use ext_audio::Sound;
use kira::{sound::static_sound::StaticSoundHandle, track::SpatialTrackHandle};

/// A sound the mixer is playing for one handle. A looping group queues its next pick in `next` just before `current` ends.
pub struct ActiveVoice {
    pub sound: Sound,
    pub current: StaticSoundHandle,
    /// Seconds of `current` at its own speed, and that speed, to find when it ends.
    pub current_duration: f64,
    pub current_rate: f64,
    /// Volume multiplier rolled for `current` by its group, so `set_volume` keeps the variation.
    pub current_volume_roll: f32,
    pub next: Option<(StaticSoundHandle, f64, f64, f32)>,
    pub spatial: Option<SpatialTrackHandle>,
    pub paused: bool,
}
