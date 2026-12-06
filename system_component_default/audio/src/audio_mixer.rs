use crate::{ActiveVoice, AudioBackendPump, AudioMixerCommon, InstanceTracks, PickedClip};
use curio_core::{Assets, Ledger, NetworkModes, Quaternion, Random, Severity, Vector3};
use ext_audio::{AudioClipAsset, AudioCommand, AudioGroupAsset, AudioGroupPicker, AudioHandle, AudioState, Sound, SoundSource, SysRecordAudio, SysRecordAudioMixer};
use kira::{
    AudioManager, Decibels, StartTime, Tween,
    sound::static_sound::{StaticSoundData, StaticSoundHandle},
    track::{SpatialTrackBuilder, SpatialTrackHandle, TrackBuilder, TrackHandle},
};
use std::{collections::HashMap, io::Cursor, time::Duration};

const TRACK_CAPACITY: usize = 1024;

/// Plays every peer instance's `SysRecordAudio` through one kira `AudioManager`. Hosts are drained and never make sound.
pub struct AudioMixer<B: AudioBackendPump> {
    manager: AudioManager<B>,
    frames_per_process: usize,
    carry: f64,
    instances: Vec<Option<InstanceTracks>>,
    clips: HashMap<i16, Option<StaticSoundData>>,
    pickers: HashMap<i16, AudioGroupPicker>,
    voices: HashMap<(usize, AudioHandle), ActiveVoice>,
    /// 3D sounds waiting for their first position (a Form that the follow habit has not placed yet).
    pending: Vec<(usize, AudioHandle, Sound)>,
}
impl<B: AudioBackendPump> AudioMixer<B> {
    pub fn new(manager: AudioManager<B>, frames_per_process: usize) -> AudioMixer<B> {
        AudioMixer {
            manager,
            frames_per_process,
            carry: 0.0,
            instances: Vec::new(),
            clips: HashMap::new(),
            pickers: HashMap::new(),
            voices: HashMap::new(),
            pending: Vec::new(),
        }
    }
}
impl<B: AudioBackendPump> AudioMixerCommon for AudioMixer<B> {
    fn tick(&mut self, ledgers: &mut Vec<Ledger>, dt: f64) {
        let lookahead = (dt * 3.0).max(0.1);
        for (i, ledger) in ledgers.iter_mut().enumerate() {
            let mut commands = Vec::new();
            ledger.write::<SysRecordAudio>(|a| commands = std::mem::take(&mut a.commands));
            if !NetworkModes::all_peer().contains(&ledger.network.me().mode) {
                ledger.write::<SysRecordAudio>(|a| a.voices.clear());
                continue;
            }
            if !self.ensure_instance(i, ledger) {
                continue;
            }
            self.apply_instance(i, ledger);

            let waiting: Vec<(AudioHandle, Sound)> = self.take_pending(i);
            for (handle, sound) in waiting {
                self.start(i, handle, sound, ledger);
            }
            for command in commands {
                self.apply(i, command, ledger);
            }
            self.update_voices(i, ledger, lookahead);

            let voices = &self.voices;
            let pending = &self.pending;
            ledger.write::<SysRecordAudio>(|a| {
                a.voices
                    .retain(|v| v.state != AudioState::Stopped && (voices.contains_key(&(i, v.handle)) || pending.iter().any(|p| p.0 == i && p.1 == v.handle)));
            });
        }
        // instances that went away take their sounds with them
        let count = ledgers.len();
        self.voices.retain(|(i, _), _| *i < count);
        self.pending.retain(|p| p.0 < count);
        self.instances.truncate(count);

        B::pump(&mut self.manager, dt, &mut self.carry, self.frames_per_process);
    }
    fn voice_count(&self) -> usize {
        self.voices.len()
    }
}
// commands
impl<B: AudioBackendPump> AudioMixer<B> {
    fn apply(&mut self, i: usize, command: AudioCommand, ledger: &Ledger) {
        match command {
            AudioCommand::Play { handle, sound } => self.start(i, handle, sound, ledger),
            AudioCommand::Pause { handle, fade } => {
                if let Some(voice) = self.voices.get_mut(&(i, handle)) {
                    voice.paused = true;
                    voice.current.pause(tween(fade));
                    if let Some(next) = voice.next.as_mut() {
                        next.0.pause(tween(fade));
                    }
                }
            }
            AudioCommand::Resume { handle, fade } => {
                if let Some(voice) = self.voices.get_mut(&(i, handle)) {
                    voice.paused = false;
                    voice.current.resume(tween(fade));
                    if let Some(next) = voice.next.as_mut() {
                        next.0.resume(tween(fade));
                    }
                }
            }
            AudioCommand::Stop { handle, fade } => {
                // a spatial track lives on until its sounds finish, so a fade out is not cut short
                if let Some(mut voice) = self.voices.remove(&(i, handle)) {
                    voice.current.stop(tween(fade));
                    if let Some(mut next) = voice.next.take() {
                        next.0.stop(tween(0.0));
                    }
                }
                self.pending.retain(|p| !(p.0 == i && p.1 == handle));
            }
            AudioCommand::SetVolume { handle, volume, fade } => {
                if let Some(voice) = self.voices.get_mut(&(i, handle)) {
                    voice.sound.volume = volume;
                    voice
                        .current
                        .set_volume(gain_to_db(volume * voice.current_volume_roll), tween(fade));
                    if let Some(next) = voice.next.as_mut() {
                        next.0.set_volume(gain_to_db(volume * next.3), tween(fade));
                    }
                }
            }
        }
    }
    fn start(&mut self, i: usize, handle: AudioHandle, sound: Sound, ledger: &Ledger) {
        let audio = ledger.read::<SysRecordAudio>();
        let Some(record) = audio.voice(handle) else { return };
        if record.state == AudioState::Stopped {
            return;
        }
        let position = record.position;
        let start_paused = record.state == AudioState::Paused;
        if sound.is_spatial() && position.is_none() {
            self.pending.push((i, handle, sound));
            return;
        }
        let Some(picked) = self.pick(&sound, ledger) else { return };
        let duration = picked.data.duration().as_secs_f64();
        let rate = (sound.pitch * picked.pitch_roll).max(0.001) as f64;
        let volume_roll = picked.volume_roll;
        let data = build(&sound, &picked, true);

        let Some(instance) = self.instances.get_mut(i).and_then(|x| x.as_mut()) else { return };
        let mut spatial = match position {
            Some(position) if sound.is_spatial() => {
                let builder = SpatialTrackBuilder::new()
                    .distances((sound.min_distance.max(0.0), sound.max_distance.max(sound.min_distance + 0.001)))
                    .persist_until_sounds_finish(true);
                let listener = instance.listener.id();
                match bus_track(instance, &sound.bus).add_spatial_sub_track(listener, to_kira_position(position), builder) {
                    Ok(track) => Some(track),
                    Err(_) => {
                        ledger.log(Severity::Warning, "audio: too many 3D sounds playing, dropped one");
                        return;
                    }
                }
            }
            _ => None,
        };
        let Some(mut current) = play_on(instance, spatial.as_mut(), &sound.bus, data) else {
            ledger.log(Severity::Warning, "audio: too many sounds playing, dropped one");
            return;
        };
        if start_paused {
            current.pause(tween(0.0));
        }
        self.voices.insert(
            (i, handle),
            ActiveVoice {
                sound,
                current,
                current_duration: duration,
                current_rate: rate,
                current_volume_roll: volume_roll,
                next: None,
                spatial,
                paused: start_paused,
            },
        );
    }
    fn take_pending(&mut self, i: usize) -> Vec<(AudioHandle, Sound)> {
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| p.0 == i);
        self.pending = rest;
        mine.into_iter().map(|(_, h, s)| (h, s)).collect()
    }
}
// per tick upkeep
impl<B: AudioBackendPump> AudioMixer<B> {
    fn update_voices(&mut self, i: usize, ledger: &Ledger, lookahead: f64) {
        let audio = ledger.read::<SysRecordAudio>();
        let keys: Vec<(usize, AudioHandle)> = self.voices.keys().filter(|k| k.0 == i).copied().collect();
        for key in keys {
            // a 3D sound tracks the position the record holds for it
            if let (Some(position), Some(track)) = (audio.voice(key.1).and_then(|r| r.position), self.voices.get_mut(&key).and_then(|v| v.spatial.as_mut())) {
                track.set_position(to_kira_position(position), Tween::default());
            }
            self.queue_next_in_group(key, ledger, lookahead);

            let Some(voice) = self.voices.get_mut(&key) else { continue };
            if voice.current.state() == kira::sound::PlaybackState::Stopped {
                match voice.next.take() {
                    Some((handle, duration, rate, volume_roll)) => {
                        voice.current = handle;
                        voice.current_duration = duration;
                        voice.current_rate = rate;
                        voice.current_volume_roll = volume_roll;
                    }
                    None => {
                        self.voices.remove(&key);
                    }
                }
            }
        }
    }
    /// A looping group starts its next pick so it begins the moment the current clip ends.
    fn queue_next_in_group(&mut self, key: (usize, AudioHandle), ledger: &Ledger, lookahead: f64) {
        let Some(voice) = self.voices.get(&key) else { return };
        if !voice.sound.looping || voice.paused || voice.next.is_some() || !matches!(voice.sound.source, SoundSource::Group(_)) {
            return;
        }
        let remaining = ((voice.current_duration - voice.current.position()) / voice.current_rate).max(0.0);
        if remaining > lookahead {
            return;
        }
        let sound = voice.sound.clone();
        let Some(picked) = self.pick(&sound, ledger) else { return };
        let duration = picked.data.duration().as_secs_f64();
        let rate = (sound.pitch * picked.pitch_roll).max(0.001) as f64;
        let volume_roll = picked.volume_roll;
        let data = build(&sound, &picked, false).start_time(StartTime::Delayed(Duration::from_secs_f64(remaining)));

        let Some(instance) = self.instances.get_mut(key.0).and_then(|x| x.as_mut()) else { return };
        let Some(voice) = self.voices.get_mut(&key) else { return };
        if let Some(handle) = play_on(instance, voice.spatial.as_mut(), &sound.bus, data) {
            voice.next = Some((handle, duration, rate, volume_roll));
        }
    }
    fn ensure_instance(&mut self, i: usize, ledger: &Ledger) -> bool {
        while self.instances.len() <= i {
            self.instances.push(None);
        }
        if self.instances[i].is_some() {
            return true;
        }
        let audio = ledger.read::<SysRecordAudio>();
        let listener = self
            .manager
            .add_listener(to_kira_position(audio.listener_position), to_kira_rotation(audio.listener_rotation));
        let track = self.manager.add_sub_track(
            TrackBuilder::new()
                .sub_track_capacity(TRACK_CAPACITY)
                .sound_capacity(TRACK_CAPACITY),
        );
        match (listener, track) {
            (Ok(listener), Ok(track)) => {
                self.instances[i] = Some(InstanceTracks { listener, track, buses: HashMap::new() });
                true
            }
            _ => {
                ledger.log(Severity::Error, "audio: could not add a listener for this instance; it will be silent");
                false
            }
        }
    }
    /// Pushes this instance's listener and mixer volumes to kira.
    fn apply_instance(&mut self, i: usize, ledger: &Ledger) {
        let audio = ledger.read::<SysRecordAudio>();
        let mixer = ledger.read::<SysRecordAudioMixer>();
        let Some(instance) = self.instances.get_mut(i).and_then(|x| x.as_mut()) else { return };
        instance
            .listener
            .set_position(to_kira_position(audio.listener_position), Tween::default());
        instance
            .listener
            .set_orientation(to_kira_rotation(audio.listener_rotation), Tween::default());
        instance
            .track
            .set_volume(gain_to_db(mixer.master_gain()), Tween::default());
        for bus in &mixer.buses {
            bus_track(instance, &bus.name).set_volume(gain_to_db(mixer.bus_gain(&bus.name)), Tween::default());
        }
    }
    fn pick(&mut self, sound: &Sound, ledger: &Ledger) -> Option<PickedClip> {
        let mut roll = || Random::range_float(0.0, 1.0);
        let (clip, volume_roll, pitch_roll) = match sound.source {
            SoundSource::Clip(uid) => (uid, 1.0, 1.0),
            SoundSource::Group(uid) => {
                let Some(group) = Assets::try_load_asset::<AudioGroupAsset>(&uid) else {
                    ledger.log(Severity::Warning, &format!("audio: no audio group with uid {}", uid));
                    return None;
                };
                let clip = self
                    .pickers
                    .entry(uid)
                    .or_default()
                    .pick(&group, &mut roll)?;
                (clip, AudioGroupPicker::roll_range(group.volume, &mut roll), AudioGroupPicker::roll_range(group.pitch, &mut roll))
            }
        };
        let data = self.clip(clip, ledger)?;
        Some(PickedClip { data, volume_roll, pitch_roll })
    }
    /// Decodes a clip the first time it is asked for; a clip that fails is remembered and warned about once.
    fn clip(&mut self, uid: i16, ledger: &Ledger) -> Option<StaticSoundData> {
        self.clips
            .entry(uid)
            .or_insert_with(|| {
                let Some(asset) = Assets::try_load_asset::<AudioClipAsset>(&uid) else {
                    ledger.log(Severity::Warning, &format!("audio: no audio clip with uid {}", uid));
                    return None;
                };
                match StaticSoundData::from_cursor(Cursor::new(asset.bytes.clone())) {
                    Ok(data) => Some(data),
                    Err(e) => {
                        ledger.log(Severity::Warning, &format!("audio: could not decode clip {}: {}", uid, e));
                        None
                    }
                }
            })
            .clone()
    }
}

