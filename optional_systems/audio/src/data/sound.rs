use crate::{SoundPosition, SoundSource};
use curio_core::Vector3;
use gameplay::form::Form;
use serde::{Deserialize, Serialize};

/// Describes a sound to play. Build one with `Sound::clip` or `Sound::group`, then pass it to `ledger.audio().play`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub source: SoundSource,
    /// A looping group picks a new clip every time round.
    pub looping: bool,
    /// Linear gain: 1.0 is the clip as recorded, 0.0 is silent.
    pub volume: f32,
    /// Playback speed: 2.0 is an octave up and twice as fast.
    pub pitch: f32,
    /// Stereo position of a 2D sound, from -1.0 (left) to 1.0 (right). Ignored for 3D sounds.
    pub pan: f32,
    pub position: SoundPosition,
    /// Name of the `AudioBus` in `SysRecordAudioMixer` this plays through; empty plays straight to master.
    pub bus: String,
    /// 3D only: full volume closer than this.
    pub min_distance: f32,
    /// 3D only: silent beyond this.
    pub max_distance: f32,
    /// Seconds to fade in from silence.
    pub fade_in: f32,
}
impl Sound {
    pub fn clip(uid: i16) -> Sound {
        Sound::new(SoundSource::Clip(uid))
    }
    pub fn group(uid: i16) -> Sound {
        Sound::new(SoundSource::Group(uid))
    }
    pub fn new(source: SoundSource) -> Sound {
        Sound {
            source,
            looping: false,
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            position: SoundPosition::Flat,
            bus: String::new(),
            min_distance: 1.0,
            max_distance: 50.0,
            fade_in: 0.0,
        }
    }
}
// builder
impl Sound {
    pub fn looping(mut self) -> Sound {
        self.looping = true;
        self
    }
    pub fn volume(mut self, volume: f32) -> Sound {
        self.volume = volume;
        self
    }
    pub fn pitch(mut self, pitch: f32) -> Sound {
        self.pitch = pitch;
        self
    }
    pub fn pan(mut self, pan: f32) -> Sound {
        self.pan = pan;
        self
    }
    pub fn bus(mut self, bus: &str) -> Sound {
        self.bus = bus.to_string();
        self
    }
    /// Plays in 3D at a fixed world position.
    pub fn at(mut self, position: Vector3) -> Sound {
        self.position = SoundPosition::At(position);
        self
    }
    /// Plays in 3D at the Form's world position, moving with it. Stops when the Form is destroyed.
    pub fn follow(mut self, form: &Form) -> Sound {
        self.position = SoundPosition::Follow(form.instance_id());
        self
    }
    pub fn distances(mut self, min_distance: f32, max_distance: f32) -> Sound {
        self.min_distance = min_distance;
        self.max_distance = max_distance;
        self
    }
    pub fn fade_in(mut self, seconds: f32) -> Sound {
        self.fade_in = seconds;
        self
    }
    pub fn is_spatial(&self) -> bool {
        self.position != SoundPosition::Flat
    }
}
