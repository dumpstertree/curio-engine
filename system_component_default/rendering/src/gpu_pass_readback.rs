use egui_wgpu::wgpu::{Buffer, BufferDescriptor, BufferUsages, Device, MapMode};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const WAITING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

/// One frame's resolved timestamps on their way back to the cpu, with the names of the passes they belong to.
pub struct GpuPassReadback {
    buffer: Buffer,
    names: Vec<String>,
    // which encoded frame this is, so the newest of several finishing together wins
    sequence: u64,
    // set when a frame's timestamps were copied in; cleared once they are read
    in_flight: bool,
    // Some once map_async was called, so it is never called twice
    map_state: Option<Arc<AtomicU8>>,
}

impl GpuPassReadback {
    pub fn new(device: &Device, size: u64) -> GpuPassReadback {
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("gpu pass timestamps readback"),
            size,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        GpuPassReadback {
            buffer,
            names: vec![],
            sequence: 0,
            in_flight: false,
            map_state: None,
        }
    }

    pub fn is_free(&self) -> bool {
        !self.in_flight
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// The frame's timestamps were copied into this buffer by commands not yet submitted.
    pub fn encoded(&mut self, names: Vec<String>, sequence: u64) {
        self.names = names;
        self.sequence = sequence;
        self.in_flight = true;
    }

    /// Only call after the commands that fill it were submitted: mapping a buffer an unsubmitted command uses is an error.
    pub fn request_map(&mut self) {
        if !self.in_flight || self.map_state.is_some() {
            return;
        }
        let state = Arc::new(AtomicU8::new(WAITING));
        let callback_state = state.clone();
        self.buffer
            .slice(..)
            .map_async(MapMode::Read, move |result| callback_state.store(if result.is_ok() { MAPPED } else { FAILED }, Ordering::Release));
        self.map_state = Some(state);
    }

    /// The frame's sequence, pass names and their (begin, end) ticks, once the map finished; never waits for it.
    pub fn take(&mut self) -> Option<(u64, Vec<String>, Vec<(u64, u64)>)> {
        let state = self.map_state.as_ref()?.load(Ordering::Acquire);
        if state == WAITING {
            return None;
        }
        self.map_state = None;
        self.in_flight = false;
        let names = std::mem::take(&mut self.names);
        if state == FAILED {
            return None;
        }
        let ticks = {
            let view = self.buffer.slice(..).get_mapped_range();
            let values: &[u64] = bytemuck::cast_slice(&view);
            (0..names.len())
                .map(|i| (values[i * 2], values[i * 2 + 1]))
                .collect()
        };
        self.buffer.unmap();
        Some((self.sequence, names, ticks))
    }
}
