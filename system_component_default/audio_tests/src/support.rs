#[cfg(test)]
use audio::SystemComponentDefaultAudio;
#[cfg(test)]
use curio_core::{AssetCache, AssetDatabase, AssetDatabaseListing, AssetPipeline, Assets, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, NetworkModes, PluginCommon, Services, Severity};
#[cfg(test)]
use std::sync::{LazyLock, Mutex, MutexGuard};

#[cfg(test)]
pub const CLIP_SHORT: i16 = 30001;
#[cfg(test)]
pub const CLIP_LONG: i16 = 30002;
#[cfg(test)]
pub const CLIP_BROKEN: i16 = 30003;
#[cfg(test)]
pub const GROUP_SHORT: i16 = 30010;

/// Services and the asset database are process globals behind raw pointers, so audio tests take this lock and run one at a time.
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
        Assets::append_listing("short.wav".to_string(), CLIP_SHORT, AssetDatabaseListing::Embedded(wav(0.2)));
        Assets::append_listing("long.wav".to_string(), CLIP_LONG, AssetDatabaseListing::Embedded(wav(1.0)));
        Assets::append_listing("broken.wav".to_string(), CLIP_BROKEN, AssetDatabaseListing::Embedded(b"not audio".to_vec()));
        let group = format!("pick: shuffle\nclips:\n  - clip: {}\n  - clip: {}\n", CLIP_SHORT, CLIP_SHORT);
        Assets::append_listing("short.audiogroup".to_string(), GROUP_SHORT, AssetDatabaseListing::Embedded(group.into_bytes()));
    });
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    LazyLock::force(&READY);
    guard
}

/// A mono 16-bit 8 kHz sine wave lasting `seconds`.
#[cfg(test)]
pub fn wav(seconds: f32) -> Vec<u8> {
    let rate: u32 = 8000;
    let samples = (seconds * rate as f32) as u32;
    let data_len = samples * 2;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..samples {
        let v = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 8000.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
pub fn ledger(mode: NetworkModes) -> Ledger {
    Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(1, mode)], 0))
}

/// A silent audio plugin with one peer instance, already through `init`.
#[cfg(test)]
pub fn plugin_with(modes: &[NetworkModes]) -> (Box<SystemComponentDefaultAudio>, Vec<Ledger>) {
    let mut plugin = SystemComponentDefaultAudio::new_silent();
    let mut ledgers: Vec<Ledger> = modes.iter().map(|m| ledger(*m)).collect();
    plugin.init(&mut ledgers);
    (plugin, ledgers)
}

/// Ticks the plugin `count` times, each advancing `dt` seconds.
#[cfg(test)]
pub fn run(plugin: &mut SystemComponentDefaultAudio, ledgers: &mut Vec<Ledger>, dt: f32, count: usize) {
    for _ in 0..count {
        ledgers[0].write::<time::SysRecordTime>(|t| t.unscaled_delta_time = dt);
        plugin.tick(ledgers, &mut Vec::new());
    }
}