fn build(sound: &Sound, picked: &PickedClip, with_fade_in: bool) -> StaticSoundData {
    let mut data = picked
        .data
        .volume(gain_to_db(sound.volume * picked.volume_roll))
        .playback_rate((sound.pitch * picked.pitch_roll).max(0.001) as f64);
    if !sound.is_spatial() {
        data = data.panning(sound.pan.clamp(-1.0, 1.0));
    }
    if sound.looping && matches!(sound.source, SoundSource::Clip(_)) {
        data = data.loop_region(..);
    }
    if with_fade_in && sound.fade_in > 0.0 {
        data = data.fade_in_tween(Some(tween(sound.fade_in)));
    }
    data
}
fn play_on(instance: &mut InstanceTracks, spatial: Option<&mut SpatialTrackHandle>, bus: &str, data: StaticSoundData) -> Option<StaticSoundHandle> {
    match spatial {
        Some(track) => track.play(data).ok(),
        None => bus_track(instance, bus).play(data).ok(),
    }
}
/// The track a bus plays through, made on first use; an empty name is the instance track itself.
fn bus_track<'a>(instance: &'a mut InstanceTracks, bus: &str) -> &'a mut TrackHandle {
    if bus.is_empty() {
        return &mut instance.track;
    }
    if !instance.buses.contains_key(bus) {
        if let Ok(track) = instance.track.add_sub_track(
            TrackBuilder::new()
                .sub_track_capacity(TRACK_CAPACITY)
                .sound_capacity(TRACK_CAPACITY),
        ) {
            instance.buses.insert(bus.to_string(), track);
        } else {
            return &mut instance.track;
        }
    }
    instance.buses.get_mut(bus).unwrap()
}
fn tween(seconds: f32) -> Tween {
    Tween {
        duration: Duration::from_secs_f32(seconds.max(0.0)),
        ..Default::default()
    }
}
/// Linear gain to decibels, with anything at or below kira's silence floor as silence.
pub fn gain_to_db(gain: f32) -> Decibels {
    if gain <= 0.001 { Decibels::SILENCE } else { Decibels((20.0 * gain.log10()).max(Decibels::SILENCE.0)) }
}
// Curio's axes (right -X, forward +Z) are kira's (right +X, forward -Z) turned half way round Y.
fn to_kira_position(v: Vector3) -> mint::Vector3<f32> {
    mint::Vector3 { x: -v.x, y: v.y, z: -v.z }
}
fn to_kira_rotation(q: Quaternion) -> mint::Quaternion<f32> {
    if q.x == 0.0 && q.y == 0.0 && q.z == 0.0 && q.w == 0.0 {
        return mint::Quaternion { v: mint::Vector3 { x: 0.0, y: 0.0, z: 0.0 }, s: 1.0 };
    }
    mint::Quaternion { v: mint::Vector3 { x: -q.x, y: q.y, z: -q.z }, s: q.w }
}
