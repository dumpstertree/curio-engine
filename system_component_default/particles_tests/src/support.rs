#[cfg(test)]
use curio_core::{AssetCache, AssetDatabase, AssetDatabaseListing, AssetPipeline, Assets, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, NetworkModes, PluginCommon, Services, Severity};
#[cfg(test)]
use particles::SystemComponentDefaultParticles;
#[cfg(test)]
use std::sync::{LazyLock, Mutex, MutexGuard};

/// Long-lived particles, 10 per second, looping.
#[cfg(test)]
pub const STREAM: i16 = 30101;
/// One burst of 5 particles living 0.5 s, in a 1 s one-shot.
#[cfg(test)]
pub const PUFF: i16 = 30102;
/// Not YAML: loads as an effect that emits nothing.
#[cfg(test)]
pub const BROKEN: i16 = 30103;
/// 100 particles at once, looping, living 10 s.
#[cfg(test)]
pub const FLOOD: i16 = 30104;
#[cfg(test)]
pub const MISSING: i16 = 30199;

/// Services and the asset database are process globals behind raw pointers, so particle tests take this lock and run one at a time.
#[cfg(test)]
pub fn setup() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    static READY: LazyLock<()> = LazyLock::new(|| {
        let null_void: *const () = std::ptr::null();
        let services = Box::into_raw(Box::new(Services {
            logger: Box::into_raw(Box::new(Logger::new(Severity::Error))),
            assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(64), AssetDatabase::new()))),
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
        let listing = |name: &str, uid: i16, yaml: &str| Assets::append_listing(name.to_string(), uid, AssetDatabaseListing::Embedded(yaml.as_bytes().to_vec()));
        listing("stream.particles", STREAM, "looping: true\nrate: 10\nlifetime: [100, 100]\nshape: {type: sphere, radius: 1}\nspeed: [0.5, 2]\n");
        listing("puff.particles", PUFF, "duration: 1\nrate: 0\nbursts: [{count: 5}]\nlifetime: [0.5, 0.5]\n");
        listing("broken.particles", BROKEN, "rate: [not, a, number\n");
        listing("flood.particles", FLOOD, "looping: true\nrate: 0\nduration: 1\nbursts: [{count: 100}]\nlifetime: [10, 10]\n");
    });
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    LazyLock::force(&READY);
    guard
}

#[cfg(test)]
pub fn ledger(mode: NetworkModes) -> Ledger {
    Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(1, mode)], 0))
}

/// A particle plugin and one ledger per mode, already through `init`.
#[cfg(test)]
pub fn plugin_with(modes: &[NetworkModes]) -> (Box<SystemComponentDefaultParticles>, Vec<Ledger>) {
    let mut plugin = SystemComponentDefaultParticles::new();
    let mut ledgers: Vec<Ledger> = modes.iter().map(|m| ledger(*m)).collect();
    plugin.init(&mut ledgers);
    (plugin, ledgers)
}

/// Ticks the plugin `count` times, each advancing every ledger's game time by `dt` seconds.
#[cfg(test)]
pub fn run(plugin: &mut SystemComponentDefaultParticles, ledgers: &mut Vec<Ledger>, dt: f32, count: usize) {
    for _ in 0..count {
        for ledger in ledgers.iter_mut() {
            ledger.write::<time::SysRecordTime>(|t| t.scaled_delta_time = dt);
        }
        plugin.tick(ledgers, &mut Vec::new());
    }
}
