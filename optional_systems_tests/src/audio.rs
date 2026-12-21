#[cfg(test)]
mod tests {
    use curio_core::{CurioNetwork, CurioNetworkParticipant, Ledger, NetworkModes, Vector3};
    use ext_audio::{AudioCommand, AudioGroupAsset, AudioGroupEntry, AudioGroupPicker, AudioHandle, AudioPickMode, AudioSource, AudioState, ExtensionsLedger, Sound, SoundPosition, SoundSource, SysRecordAudio, SysRecordAudioMixer};
    use gameplay::form_guid::FormGuid;
    use gameplay::traits::field_override::FieldOverride;

    fn ledger() -> Ledger {
        Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(1, NetworkModes::LocalPeer)], 0))
    }
    /// Cycles through `values` forever, standing in for random rolls.
    fn rolls(values: &'static [f32]) -> impl FnMut() -> f32 {
        let mut i = 0;
        move || {
            let v = values[i % values.len()];
            i += 1;
            v
        }
    }
    fn group(pick: AudioPickMode, weights: &[f32]) -> AudioGroupAsset {
        AudioGroupAsset::new(
            weights
                .iter()
                .enumerate()
                .map(|(i, w)| AudioGroupEntry::new(i as i16 + 1, *w))
                .collect(),
            pick,
        )
    }

    // ---------- Sound ----------

    #[test]
    fn sound_defaults_are_a_2d_one_shot_at_full_volume() {
        let s = Sound::clip(5);
        assert_eq!(s.source, SoundSource::Clip(5));
        assert!(!s.looping);
        assert_eq!((s.volume, s.pitch, s.pan), (1.0, 1.0, 0.0));
        assert_eq!(s.position, SoundPosition::Flat);
        assert!(!s.is_spatial());
        assert!(s.bus.is_empty());
    }

    #[test]
    fn sound_builder_sets_every_field() {
        let s = Sound::group(9)
            .looping()
            .volume(0.5)
            .pitch(1.5)
            .pan(-0.5)
            .bus("music")
            .at(Vector3::new(1.0, 2.0, 3.0))
            .distances(2.0, 20.0)
            .fade_in(0.3);
        assert_eq!(s.source, SoundSource::Group(9));
        assert!(s.looping && s.is_spatial());
        assert_eq!((s.volume, s.pitch, s.pan, s.min_distance, s.max_distance, s.fade_in), (0.5, 1.5, -0.5, 2.0, 20.0, 0.3));
        assert_eq!(s.bus, "music");
        assert_eq!(s.position, SoundPosition::At(Vector3::new(1.0, 2.0, 3.0)));
    }

    // ---------- SysRecordAudio ----------

    #[test]
    fn play_queues_a_command_and_a_playing_voice() {
        let mut a = SysRecordAudio::default();
        let h = a.play(Sound::clip(1));
        assert_eq!(a.state(h), AudioState::Playing);
        assert_eq!(a.commands, vec![AudioCommand::Play { handle: h, sound: Sound::clip(1) }]);
    }

    #[test]
    fn handles_are_unique() {
        let mut a = SysRecordAudio::default();
        let h1 = a.play(Sound::clip(1));
        let h2 = a.play(Sound::clip(1));
        assert_ne!(h1, h2);
    }

    #[test]
    fn three_d_sound_at_a_point_has_its_position_and_follow_waits() {
        let mut a = SysRecordAudio::default();
        let at = a.play(Sound::clip(1).at(Vector3::new(1.0, 0.0, 0.0)));
        let mut follow = Sound::clip(1);
        follow.position = SoundPosition::Follow(FormGuid::from_u128(3));
        let f = a.play(follow);
        assert_eq!(a.voice(at).unwrap().position, Some(Vector3::new(1.0, 0.0, 0.0)));
        assert_eq!(a.voice(f).unwrap().position, None);
    }

    #[test]
    fn pause_resume_stop_move_through_states() {
        let mut a = SysRecordAudio::default();
        let h = a.play(Sound::clip(1));
        a.pause(h, 0.0);
        assert_eq!(a.state(h), AudioState::Paused);
        a.resume(h, 0.0);
        assert_eq!(a.state(h), AudioState::Playing);
        a.stop(h, 0.5);
        assert_eq!(a.state(h), AudioState::Stopped);
        assert_eq!(a.commands.last(), Some(&AudioCommand::Stop { handle: h, fade: 0.5 }));
    }

    #[test]
    fn commands_that_do_nothing_are_not_queued() {
        let mut a = SysRecordAudio::default();
        let h = a.play(Sound::clip(1));
        a.resume(h, 0.0); // already playing
        a.stop(h, 0.0);
        a.pause(h, 0.0); // already stopped
        a.stop(h, 0.0);
        a.pause(AudioHandle(999), 0.0);
        assert_eq!(a.commands.len(), 2);
    }

    #[test]
    fn unknown_handle_reads_stopped() {
        let a = SysRecordAudio::default();
        assert_eq!(a.state(AudioHandle(42)), AudioState::Stopped);
    }

    #[test]
    fn set_volume_updates_the_voice() {
        let mut a = SysRecordAudio::default();
        let h = a.play(Sound::clip(1));
        a.set_volume(h, 0.25, 0.0);
        assert_eq!(a.voice(h).unwrap().sound.volume, 0.25);
        assert!(matches!(a.commands.last(), Some(AudioCommand::SetVolume { volume, .. }) if *volume == 0.25));
    }

    // ---------- ledger.audio() ----------

    #[test]
    fn ledger_audio_plays_pauses_and_stops() {
        let mut l = ledger();
        let h = l.audio().play(Sound::clip(7).looping());
        assert!(l.audio().is_playing(h));
        l.audio().pause(h);
        assert_eq!(l.audio().state(h), AudioState::Paused);
        l.audio().resume(h);
        assert_eq!(l.audio().state(h), AudioState::Playing);
        l.audio().stop(h);
        assert_eq!(l.audio().state(h), AudioState::Stopped);
        assert_eq!(l.read::<SysRecordAudio>().commands.len(), 4);
    }

    #[test]
    fn ledger_audio_sets_mixer_volumes() {
        let mut l = ledger();
        l.audio().set_master_volume(0.5);
        l.audio().set_bus_volume("music", 0.2);
        let m = l.read::<SysRecordAudioMixer>();
        assert_eq!(m.master_gain(), 0.5);
        assert_eq!(m.bus_gain("music"), 0.2);
    }

    // ---------- SysRecordAudioMixer ----------

    #[test]
    fn unknown_and_empty_buses_play_at_full_volume() {
        let m = SysRecordAudioMixer::default();
        assert_eq!(m.bus_gain(""), 1.0);
        assert_eq!(m.bus_gain("nope"), 1.0);
    }

    #[test]
    fn muting_silences_without_losing_volume() {
        let mut m = SysRecordAudioMixer { master_volume: 0.8, ..Default::default() };
        m.set_bus_volume("sfx", 0.6);
        m.set_bus_muted("sfx", true);
        m.muted = true;
        assert_eq!((m.master_gain(), m.bus_gain("sfx")), (0.0, 0.0));
        m.set_bus_muted("sfx", false);
        m.muted = false;
        assert_eq!((m.master_gain(), m.bus_gain("sfx")), (0.8, 0.6));
        assert_eq!(m.buses.len(), 1);
    }

    // ---------- AudioGroupAsset ----------

    #[test]
    fn group_yaml_parses_with_defaults() {
        let g = AudioGroupAsset::parse("clips:\n  - clip: 10\n  - clip: 11\n    weight: 3\n").unwrap();
        assert_eq!(g.clips, vec![AudioGroupEntry::new(10, 1.0), AudioGroupEntry::new(11, 3.0)]);
        assert_eq!(g.pick, AudioPickMode::Random);
        assert_eq!((g.volume, g.pitch), ([1.0, 1.0], [1.0, 1.0]));
    }

    #[test]
    fn group_yaml_parses_every_field() {
        let g = AudioGroupAsset::parse("pick: random_no_repeat\nvolume: [0.8, 1.0]\npitch: [0.9, 1.1]\nclips:\n  - clip: 1\n").unwrap();
        assert_eq!(g.pick, AudioPickMode::RandomNoRepeat);
        assert_eq!((g.volume, g.pitch), ([0.8, 1.0], [0.9, 1.1]));
        assert_eq!(
            AudioGroupAsset::parse("pick: shuffle\nclips: []\n")
                .unwrap()
                .pick,
            AudioPickMode::Shuffle
        );
    }

    #[test]
    fn bad_group_yaml_is_an_error() {
        assert!(AudioGroupAsset::parse("pick: sometimes\nclips: []\n").is_err());
        assert!(AudioGroupAsset::parse("nonsense").is_err());
    }

    // ---------- AudioGroupPicker ----------

    #[test]
    fn empty_group_picks_nothing() {
        let mut p = AudioGroupPicker::new();
        assert_eq!(p.pick(&group(AudioPickMode::Random, &[]), &mut rolls(&[0.5])), None);
    }

    #[test]
    fn random_follows_weights() {
        let g = group(AudioPickMode::Random, &[1.0, 3.0]);
        let mut p = AudioGroupPicker::new();
        // total 4: rolls below 0.25 land on clip 1, the rest on clip 2
        assert_eq!(p.pick(&g, &mut rolls(&[0.1])), Some(1));
        assert_eq!(p.pick(&g, &mut rolls(&[0.3])), Some(2));
        assert_eq!(p.pick(&g, &mut rolls(&[0.99])), Some(2));
    }

    #[test]
    fn random_may_repeat() {
        let g = group(AudioPickMode::Random, &[1.0, 1.0]);
        let mut p = AudioGroupPicker::new();
        assert_eq!(p.pick(&g, &mut rolls(&[0.1])), Some(1));
        assert_eq!(p.pick(&g, &mut rolls(&[0.1])), Some(1));
    }

    #[test]
    fn zero_weight_clips_are_never_picked() {
        let g = group(AudioPickMode::Random, &[0.0, 1.0, 0.0]);
        let mut p = AudioGroupPicker::new();
        for r in [0.0, 0.3, 0.6, 0.99] {
            let mut roll = move || r;
            assert_eq!(p.pick(&g, &mut roll), Some(2));
        }
    }

    #[test]
    fn all_zero_weights_pick_evenly() {
        let g = group(AudioPickMode::Random, &[0.0, 0.0]);
        let mut p = AudioGroupPicker::new();
        assert_eq!(p.pick(&g, &mut rolls(&[0.1])), Some(1));
        assert_eq!(p.pick(&g, &mut rolls(&[0.9])), Some(2));
    }

    #[test]
    fn no_repeat_never_picks_the_same_clip_twice_in_a_row() {
        let g = group(AudioPickMode::RandomNoRepeat, &[1.0, 1.0, 1.0]);
        let mut p = AudioGroupPicker::new();
        let mut roll = rolls(&[0.0, 0.0, 0.5, 0.99, 0.0, 0.3]);
        let mut last = None;
        for _ in 0..30 {
            let clip = p.pick(&g, &mut roll);
            assert_ne!(clip, last);
            last = clip;
        }
    }

    #[test]
    fn no_repeat_with_one_clip_repeats_it() {
        let g = group(AudioPickMode::RandomNoRepeat, &[1.0]);
        let mut p = AudioGroupPicker::new();
        assert_eq!(p.pick(&g, &mut rolls(&[0.5])), Some(1));
        assert_eq!(p.pick(&g, &mut rolls(&[0.5])), Some(1));
    }

    #[test]
    fn shuffle_plays_every_clip_once_per_round() {
        let g = group(AudioPickMode::Shuffle, &[1.0, 1.0, 1.0, 1.0]);
        let mut p = AudioGroupPicker::new();
        let mut roll = rolls(&[0.7, 0.2, 0.9, 0.4, 0.1]);
        for _ in 0..3 {
            let mut round: Vec<i16> = (0..4).map(|_| p.pick(&g, &mut roll).unwrap()).collect();
            round.sort();
            assert_eq!(round, vec![1, 2, 3, 4]);
        }
    }

    #[test]
    fn shuffle_does_not_repeat_across_rounds() {
        let g = group(AudioPickMode::Shuffle, &[1.0, 1.0]);
        let mut p = AudioGroupPicker::new();
        let mut roll = rolls(&[0.0, 0.99, 0.5]);
        let mut last = None;
        for _ in 0..20 {
            let clip = p.pick(&g, &mut roll);
            assert_ne!(clip, last);
            last = clip;
        }
    }

    #[test]
    fn roll_range_spans_min_to_max() {
        assert_eq!(AudioGroupPicker::roll_range([0.5, 1.5], &mut || 0.0), 0.5);
        assert_eq!(AudioGroupPicker::roll_range([0.5, 1.5], &mut || 0.5), 1.0);
        assert_eq!(AudioGroupPicker::roll_range([1.0, 1.0], &mut || 0.7), 1.0);
    }

    // ---------- AudioSource ----------

    #[test]
    fn source_builder_and_defaults() {
        let s = AudioSource::builder()
            .group(4)
            .looping(true)
            .play_on_spawn(true)
            .build();
        assert_eq!(s.sound, Some(SoundSource::Group(4)));
        assert!(s.looping && s.play_on_spawn && s.is_spatial());
        let sound = s.to_sound(FormGuid::from_u128(12)).unwrap();
        assert_eq!((sound.volume, sound.pitch, sound.min_distance, sound.max_distance), (1.0, 1.0, 1.0, 50.0));
        assert_eq!(sound.position, SoundPosition::Follow(FormGuid::from_u128(12)));
    }

    #[test]
    fn source_without_a_sound_makes_none() {
        assert!(AudioSource::default()
            .to_sound(FormGuid::from_u128(1))
            .is_none());
    }

    #[test]
    fn flat_source_makes_a_2d_sound() {
        let s = AudioSource::builder()
            .clip(3)
            .spatial(false)
            .volume(0.4)
            .pitch(2.0)
            .bus("ui")
            .build();
        let sound = s.to_sound(FormGuid::from_u128(1)).unwrap();
        assert!(!sound.is_spatial());
        assert_eq!((sound.volume, sound.pitch), (0.4, 2.0));
        assert_eq!(sound.bus, "ui");
    }

    #[test]
    fn source_apply_reads_composition_fields() {
        let mut s = AudioSource::default();
        for (field, value) in [
            ("clip", "15"),
            ("play_on_spawn", "true"),
            ("looping", "true"),
            ("spatial", "false"),
            ("volume", "0.5"),
            ("pitch", "0.8"),
            ("min_distance", "2"),
            ("max_distance", "30"),
            ("bus", "sfx"),
        ] {
            s.apply(field, value);
        }
        assert_eq!(s.sound, Some(SoundSource::Clip(15)));
        assert!(s.play_on_spawn && s.looping && !s.is_spatial());
        assert_eq!((s.volume, s.pitch, s.min_distance, s.max_distance), (Some(0.5), Some(0.8), Some(2.0), Some(30.0)));
        assert_eq!(s.bus, "sfx");
        s.apply("group", "16");
        assert_eq!(s.sound, Some(SoundSource::Group(16)));
    }

    #[test]
    fn source_apply_bad_value_keeps_current() {
        let mut s = AudioSource::builder().clip(3).volume(0.7).build();
        s.apply("clip", "loud");
        s.apply("volume", "very");
        assert_eq!(s.sound, Some(SoundSource::Clip(3)));
        assert_eq!(s.volume, Some(0.7));
    }

    #[test]
    fn source_get_state_reports_resolved_values() {
        let s = AudioSource::builder().group(8).build();
        let state = s.get_state();
        let get = |name: &str| {
            state
                .iter()
                .find(|f| f.field_name == name)
                .unwrap()
                .data
                .clone()
        };
        assert_eq!(get("group"), serde_json::json!(8));
        assert_eq!(get("clip"), serde_json::Value::Null);
        assert_eq!(get("volume"), serde_json::json!(1.0));
        assert_eq!(get("spatial"), serde_json::json!(true));
    }

    #[test]
    fn source_control_calls_queue_a_request() {
        let mut s = AudioSource::builder().clip(1).build();
        s.play();
        assert_eq!(s.request, Some(ext_audio::AudioSourceRequest::Play));
        s.stop();
        assert_eq!(s.request, Some(ext_audio::AudioSourceRequest::Stop));
    }
}

