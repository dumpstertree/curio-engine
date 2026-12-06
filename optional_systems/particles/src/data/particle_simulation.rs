use crate::{Particle, ParticleBurst, ParticleDrawCall, ParticleEffectAsset, ParticleRng, ParticleShape, ParticleSpace};
use curio_core::{Color, Quaternion, Vector3};
use std::sync::Arc;

/// Runs one effect's particles: emits from its rate and bursts, moves, ages and removes them.
/// Pure and seeded, so the same asset, seed and ticks always give the same particles.
#[derive(Clone, Debug)]
pub struct ParticleSimulation {
    asset: Arc<ParticleEffectAsset>,
    rng: ParticleRng,
    looping: bool,
    bursts: Vec<ParticleBurst>,
    cycle_time: f32,
    next_burst: usize,
    emit_carry: f32,
    done_emitting: bool,
    particles: Vec<Particle>,
}
impl ParticleSimulation {
    pub fn new(asset: Arc<ParticleEffectAsset>, seed: u64, looping: bool) -> ParticleSimulation {
        let mut bursts = asset.bursts.clone();
        bursts.sort_by(|a, b| a.time.total_cmp(&b.time));
        ParticleSimulation {
            asset,
            rng: ParticleRng::new(seed),
            looping,
            bursts,
            cycle_time: 0.0,
            next_burst: 0,
            emit_carry: 0.0,
            done_emitting: false,
            particles: Vec::new(),
        }
    }
    pub fn asset(&self) -> &ParticleEffectAsset {
        &self.asset
    }
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }
    /// A one-shot effect has run its cycle; it finishes once `particles` is empty.
    pub fn is_done_emitting(&self) -> bool {
        self.done_emitting
    }
    /// Stops all emission for good, leaving live particles to die out.
    pub fn stop_emitting(&mut self) {
        self.done_emitting = true;
    }
    /// Runs a looping, prewarmed effect through one cycle, so it starts full. Does nothing otherwise.
    pub fn prewarm(&mut self, position: Vector3, rotation: Quaternion, rate_scale: f32, scale: f32, budget: u32) -> u32 {
        if !self.looping || !self.asset.prewarm || self.asset.duration <= 0.0 {
            return 0;
        }
        let steps = ((self.asset.duration * 30.0).ceil() as u32).clamp(1, 300);
        let dt = self.asset.duration / steps as f32;
        let mut emitted = 0;
        for _ in 0..steps {
            emitted += self.tick(dt, position, rotation, rate_scale, scale, budget.saturating_sub(emitted));
        }
        emitted
    }
    /// Advances `dt` seconds: moves and ages particles, then emits (unless emission has stopped) up to `budget` new particles.
    /// Returns how many were emitted.
    pub fn tick(&mut self, dt: f32, position: Vector3, rotation: Quaternion, rate_scale: f32, scale: f32, budget: u32) -> u32 {
        let dt = dt.max(0.0);
        self.advance_particles(dt, rotation);
        if self.done_emitting {
            return 0;
        }
        let wanted = self.advance_clock(dt, rate_scale);
        self.emit(wanted, position, rotation, scale, budget)
    }
    /// Emits `count` particles now, up to the asset's cap and `budget`. Works even after emission has stopped.
    pub fn burst(&mut self, count: u32, position: Vector3, rotation: Quaternion, scale: f32, budget: u32) -> u32 {
        self.emit(count, position, rotation, scale, budget)
    }
    /// The particles as the renderer needs them, placed by the effect's current `position` and `rotation`.
    pub fn draw_call(&self, position: Vector3, rotation: Quaternion, tint: Color) -> ParticleDrawCall {
        let a = &self.asset;
        let n = self.particles.len();
        let mut call = ParticleDrawCall {
            texture: a.texture,
            blend: a.blend,
            billboard: a.billboard,
            stretch: a.stretch,
            sheet: a.sheet,
            positions: Vec::with_capacity(n),
            velocities: Vec::with_capacity(n),
            sizes: Vec::with_capacity(n),
            rotations: Vec::with_capacity(n),
            colors: Vec::with_capacity(n),
            frames: Vec::with_capacity(n),
        };
        let local = a.space == ParticleSpace::Local;
        for p in &self.particles {
            let life = p.life();
            let (pos, vel) = if local { (position + rotation * p.position, rotation * p.velocity) } else { (p.position, p.velocity) };
            let c = a.color_at(life);
            call.positions.push(pos);
            call.velocities.push(vel);
            call.sizes.push(p.size * a.size_at(life));
            call.rotations.push(p.rotation);
            call.colors
                .push(Color::new_01(c[0], c[1], c[2], c[3]) * tint);
            call.frames.push(self.frame(p));
        }
        call
    }
    fn frame(&self, p: &Particle) -> u32 {
        let Some(sheet) = self.asset.sheet else { return 0 };
        let count = sheet.frame_count();
        let step = if sheet.fps > 0.0 { (p.age * sheet.fps) as u32 } else { ((p.life() * count as f32) as u32).min(count - 1) };
        (p.start_frame + step) % count
    }
    fn advance_particles(&mut self, dt: f32, rotation: Quaternion) {
        let a = &self.asset;
        let mut gravity = Vector3::new(a.gravity[0], a.gravity[1], a.gravity[2]);
        if a.space == ParticleSpace::Local {
            gravity = rotation.inverse() * gravity;
        }
        let keep = (1.0 - a.drag * dt).max(0.0);
        for p in self.particles.iter_mut() {
            p.age += dt;
            p.velocity = (p.velocity + gravity * dt) * keep;
            p.position = p.position + p.velocity * dt;
            p.rotation += p.spin * dt;
        }
        self.particles.retain(|p| p.age < p.lifetime);
    }
    /// Moves the cycle clock on by `dt`, firing bursts and wrapping looping cycles. Returns how many particles are due.
    fn advance_clock(&mut self, dt: f32, rate_scale: f32) -> u32 {
        let duration = self.asset.duration.max(0.0);
        let rate = (self.asset.rate * rate_scale).max(0.0);
        let mut due = 0u32;
        let mut left = dt;
        // a long frame on a short looping effect wraps several times; the cap keeps a bad dt from spinning
        for _ in 0..1000 {
            let room = duration - self.cycle_time;
            let step = left.min(room.max(0.0));
            self.cycle_time += step;
            left -= step;
            let carried = self.emit_carry + rate * step;
            due = due.saturating_add(carried as u32);
            self.emit_carry = carried.fract();
            while self.next_burst < self.bursts.len() && self.bursts[self.next_burst].time <= self.cycle_time {
                due = due.saturating_add(self.bursts[self.next_burst].count);
                self.next_burst += 1;
            }
            if self.cycle_time < duration {
                break;
            }
            if !self.looping || duration <= 0.0 {
                self.done_emitting = true;
                break;
            }
            self.cycle_time = 0.0;
            self.next_burst = 0;
            if left <= 0.0 {
                break;
            }
        }
        due
    }
    fn emit(&mut self, count: u32, position: Vector3, rotation: Quaternion, scale: f32, budget: u32) -> u32 {
        let room = (self.asset.max_particles as usize).saturating_sub(self.particles.len()) as u32;
        let count = count.min(room).min(budget);
        for _ in 0..count {
            let particle = self.spawn(position, rotation, scale);
            self.particles.push(particle);
        }
        count
    }
    fn spawn(&mut self, position: Vector3, rotation: Quaternion, scale: f32) -> Particle {
        let a = self.asset.clone();
        let (local_pos, dir) = self.shape_point(a.shape);
        let speed = self.rng.range(a.speed) * scale;
        let (pos, vel) = match a.space {
            ParticleSpace::World => (position + rotation * (local_pos * scale), rotation * dir * speed),
            ParticleSpace::Local => (local_pos * scale, dir * speed),
        };
        let start_frame = match a.sheet {
            Some(sheet) if sheet.random_start => (self.rng.next_f32() * sheet.frame_count() as f32) as u32 % sheet.frame_count(),
            _ => 0,
        };
        Particle {
            position: pos,
            velocity: vel,
            age: 0.0,
            lifetime: self.rng.range(a.lifetime).max(0.0),
            size: self.rng.range(a.size) * scale,
            rotation: self.rng.range(a.rotation).to_radians(),
            spin: self.rng.range(a.spin).to_radians(),
            start_frame,
        }
    }
    /// A birth position and unit direction in the effect's local space.
    fn shape_point(&mut self, shape: ParticleShape) -> (Vector3, Vector3) {
        match shape {
            ParticleShape::Point => (Vector3::zero(), self.unit_vector()),
            ParticleShape::Sphere { radius } => {
                let dir = self.unit_vector();
                (dir * (radius * self.rng.next_f32().cbrt()), dir)
            }
            ParticleShape::Box { size } => {
                let p = Vector3::new((self.rng.next_f32() - 0.5) * size[0], (self.rng.next_f32() - 0.5) * size[1], (self.rng.next_f32() - 0.5) * size[2]);
                (p, self.unit_vector())
            }
            ParticleShape::Cone { angle, radius } => {
                let r = radius * self.rng.next_f32().sqrt();
                let phi = self.rng.next_f32() * std::f32::consts::TAU;
                let pos = Vector3::new(r * phi.cos(), 0.0, r * phi.sin());
                // uniform over the cone's cap of directions
                let min_cos = angle.clamp(0.0, 180.0).to_radians().cos();
                let cos_t = 1.0 - self.rng.next_f32() * (1.0 - min_cos);
                let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
                let az = self.rng.next_f32() * std::f32::consts::TAU;
                (pos, Vector3::new(sin_t * az.cos(), cos_t, sin_t * az.sin()))
            }
        }
    }
    fn unit_vector(&mut self) -> Vector3 {
        let z = self.rng.next_f32() * 2.0 - 1.0;
        let phi = self.rng.next_f32() * std::f32::consts::TAU;
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vector3::new(r * phi.cos(), r * phi.sin(), z)
    }
}
