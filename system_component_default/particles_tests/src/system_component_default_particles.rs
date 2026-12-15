#[cfg(test)]
mod tests {
    use crate::support::{BROKEN, FLOOD, MISSING, PUFF, STREAM, plugin_with, run, setup};
    use curio_core::{Color, NetworkModes, Vector3};
    use ext_particles::{Effect, EffectPosition, ExtensionsLedger, ParticleState, SysRecordParticleDraws, SysRecordParticles};
    use gameplay::form_guid::FormGuid;

    const PEER: NetworkModes = NetworkModes::LocalPeer;
    const HOST: NetworkModes = NetworkModes::LocalHost;

    fn draws(ledger: &curio_core::Ledger) -> Vec<ext_particles::ParticleDrawCall> {
        ledger.read::<SysRecordParticleDraws>().draw_calls.clone()
    }

    #[test]
    fn a_playing_effect_emits_and_is_drawn() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(
            Effect::asset(STREAM)
                .at(Vector3::new(0.0, 0.0, 5.0))
                .tint(Color::red()),
        );
        run(&mut plugin, &mut ledgers, 0.1, 10);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Playing);
        assert_eq!(ledgers[0].particles().live_particles(h), 10);
        assert_eq!(plugin.simulation_count(), 1);
        assert_eq!(plugin.particle_count(), 10);
        let calls = draws(&ledgers[0]);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].len(), 10);
        assert!(calls[0].colors.iter().all(|c| *c == Color::red()));
    }

    #[test]
    fn a_one_shot_stops_then_finishes_when_its_last_particle_dies() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(PUFF));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(h), 5);
        run(&mut plugin, &mut ledgers, 0.1, 5);
        assert_eq!(ledgers[0].particles().live_particles(h), 0);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Playing, "the cycle runs a full second");
        run(&mut plugin, &mut ledgers, 0.1, 5);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Finished);
        assert!(ledgers[0].read::<SysRecordParticles>().playbacks.is_empty());
        assert_eq!(plugin.simulation_count(), 0);
        assert!(draws(&ledgers[0]).is_empty());
    }

    #[test]
    fn looping_overrides_the_asset() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0]
            .particles()
            .play(Effect::asset(PUFF).looping(true));
        run(&mut plugin, &mut ledgers, 0.1, 25);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Playing);
        let once = ledgers[0]
            .particles()
            .play(Effect::asset(STREAM).looping(false));
        run(&mut plugin, &mut ledgers, 1.0, 6);
        assert_eq!(ledgers[0].particles().state(once), ParticleState::Stopping, "a one-shot stream waits for its long-lived particles");
    }

    #[test]
    fn stop_ends_emission_and_finishes_after_the_particles_die() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0]
            .particles()
            .play(Effect::asset(PUFF).looping(true));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        ledgers[0].particles().stop(h);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Stopping);
        assert_eq!(ledgers[0].particles().live_particles(h), 5);
        run(&mut plugin, &mut ledgers, 0.1, 5);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Finished);
    }

    #[test]
    fn stop_before_the_first_tick_never_starts() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(STREAM));
        ledgers[0].particles().stop(h);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Finished);
        assert_eq!(plugin.simulation_count(), 0);
    }

    #[test]
    fn clear_removes_particles_at_once() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(STREAM));
        run(&mut plugin, &mut ledgers, 0.1, 5);
        ledgers[0].particles().clear(h);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(plugin.simulation_count(), 0);
        assert!(draws(&ledgers[0]).is_empty());
    }

    #[test]
    fn pause_freezes_particles_in_place() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(STREAM));
        run(&mut plugin, &mut ledgers, 0.1, 5);
        ledgers[0].particles().pause(h);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        let frozen = draws(&ledgers[0]);
        run(&mut plugin, &mut ledgers, 0.1, 10);
        assert_eq!(draws(&ledgers[0]), frozen, "a paused effect still shows its particles, unmoved");
        ledgers[0].particles().resume(h);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_ne!(draws(&ledgers[0]), frozen);
    }

    #[test]
    fn burst_adds_particles_and_commands_are_drained() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0]
            .particles()
            .play(Effect::asset(STREAM).rate_scale(0.0));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(h), 0);
        ledgers[0].particles().burst(h, 7);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(h), 7);
        assert!(ledgers[0].read::<SysRecordParticles>().commands.is_empty());
    }

    #[test]
    fn a_burst_on_the_play_frame_is_not_lost() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0]
            .particles()
            .play(Effect::asset(STREAM).rate_scale(0.0));
        ledgers[0].particles().burst(h, 3);
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(h), 3);
    }

    #[test]
    fn the_instance_cap_holds_across_effects() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        ledgers[0].particles().set_max_particles(150);
        let a = ledgers[0].particles().play(Effect::asset(FLOOD));
        let b = ledgers[0].particles().play(Effect::asset(FLOOD));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(a), 100);
        assert_eq!(ledgers[0].particles().live_particles(b), 50);
        assert_eq!(plugin.particle_count(), 150);
    }

    #[test]
    fn a_missing_asset_finishes_at_once() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(MISSING));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Finished);
    }

    #[test]
    fn a_broken_asset_emits_nothing() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(BROKEN));
        run(&mut plugin, &mut ledgers, 0.5, 4);
        assert_eq!(ledgers[0].particles().live_particles(h), 0);
        assert!(draws(&ledgers[0]).is_empty());
    }

    #[test]
    fn a_followed_effect_waits_for_its_form_to_be_placed() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let mut effect = Effect::asset(STREAM);
        effect.position = EffectPosition::Follow(FormGuid::from_u128(42));
        let h = ledgers[0].particles().play(effect);
        run(&mut plugin, &mut ledgers, 0.1, 3);
        assert_eq!(plugin.simulation_count(), 0);
        assert_eq!(ledgers[0].particles().state(h), ParticleState::Playing);
        // what update_particle_positions does once the Form exists
        ledgers[0].write::<SysRecordParticles>(|r| r.playback_mut(h).unwrap().position = Some(Vector3::new(3.0, 0.0, 0.0)));
        run(&mut plugin, &mut ledgers, 0.1, 2);
        assert_eq!(plugin.simulation_count(), 1);
        assert!(ledgers[0].particles().live_particles(h) > 0);
    }

    #[test]
    fn the_same_plays_give_the_same_particles() {
        let _g = setup();
        let frame = || {
            let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
            ledgers[0].particles().play(Effect::asset(STREAM));
            run(&mut plugin, &mut ledgers, 1.0 / 60.0, 90);
            draws(&ledgers[0])
        };
        let first = frame();
        assert!(!first.is_empty());
        assert_eq!(first, frame());
    }

    #[test]
    fn game_time_drives_the_simulation() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER]);
        let h = ledgers[0].particles().play(Effect::asset(STREAM));
        run(&mut plugin, &mut ledgers, 0.0, 20);
        assert_eq!(ledgers[0].particles().live_particles(h), 0, "no game time, no particles");
    }

    #[test]
    fn hosts_keep_time_but_make_no_particles() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[HOST, PEER]);
        let host = ledgers[0].particles().play(Effect::asset(PUFF));
        let mut followed = Effect::asset(PUFF);
        followed.position = EffectPosition::Follow(FormGuid::from_u128(7));
        let host_follow = ledgers[0].particles().play(followed);
        let peer = ledgers[1].particles().play(Effect::asset(PUFF));
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(ledgers[0].particles().live_particles(host), 0);
        assert!(draws(&ledgers[0]).is_empty());
        assert_eq!(ledgers[1].particles().live_particles(peer), 5);
        run(&mut plugin, &mut ledgers, 0.1, 10);
        assert_eq!(ledgers[0].particles().state(host), ParticleState::Finished);
        assert_eq!(ledgers[0].particles().state(host_follow), ParticleState::Finished, "hosts never place Forms, so they cannot wait for one");
    }

    #[test]
    fn instances_that_go_away_take_their_effects_with_them() {
        let _g = setup();
        let (mut plugin, mut ledgers) = plugin_with(&[PEER, PEER]);
        ledgers[0].particles().play(Effect::asset(STREAM));
        ledgers[1].particles().play(Effect::asset(STREAM));
        run(&mut plugin, &mut ledgers, 0.1, 2);
        assert_eq!(plugin.simulation_count(), 2);
        ledgers.pop();
        run(&mut plugin, &mut ledgers, 0.1, 1);
        assert_eq!(plugin.simulation_count(), 1);
    }
}
