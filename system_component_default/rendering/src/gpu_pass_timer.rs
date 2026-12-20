use crate::gpu_pass_readback::GpuPassReadback;
use curio_core::{GpuProfile, ProfileSample};
use egui_wgpu::wgpu::{Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, Features, Maintain, QuerySet, QuerySetDescriptor, QueryType, RenderPassTimestampWrites};

// passes timed per frame; any past it go untimed
const MAX_PASSES: u32 = 64;
// frames whose timestamps can be on their way back at once; a frame finding none free goes untimed rather than waiting
const READBACKS: usize = 5;

/// Times each render pass on the GPU with timestamp queries and reads the results back a frame or more later, never waiting for them.
/// On a device without `Features::TIMESTAMP_QUERY` it records nothing and reports GPU timing as unavailable.
pub struct GpuPassTimer {
    query_set: Option<QuerySet>,
    resolve_buffer: Option<Buffer>,
    readbacks: Vec<GpuPassReadback>,
    // nanoseconds per timestamp tick
    period: f64,
    // the readback this frame's timestamps go to; None while untimed
    current: Option<usize>,
    names: Vec<String>,
    // frames encoded so far, and the one `latest` was measured on
    sequence: u64,
    latest_sequence: u64,
    latest: Vec<ProfileSample>,
}

impl GpuPassTimer {
    pub fn new(device: &Device, timestamp_period: f32) -> GpuPassTimer {
        let mut timer = GpuPassTimer {
            query_set: None,
            resolve_buffer: None,
            readbacks: vec![],
            period: timestamp_period as f64,
            current: None,
            names: vec![],
            sequence: 0,
            latest_sequence: 0,
            latest: vec![],
        };
        if !device.features().contains(Features::TIMESTAMP_QUERY) {
            return timer;
        }
        let size = (MAX_PASSES * 2) as u64 * 8;
        timer.query_set = Some(device.create_query_set(&QuerySetDescriptor {
            label: Some("gpu pass timestamps"),
            ty: QueryType::Timestamp,
            count: MAX_PASSES * 2,
        }));
        timer.resolve_buffer = Some(device.create_buffer(&BufferDescriptor {
            label: Some("gpu pass timestamps resolve"),
            size,
            usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        }));
        timer.readbacks = (0..READBACKS)
            .map(|_| GpuPassReadback::new(device, size))
            .collect();
        timer
    }

    pub fn is_available(&self) -> bool {
        self.query_set.is_some()
    }

    /// Start encoding a frame: collect what arrived and pick a free readback for this frame's timestamps.
    pub fn begin_frame(&mut self, device: &Device) {
        self.collect(device);
        self.names.clear();
        self.current = self.readbacks.iter().position(|x| x.is_free());
    }

    /// Timestamp writes for a pass named `name`; None when the frame is untimed or out of queries.
    pub fn pass(&mut self, name: &str) -> Option<RenderPassTimestampWrites<'_>> {
        self.current?;
        let index = self.names.len() as u32;
        if index >= MAX_PASSES {
            return None;
        }
        self.names.push(name.to_string());
        Some(RenderPassTimestampWrites {
            query_set: self.query_set.as_ref()?,
            beginning_of_pass_write_index: Some(index * 2),
            end_of_pass_write_index: Some(index * 2 + 1),
        })
    }

    /// One pass's writes split for a feature drawn in several passes: the first pass writes the beginning, the last the end.
    pub fn split(writes: Option<RenderPassTimestampWrites<'_>>) -> (Option<RenderPassTimestampWrites<'_>>, Option<RenderPassTimestampWrites<'_>>) {
        let Some(writes) = writes else {
            return (None, None);
        };
        let first = RenderPassTimestampWrites { end_of_pass_write_index: None, ..writes.clone() };
        let last = RenderPassTimestampWrites { beginning_of_pass_write_index: None, ..writes };
        (Some(first), Some(last))
    }

    /// The last `pass` did not begin a render pass after all, so its queries were never written.
    pub fn unclaim_last(&mut self) {
        self.names.pop();
    }

    /// Resolve this frame's timestamps and copy them toward the cpu, at the end of the frame's encoder.
    pub fn end_frame(&mut self, encoder: &mut CommandEncoder) {
        let (Some(index), Some(query_set), Some(resolve)) = (self.current.take(), &self.query_set, &self.resolve_buffer) else {
            return;
        };
        if self.names.is_empty() {
            return;
        }
        let count = self.names.len() as u32 * 2;
        encoder.resolve_query_set(query_set, 0..count, resolve, 0);
        let readback = &mut self.readbacks[index];
        encoder.copy_buffer_to_buffer(resolve, 0, readback.buffer(), 0, count as u64 * 8);
        self.sequence += 1;
        readback.encoded(std::mem::take(&mut self.names), self.sequence);
    }

    /// Map every submitted readback and read any that finished; polls the device without waiting.
    pub fn collect(&mut self, device: &Device) {
        if !self.is_available() {
            return;
        }
        for readback in self.readbacks.iter_mut() {
            readback.request_map();
        }
        device.poll(Maintain::Poll);
        for readback in self.readbacks.iter_mut() {
            let Some((sequence, names, ticks)) = readback.take() else {
                continue;
            };
            if sequence > self.latest_sequence {
                self.latest_sequence = sequence;
                self.latest = names
                    .iter()
                    .zip(ticks.iter())
                    .map(|(name, (begin, end))| ProfileSample::new(name, end.saturating_sub(*begin) as f64 * self.period / 1000.0))
                    .collect();
            }
        }
    }

    /// The newest pass times not yet drained (empty if none arrived), or an unavailable profile.
    pub fn drain(&mut self) -> GpuProfile {
        if !self.is_available() {
            return GpuProfile::unavailable();
        }
        let mut profile = GpuProfile::new();
        for sample in std::mem::take(&mut self.latest) {
            profile.total_micros += sample.micros;
            profile.samples.push(sample);
        }
        profile
    }
}
