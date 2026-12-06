use crate::{AudioMixer, AudioMixerCommon, SILENT_FRAMES_PER_PROCESS, SILENT_SAMPLE_RATE};
use curio_core::{Ledger, Nerve, PluginCommon, Services, Severity};
use ext_audio::SysRecordAudioMixer;
use kira::{
    AudioManager, AudioManagerSettings, Capacities,
    backend::{
        cpal::CpalBackend,
        mock::{MockBackend, MockBackendSettings},
    },
};
use time::SysRecordTime;

/// Plays what every instance asks for in `SysRecordAudio` on the default output device.
/// With no device (or with `new_silent`) it runs the same mixer on a silent backend, so sound states still advance.
pub struct SystemComponentDefaultAudio {
    mixer: Box<dyn AudioMixerCommon>,
    silent: bool,
}
impl SystemComponentDefaultAudio {
    pub fn new() -> Box<SystemComponentDefaultAudio> {
        match AudioManager::<CpalBackend>::new(AudioManagerSettings { capacities: capacities(), ..Default::default() }) {
            Ok(manager) => Box::new(SystemComponentDefaultAudio {
                mixer: Box::new(AudioMixer::new(manager, 0)),
                silent: false,
            }),
            Err(e) => {
                Services::get()
                    .logger()
                    .log(0, Severity::Warning, &format!("audio: no output device ({}), running silent", e));
                SystemComponentDefaultAudio::new_silent()
            }
        }
    }
    /// Never opens a device: for headless runs and tests. Sounds advance by `SysRecordTime::unscaled_delta_time`.
    pub fn new_silent() -> Box<SystemComponentDefaultAudio> {
        let settings = AudioManagerSettings::<MockBackend> {
            capacities: capacities(),
            internal_buffer_size: SILENT_FRAMES_PER_PROCESS,
            backend_settings: MockBackendSettings { sample_rate: SILENT_SAMPLE_RATE },
            ..Default::default()
        };
        let manager = AudioManager::<MockBackend>::new(settings).expect("the silent audio backend cannot fail to start");
        Box::new(SystemComponentDefaultAudio {
            mixer: Box::new(AudioMixer::new(manager, SILENT_FRAMES_PER_PROCESS)),
            silent: true,
        })
    }
    pub fn is_silent(&self) -> bool {
        self.silent
    }
    pub fn voice_count(&self) -> usize {
        self.mixer.voice_count()
    }
}
impl PluginCommon for SystemComponentDefaultAudio {
    fn name(&self) -> String {
        "Audio".to_owned()
    }
    fn order(&self) -> i32 {
        // after gameplay has queued this frame's sounds
        6000
    }
    fn init(&mut self, ledgers: &mut Vec<Ledger>) {
        for ledger in ledgers {
            ledger.write::<SysRecordAudioMixer>(|m| m.master_volume = 1.0);
        }
    }
    fn tick(&mut self, ledgers: &mut Vec<Ledger>, _: &mut Vec<Nerve>) {
        let dt = ledgers
            .first()
            .map(|l| l.read::<SysRecordTime>().unscaled_delta_time as f64)
            .unwrap_or(0.0);
        self.mixer.tick(ledgers, dt);
    }
}
fn capacities() -> Capacities {
    Capacities { sub_track_capacity: 4096, ..Default::default() }
}
