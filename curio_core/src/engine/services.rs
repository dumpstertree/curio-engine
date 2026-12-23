use crate::io::asset_pipeline::AssetPipeline;
use crate::io::logger::Logger;
use crate::Gpu;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

// the one static — safe to duplicate because both copies
// get set to the same pointer value at init
static SERVICES: AtomicPtr<Services> = AtomicPtr::new(ptr::null_mut());

#[repr(C)]
pub struct Services {
    pub logger: *mut Logger,
    pub assets: *mut AssetPipeline,
    pub gpu: Gpu,
    /// Seconds each tick advances game time by; 0 means wall-clock time. Hosts that need reproducible frames (headless) set it.
    pub fixed_delta_time: f64,
}
impl Services {
    pub fn set(ptr: *const Services) {
        SERVICES.store(ptr as *mut _, Ordering::SeqCst);
    }
    pub fn get() -> &'static Services {
        let ptr = SERVICES.load(Ordering::SeqCst);
        assert!(!ptr.is_null(), "EngineServices not initialised — was curio_init called?");
        unsafe { &*ptr }
    }
    /// Like `get`, but `None` before the host has set Services.
    pub fn try_get() -> Option<&'static Services> {
        let ptr = SERVICES.load(Ordering::SeqCst);
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { &*ptr })
        }
    }
}
impl Services {
    pub fn logger(&self) -> &Logger {
        unsafe { &*self.logger }
    }
    pub fn assets(&self) -> &mut AssetPipeline {
        unsafe { &mut *self.assets }
    }
}
/// Which code and compiler this copy of the crate was built from (see build.rs). A host only starts a game with the same one.
pub fn engine_stamp() -> u64 {
    env!("CURIO_ENGINE_STAMP").parse().unwrap_or(0)
}
unsafe impl Send for Services {}
unsafe impl Sync for Services {}