#[cfg(test)]
mod habits {
    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, Nerve, NetworkModes, Services, Severity, Vector3};
    use ext_audio::{AudioListener, AudioSource, AudioState, ExtensionsLedger, Sound, SoundPosition, SysRecordAudio};
    use gameplay::{built_in::facet::transform::transform3d::update_transform3d, context_3d::Context3D, form::Form, traits::habit::Habit};

    // the ledger and context log through the Services singleton
    fn stand_up_services() {
        static SERVICES: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let null_void: *const () = std::ptr::null();
            let services: *mut Services = Box::into_raw(Box::new(Services {
                logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
                assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
                gpu: Gpu {
                    device: null_void,
                    queue: null_void,
                    capture_texture: null_void,
                    capture_width: 0,
                    capture_height: 0,
                },
                fixed_delta_time: 0.0,
            }));
            Services::set(services);
            true
        });
        assert!(*SERVICES);
    }
    struct World {
        context: Context3D,
        ledger: Ledger,
        nerve: Nerve,
    }
    fn world() -> World {
        stand_up_services();
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(1, NetworkModes::LocalPeer)], 0);
        World {
            context: Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new()))),
            ledger: Ledger::new(network.clone()),
            nerve: Nerve::new(network),
        }
    }
    /// One frame: world matrices, then the source habit, then the position habit.
    fn tick(w: &mut World) {
        update_transform3d(&mut w.context);
        ext_audio::habit::update_audio_sources::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        ext_audio::habit::update_audio_positions::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
    }
    /// One frame in the game's order: ctor-registered habits run before the transform walk.
    fn tick_game_order(w: &mut World) {
        ext_audio::habit::update_audio_sources::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        ext_audio::habit::update_audio_positions::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        update_transform3d(&mut w.context);
    }
    fn source_form(w: &mut World, source: AudioSource) -> Form {
        w.context
            .spawner("speaker")
            .position(2.0, 0.0, 5.0)
            .facet(source)
            .spawn()
    }
    fn handle(form: &Form) -> Option<ext_audio::AudioHandle> {
        form.get_facet::<AudioSource>().unwrap().handle
    }

    #[test]
    fn play_on_spawn_starts_a_3d_sound_that_follows_the_form() {
        let mut w = world();
        let form = source_form(&mut w, AudioSource::builder().clip(1).play_on_spawn(true).build());
        tick(&mut w);
        let h = handle(&form).expect("source did not start");
        let audio = w.ledger.read::<SysRecordAudio>();
        let voice = audio.voice(h).unwrap();
        assert_eq!(voice.state, AudioState::Playing);
        assert_eq!(voice.sound.position, SoundPosition::Follow(form.instance_id()));
        assert_eq!(voice.position, Some(Vector3::new(2.0, 0.0, 5.0)));
    }

    #[test]
    fn source_without_play_on_spawn_waits_for_play() {
        let mut w = world();
        let form = source_form(&mut w, AudioSource::builder().clip(1).build());
        tick(&mut w);
        assert!(handle(&form).is_none());
        form.edit_facet::<AudioSource>(|s| s.play());
        tick(&mut w);
        assert!(handle(&form).is_some());
    }

    #[test]
    fn source_pause_resume_and_stop() {
        let mut w = world();
        let form = source_form(
            &mut w,
            AudioSource::builder()
                .clip(1)
                .looping(true)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let h = handle(&form).unwrap();
        form.edit_facet::<AudioSource>(|s| s.pause());
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Paused);
        form.edit_facet::<AudioSource>(|s| s.resume());
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Playing);
        form.edit_facet::<AudioSource>(|s| s.stop());
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Stopped);
        assert!(handle(&form).is_none());
    }

    #[test]
    fn play_again_restarts_the_source() {
        let mut w = world();
        let form = source_form(&mut w, AudioSource::builder().clip(1).play_on_spawn(true).build());
        tick(&mut w);
        let first = handle(&form).unwrap();
        form.edit_facet::<AudioSource>(|s| s.play());
        tick(&mut w);
        let second = handle(&form).unwrap();
        assert_ne!(first, second);
        assert_eq!(w.ledger.audio().state(first), AudioState::Stopped);
    }

    #[test]
    fn flat_source_has_no_position() {
        let mut w = world();
        let form = source_form(
            &mut w,
            AudioSource::builder()
                .clip(1)
                .spatial(false)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let h = handle(&form).unwrap();
        assert_eq!(w.ledger.read::<SysRecordAudio>().voice(h).unwrap().position, None);
    }

    #[test]
    fn disabling_the_form_pauses_and_enabling_resumes() {
        let mut w = world();
        let mut form = source_form(
            &mut w,
            AudioSource::builder()
                .clip(1)
                .looping(true)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let h = handle(&form).unwrap();
        form.set_enabled(false);
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Paused);
        form.set_enabled(true);
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Playing);
    }

    #[test]
    fn source_on_a_disabled_form_does_not_start_until_enabled() {
        let mut w = world();
        let mut form = source_form(&mut w, AudioSource::builder().clip(1).play_on_spawn(true).build());
        form.set_enabled(false);
        tick(&mut w);
        assert!(handle(&form).is_none());
        form.set_enabled(true);
        tick(&mut w);
        assert!(handle(&form).is_some());
    }

    #[test]
    fn follow_sound_moves_with_its_form() {
        let mut w = world();
        let form = w.context.spawner("mover").position(1.0, 0.0, 0.0).spawn();
        let h = w.ledger.audio().play(Sound::clip(1).follow(&form));
        tick(&mut w);
        assert_eq!(w.ledger.read::<SysRecordAudio>().voice(h).unwrap().position, Some(Vector3::new(1.0, 0.0, 0.0)));
        form.edit_facet::<gameplay::built_in::facet::transform::transform3d::Transform3D>(|t| t.position = Vector3::new(4.0, 0.0, 0.0));
        tick(&mut w);
        assert_eq!(w.ledger.read::<SysRecordAudio>().voice(h).unwrap().position, Some(Vector3::new(4.0, 0.0, 0.0)));
    }

    #[test]
    fn follow_sound_stops_when_its_form_is_destroyed() {
        let mut w = world();
        let form = w.context.spawner("mover").spawn();
        let h = w
            .ledger
            .audio()
            .play(Sound::clip(1).looping().follow(&form));
        tick(&mut w);
        form.destroy();
        tick(&mut w);
        assert_eq!(w.ledger.audio().state(h), AudioState::Stopped);
    }

    #[test]
    fn listener_follows_an_audio_listener_facet() {
        let mut w = world();
        w.context
            .spawner("ears")
            .position(0.0, 3.0, -2.0)
            .facet(AudioListener::new())
            .spawn();
        tick(&mut w);
        assert_eq!(w.ledger.read::<SysRecordAudio>().listener_position, Vector3::new(0.0, 3.0, -2.0));
    }

    #[test]
    fn listener_falls_back_to_the_camera() {
        let mut w = world();
        w.ledger
            .write::<camera::SysRecordCamera>(|c| c.cameras.position = Vector3::new(7.0, 1.0, 0.0));
        tick(&mut w);
        assert_eq!(w.ledger.read::<SysRecordAudio>().listener_position, Vector3::new(7.0, 1.0, 0.0));
    }

    #[test]
    fn sound_on_a_new_form_starts_at_the_form_before_the_transform_walk() {
        let mut w = world();
        let form = w
            .context
            .spawner("speaker")
            .position(10.0, 0.0, 20.0)
            .facet(AudioSource::builder().clip(1).play_on_spawn(true).build())
            .spawn();
        tick_game_order(&mut w);
        let h = handle(&form).unwrap();
        assert_eq!(w.ledger.read::<SysRecordAudio>().voice(h).unwrap().position, Some(Vector3::new(10.0, 0.0, 20.0)));
    }

    #[test]
    fn follow_sound_uses_this_ticks_move_before_the_transform_walk() {
        let mut w = world();
        let form = w.context.spawner("mover").position(1.0, 0.0, 0.0).spawn();
        let h = w.ledger.audio().play(Sound::clip(1).follow(&form));
        tick_game_order(&mut w);
        form.edit_facet::<gameplay::built_in::facet::transform::transform3d::Transform3D>(|t| t.position = Vector3::new(4.0, 0.0, 0.0));
        tick_game_order(&mut w);
        assert_eq!(w.ledger.read::<SysRecordAudio>().voice(h).unwrap().position, Some(Vector3::new(4.0, 0.0, 0.0)));
    }

    #[test]
    fn follow_sound_on_a_child_uses_its_world_position_before_the_transform_walk() {
        let mut w = world();
        let parent = w.context.spawner("body").position(10.0, 0.0, 0.0).spawn();
        let child = w.context.spawner("mouth").position(1.0, 2.0, 0.0).spawn();
        child.set_parent(Some(parent.clone()));
        let h = w.ledger.audio().play(Sound::clip(1).follow(&child));
        tick_game_order(&mut w);
        let position = w
            .ledger
            .read::<SysRecordAudio>()
            .voice(h)
            .unwrap()
            .position
            .unwrap();
        assert!((position - Vector3::new(11.0, 2.0, 0.0)).magnitude() < 0.0001, "{:?}", position);
    }

    #[test]
    fn listener_uses_its_world_position_before_the_transform_walk() {
        let mut w = world();
        let parent = w.context.spawner("body").position(0.0, 0.0, 5.0).spawn();
        let ears = w
            .context
            .spawner("ears")
            .position(0.0, 3.0, -2.0)
            .facet(AudioListener::new())
            .spawn();
        ears.set_parent(Some(parent.clone()));
        tick_game_order(&mut w);
        let position = w.ledger.read::<SysRecordAudio>().listener_position;
        assert!((position - Vector3::new(0.0, 3.0, 3.0)).magnitude() < 0.0001, "{:?}", position);
    }
}
