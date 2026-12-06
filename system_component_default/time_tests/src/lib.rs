#[cfg(test)]
use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Commands, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, NetworkModes, PluginCommon, Services, Severity};
#[cfg(test)]
use std::sync::{Mutex, MutexGuard};
#[cfg(test)]
use time::{SysRecordTime, SystemComponentDefaultTime};

/// Services is a process global, so each test takes this lock and installs its own step.
#[cfg(test)]
fn services_with_step(fixed_delta_time: f64) -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let null_void: *const () = std::ptr::null();
    let services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Error))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(4), AssetDatabase::new()))),
        gpu: Gpu {
            device: null_void,
            queue: null_void,
            capture_texture: null_void,
            capture_width: 0,
            capture_height: 0,
        },
        fixed_delta_time,
    }));
    Services::set(services);
    guard
}

#[cfg(test)]
fn plugin() -> (Box<SystemComponentDefaultTime>, Vec<Ledger>) {
    let mut plugin = SystemComponentDefaultTime::new();
    let mut ledgers = vec![Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(1, NetworkModes::LocalHost)], 0))];
    plugin.init(&mut ledgers);
    (plugin, ledgers)
}

/// Drives the plugin the way `Curio::update` does: update, then one tick per returned `Tick`.
#[cfg(test)]
fn step(plugin: &mut SystemComponentDefaultTime, ledgers: &mut Vec<Ledger>, count: usize) -> usize {
    let mut ticks = 0;
    for _ in 0..count {
        for command in plugin.update(ledgers, &mut Vec::new()) {
            if let Commands::Tick = command {
                plugin.tick(ledgers, &mut Vec::new());
                ticks += 1;
            }
        }
    }
    ticks
}

#[test]
fn fixed_step_ticks_once_per_update() {
    let _guard = services_with_step(1.0 / 30.0);
    let (mut plugin, mut ledgers) = plugin();
    assert_eq!(step(&mut plugin, &mut ledgers, 45), 45);
    assert_eq!(ledgers[0].read::<SysRecordTime>().frame_num, 45);
}

#[test]
fn fixed_step_advances_game_time_by_the_step_regardless_of_wall_time() {
    let _guard = services_with_step(1.0 / 60.0);
    let (mut plugin, mut ledgers) = plugin();
    step(&mut plugin, &mut ledgers, 60);
    std::thread::sleep(std::time::Duration::from_millis(50));
    step(&mut plugin, &mut ledgers, 60);
    let time = ledgers[0].read::<SysRecordTime>();
    assert!((time.unscaled_time - 2.0).abs() < 1e-9, "unscaled_time was {}", time.unscaled_time);
    assert!((time.scaled_time - 2.0).abs() < 1e-4, "scaled_time was {}", time.scaled_time);
    assert!((time.unscaled_delta_time - 1.0 / 60.0).abs() < 1e-6);
    assert!((time.scaled_delta_time - 1.0 / 60.0).abs() < 1e-6);
}

#[test]
fn fixed_step_gives_the_same_time_on_every_run() {
    let _guard = services_with_step(1.0 / 60.0);
    let run = || {
        let (mut plugin, mut ledgers) = plugin();
        step(&mut plugin, &mut ledgers, 120);
        let time = ledgers[0].read::<SysRecordTime>();
        (time.scaled_time, time.unscaled_time, time.frame_num)
    };
    assert_eq!(run(), run());
}

#[test]
fn zero_step_keeps_wall_clock_time() {
    let _guard = services_with_step(0.0);
    let (mut plugin, mut ledgers) = plugin();
    plugin.tick(&mut ledgers, &mut Vec::new());
    std::thread::sleep(std::time::Duration::from_millis(30));
    plugin.tick(&mut ledgers, &mut Vec::new());
    let dt = ledgers[0].read::<SysRecordTime>().unscaled_delta_time;
    assert!(dt >= 0.025, "wall-clock dt was {}", dt);
}
