use kira::{
    AudioManager,
    backend::{Backend, cpal::CpalBackend, mock::MockBackend},
};

/// Drives a kira backend each tick. A device backend runs on its own thread; the silent one renders `dt` worth of frames here.
pub trait AudioBackendPump: Backend + Sized {
    fn pump(manager: &mut AudioManager<Self>, dt: f64, carry: &mut f64, frames_per_process: usize);
}
impl AudioBackendPump for CpalBackend {
    fn pump(_: &mut AudioManager<Self>, _: f64, _: &mut f64, _: usize) {}
}
impl AudioBackendPump for MockBackend {
    fn pump(manager: &mut AudioManager<Self>, dt: f64, carry: &mut f64, frames_per_process: usize) {
        let sample_rate = crate::SILENT_SAMPLE_RATE as f64;
        let backend = manager.backend_mut();
        backend.on_start_processing();
        *carry += dt.max(0.0) * sample_rate;
        let step = frames_per_process as f64;
        while *carry >= step {
            backend.process();
            *carry -= step;
        }
    }
}
