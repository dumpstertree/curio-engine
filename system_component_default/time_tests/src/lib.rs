#[cfg(test)]
mod tests {
    use std::thread::sleep;
    use std::time::Duration;

    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Commands, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, Nerve, NetworkModes, PluginCommon, Services, Severity};
    use time::{ExtensionsLedger, SysRecordTime, SystemComponentDefaultTime, FIXED_STEP_ENV, MAX_DELTA_TIME};

    // the ledger logs through the Services singleton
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
            }));
            Services::set(services);
            true
        });
        assert!(*SERVICES);
    }

    fn setup(fixed_step: bool) -> (Box<SystemComponentDefaultTime>, Vec<Ledger>, Vec<Nerve>) {
        stand_up_services();
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network.clone())];
        let nerves = vec![Nerve::new(network)];
        let mut time = SystemComponentDefaultTime::with_fixed_step(fixed_step);
        time.init(&mut ledgers);
        (time, ledgers, nerves)
    }

    fn ticks(commands: &[Commands]) -> bool {
        commands.iter().any(|c| matches!(c, Commands::Tick))
    }

    #[test]
    fn update_with_no_ledgers_does_nothing() {
        let mut time = SystemComponentDefaultTime::with_fixed_step(false);
        assert!(time.update(&mut Vec::new(), &mut Vec::new()).is_empty());
        let mut time = SystemComponentDefaultTime::with_fixed_step(true);
        assert!(time.update(&mut Vec::new(), &mut Vec::new()).is_empty());
    }

    #[test]
    fn init_sets_sixty_fps_target() {
        let (_, ledgers, _) = setup(false);
        assert_eq!(ledgers[0].time().target_frame_rate, 60.0);
    }

    #[test]
    fn update_waits_for_the_next_deadline() {
        let (mut time, mut ledgers, mut nerves) = setup(false);
        assert!(ticks(&time.update(&mut ledgers, &mut nerves)), "first update ticks");
        assert!(!ticks(&time.update(&mut ledgers, &mut nerves)), "an immediate second update is before the 1/60 s deadline");
        sleep(Duration::from_millis(20));
        assert!(ticks(&time.update(&mut ledgers, &mut nerves)), "ticks once the deadline has passed");
        assert!(!ticks(&time.update(&mut ledgers, &mut nerves)));
    }

    #[test]
    fn update_rate_follows_target_frame_rate() {
        let (mut time, mut ledgers, mut nerves) = setup(false);
        ledgers[0].write::<SysRecordTime>(|x| x.target_frame_rate = 10.0);
        let mut count = 0;
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(350) {
            if ticks(&time.update(&mut ledgers, &mut nerves)) {
                count += 1;
            }
            sleep(Duration::from_millis(1));
        }
        // ticks at 0, 100, 200 and 300 ms
        assert!((3..=5).contains(&count), "got {count} ticks in 350 ms at 10 fps");
    }

    #[test]
    fn zero_target_frame_rate_is_uncapped() {
        let (mut time, mut ledgers, mut nerves) = setup(false);
        ledgers[0].write::<SysRecordTime>(|x| x.target_frame_rate = 0.0);
        for _ in 0..10 {
            assert!(ticks(&time.update(&mut ledgers, &mut nerves)));
        }
    }

    #[test]
    fn delta_time_is_capped_after_a_stall() {
        let (mut time, mut ledgers, mut nerves) = setup(false);
        time.tick(&mut ledgers, &mut nerves);
        sleep(Duration::from_millis(300));
        time.tick(&mut ledgers, &mut nerves);
        let record = ledgers[0].time();
        assert_eq!(record.unscaled_delta_time, MAX_DELTA_TIME);
        assert_eq!(record.scaled_delta_time, MAX_DELTA_TIME);
    }

    #[test]
    fn short_delta_time_is_not_capped() {
        let (mut time, mut ledgers, mut nerves) = setup(false);
        time.tick(&mut ledgers, &mut nerves);
        sleep(Duration::from_millis(20));
        time.tick(&mut ledgers, &mut nerves);
        let dt = ledgers[0].time().unscaled_delta_time;
        assert!(dt >= 0.02 && dt < MAX_DELTA_TIME, "dt {dt}");
    }

    #[test]
    fn fixed_step_ticks_every_update_with_a_fixed_delta_time() {
        let (mut time, mut ledgers, mut nerves) = setup(true);
        for _ in 0..3 {
            let commands = time.update(&mut ledgers, &mut nerves);
            assert!(ticks(&commands));
            time.tick(&mut ledgers, &mut nerves);
        }
        let record = ledgers[0].time();
        assert_eq!(record.frame_num, 3);
        assert!((record.unscaled_delta_time - 1.0 / 60.0).abs() < 1e-6);
        assert!((record.unscaled_time - 3.0 / 60.0).abs() < 1e-9);
        assert!((record.scaled_time - 3.0 / 60.0).abs() < 1e-6);
        assert_eq!(record.average_fps, 60);
    }

    #[test]
    fn fixed_step_follows_target_frame_rate() {
        let (mut time, mut ledgers, mut nerves) = setup(true);
        ledgers[0].write::<SysRecordTime>(|x| x.target_frame_rate = 30.0);
        time.tick(&mut ledgers, &mut nerves);
        assert!((ledgers[0].time().unscaled_delta_time - 1.0 / 30.0).abs() < 1e-6);
        ledgers[0].write::<SysRecordTime>(|x| x.target_frame_rate = 0.0);
        time.tick(&mut ledgers, &mut nerves);
        assert!((ledgers[0].time().unscaled_delta_time - 1.0 / 60.0).abs() < 1e-6, "0 falls back to 1/60 s");
    }

    #[test]
    fn new_reads_the_fixed_step_env_var() {
        // the only test that touches the env var
        std::env::remove_var(FIXED_STEP_ENV);
        assert!(!SystemComponentDefaultTime::new().is_fixed_step());
        std::env::set_var(FIXED_STEP_ENV, "1");
        assert!(SystemComponentDefaultTime::new().is_fixed_step());
        std::env::remove_var(FIXED_STEP_ENV);
    }
}
