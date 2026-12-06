pub use active_voice::ActiveVoice;
pub use audio_backend_pump::AudioBackendPump;
pub use audio_mixer::AudioMixer;
pub use audio_mixer::gain_to_db;
pub use audio_mixer_common::AudioMixerCommon;
pub use instance_tracks::InstanceTracks;
pub use picked_clip::PickedClip;
pub use system_component_default_audio::SystemComponentDefaultAudio;

mod active_voice;
mod audio_backend_pump;
mod audio_mixer;
mod audio_mixer_common;
mod instance_tracks;
mod picked_clip;
mod system_component_default_audio;

/// The silent backend renders at this rate, in frames of this many, so tests can step it in 10 ms.
pub(crate) const SILENT_SAMPLE_RATE: u32 = 1000;
pub(crate) const SILENT_FRAMES_PER_PROCESS: usize = 10;
