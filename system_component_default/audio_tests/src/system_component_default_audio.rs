#[cfg(test)]
mod tests {
    use crate::support::{CLIP_BROKEN, CLIP_LONG, CLIP_SHORT, GROUP_SHORT, plugin_with, run, setup};
    use curio_core::{NetworkModes, Vector3};
    use ext_audio::{AudioState, ExtensionsLedger, Sound, SysRecordAudio, SysRecordAudioMixer};
    use gameplay::form_guid::FormGuid;

    const PEER: NetworkModes = NetworkModes::LocalPeer;

    #[test]
    fn init_sets_master_volume_to_one() {
        let _g = setup();
        let (_plugin, ledgers) = plugin_with(&[PEER]);
        assert_eq!(ledgers[0].read::<SysRecordAudioMixer>().master_volume, 1.0);
    }

    #[test]
    fn silent_plugin_reports_silent() {
        let _g = setup();
        let (plugin, _) = plugin_with(&[PEER]);
        assert!(plugin.is_silent());
    }

    #[test]
    fn one_shot_plays_then_stops_when_finished() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_SHORT));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(plugin.voice_count(), 1);

        run(&mut plugin, &mut ledgers, 0.05, 8);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
        assert_eq!(plugin.voice_count(), 0);
        assert!(ledgers[0].read::<SysRecordAudio>().voices.is_empty());
    }

    #[test]
    fn commands_are_drained_each_tick() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        ledgers[0].audio().play(Sound::clip(CLIP_SHORT));
        run(&mut plugin, &mut ledgers, 0.01, 1);
        assert!(ledgers[0].read::<SysRecordAudio>().commands.is_empty());
    }

    #[test]
    fn paused_sound_holds_its_place_and_finishes_after_resume() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_SHORT));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        ledgers[0].audio().pause(h);
        run(&mut plugin, &mut ledgers, 0.05, 20);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Paused);
        assert_eq!(plugin.voice_count(), 1);

        ledgers[0].audio().resume(h);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        run(&mut plugin, &mut ledgers, 0.05, 8);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
    }

    #[test]
    fn stop_ends_a_sound_at_once() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_LONG).looping());
        run(&mut plugin, &mut ledgers, 0.05, 2);
        ledgers[0].audio().stop(h);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 0);
    }

    #[test]
    fn stop_before_the_first_tick_never_plays() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_LONG));
        ledgers[0].audio().stop(h);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 0);
        assert!(ledgers[0].read::<SysRecordAudio>().voices.is_empty());
    }

    #[test]
    fn looping_clip_keeps_playing_past_its_length() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_SHORT).looping());
        run(&mut plugin, &mut ledgers, 0.05, 30);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(plugin.voice_count(), 1);
    }

    #[test]
    fn one_shot_group_plays_one_clip_then_stops() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::group(GROUP_SHORT));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        run(&mut plugin, &mut ledgers, 0.05, 8);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
    }

    #[test]
    fn looping_group_picks_again_and_keeps_playing() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::group(GROUP_SHORT).looping());
        // each clip is 0.2s, so this runs through several picks
        run(&mut plugin, &mut ledgers, 0.05, 30);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(plugin.voice_count(), 1);
        ledgers[0].audio().stop(h);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 0);
    }

    #[test]
    fn paused_looping_group_does_not_advance() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::group(GROUP_SHORT).looping());
        run(&mut plugin, &mut ledgers, 0.05, 1);
        ledgers[0].audio().pause(h);
        run(&mut plugin, &mut ledgers, 0.05, 30);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Paused);
        assert_eq!(plugin.voice_count(), 1);
    }

    #[test]
    fn three_d_sound_at_a_position_plays() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(
            Sound::clip(CLIP_SHORT)
                .at(Vector3::new(3.0, 0.0, 4.0))
                .distances(1.0, 10.0),
        );
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(plugin.voice_count(), 1);
        run(&mut plugin, &mut ledgers, 0.05, 8);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
    }

    #[test]
    fn follow_sound_waits_for_its_first_position() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let mut sound = Sound::clip(CLIP_SHORT);
        sound.position = ext_audio::SoundPosition::Follow(FormGuid::from_u128(77));
        let h = ledgers[0].audio().play(sound);
        run(&mut plugin, &mut ledgers, 0.05, 3);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(plugin.voice_count(), 0);

        ledgers[0].write::<SysRecordAudio>(|a| {
            a.voices
                .iter_mut()
                .for_each(|v| v.position = Some(Vector3::new(1.0, 0.0, 0.0)))
        });
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 1);
    }

    #[test]
    fn host_instances_never_make_sound() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[NetworkModes::LocalHost]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_SHORT));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 0);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
        assert!(ledgers[0].read::<SysRecordAudio>().commands.is_empty());
    }

    #[test]
    fn each_peer_instance_plays_its_own_sounds() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER, PEER, NetworkModes::LocalHost]);
        ledgers[0].audio().play(Sound::clip(CLIP_LONG));
        ledgers[1]
            .audio()
            .play(Sound::clip(CLIP_LONG).at(Vector3::zero()));
        ledgers[2].audio().play(Sound::clip(CLIP_LONG));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(plugin.voice_count(), 2);
    }

    #[test]
    fn missing_clip_is_dropped_without_panicking() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(-12345));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
        assert_eq!(plugin.voice_count(), 0);
    }

    #[test]
    fn undecodable_clip_is_dropped_without_panicking() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_BROKEN));
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Stopped);
    }

    #[test]
    fn set_volume_and_bus_keep_a_sound_playing() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_LONG).bus("sfx"));
        ledgers[0].audio().set_bus_volume("sfx", 0.5);
        ledgers[0].audio().set_master_volume(0.25);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        ledgers[0].audio().set_volume(h, 0.1);
        run(&mut plugin, &mut ledgers, 0.05, 1);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Playing);
        assert_eq!(ledgers[0].read::<SysRecordAudioMixer>().bus_gain("sfx"), 0.5);
    }

    #[test]
    fn sound_played_paused_before_first_tick_starts_paused() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].audio().play(Sound::clip(CLIP_SHORT));
        ledgers[0].audio().pause(h);
        run(&mut plugin, &mut ledgers, 0.05, 20);
        assert_eq!(ledgers[0].audio().state(h), AudioState::Paused);
        assert_eq!(plugin.voice_count(), 1);
    }
}
