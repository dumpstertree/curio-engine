use curio_core::{Assets, Ledger, Nerve, NetworkModes, PluginCommon, Services, Severity, Vector3};
use ext_particles::{ParticleCommand, ParticleDrawCall, ParticleEffectAsset, ParticleHandle, ParticlePlayback, ParticleSimulation, ParticleState, SysRecordParticleDraws, SysRecordParticleSettings, SysRecordParticles};
use std::collections::HashMap;
use time::SysRecordTime;

/// Simulates every instance's `SysRecordParticles` on the CPU and hands peers' particles to the renderer through `SysRecordParticleDraws`.
/// Hosts run each effect's clock without particles, so one-shot effects still finish and report their state.
pub struct SystemComponentDefaultParticles {
    instances: Vec<HashMap<ParticleHandle, ParticleSimulation>>,
}
impl SystemComponentDefaultParticles {
    pub fn new() -> Box<SystemComponentDefaultParticles> {
        Box::new(SystemComponentDefaultParticles { instances: Vec::new() })
    }
    /// Effects being simulated across all instances.
    pub fn simulation_count(&self) -> usize {
        self.instances.iter().map(|i| i.len()).sum()
    }
    /// Live particles across all instances.
    pub fn particle_count(&self) -> usize {
        self.instances
            .iter()
            .flat_map(|i| i.values())
            .map(|s| s.particles().len())
            .sum()
    }
    fn tick_instance(sims: &mut HashMap<ParticleHandle, ParticleSimulation>, ledger: &mut Ledger) {
        let dt = ledger.read::<SysRecordTime>().scaled_delta_time;
        let cap = ledger.read::<SysRecordParticleSettings>().cap();
        let peer = NetworkModes::all_peer().contains(&ledger.network.me().mode);
        let mut draws = Vec::new();
        ledger.write::<SysRecordParticles>(|record| {
            let commands = std::mem::take(&mut record.commands);
            sims.retain(|h, _| record.playback(*h).is_some());
            let live: u32 = sims.values().map(|s| s.particles().len() as u32).sum();
            // hosts never make particles, only keep time
            let mut budget = if peer { cap.saturating_sub(live) } else { 0 };

            for playback in record.playbacks.iter_mut() {
                start(sims, playback, peer, &mut budget);
            }
            for command in commands {
                let ParticleCommand::Burst { handle, count } = command;
                if let (Some(sim), Some(p)) = (sims.get_mut(&handle), record.playback(handle)) {
                    let position = place(p, peer).unwrap_or_default();
                    budget -= sim.burst(count, position, p.rotation, p.effect.scale, budget);
                }
            }
            for playback in record.playbacks.iter_mut() {
                if let Some(call) = advance(sims, playback, peer, dt, &mut budget) {
                    draws.push(call);
                }
            }
            record
                .playbacks
                .retain(|p| p.state != ParticleState::Finished);
        });
        ledger.write::<SysRecordParticleDraws>(|d| d.draw_calls = draws);
    }
}
impl PluginCommon for SystemComponentDefaultParticles {
    fn name(&self) -> String {
        "Particles".to_owned()
    }
    fn order(&self) -> i32 {
        // after gameplay has queued this frame's effects, before graphics draws them
        6100
    }
    fn tick(&mut self, ledgers: &mut Vec<Ledger>, _: &mut Vec<Nerve>) {
        self.instances.resize_with(ledgers.len(), HashMap::new);
        for (sims, ledger) in self.instances.iter_mut().zip(ledgers.iter_mut()) {
            SystemComponentDefaultParticles::tick_instance(sims, ledger);
        }
    }
}
/// Where the effect is now, or `None` while a followed Form has not been placed. Hosts never place Forms, so they use the origin.
fn place(playback: &ParticlePlayback, peer: bool) -> Option<Vector3> {
    if peer { playback.position } else { Some(playback.position.unwrap_or_default()) }
}
/// Creates the simulation for a playback that has none yet, or finishes it when it cannot start.
fn start(sims: &mut HashMap<ParticleHandle, ParticleSimulation>, playback: &mut ParticlePlayback, peer: bool, budget: &mut u32) {
    if sims.contains_key(&playback.handle) {
        return;
    }
    let Some(position) = place(playback, peer) else {
        if playback.state == ParticleState::Stopping {
            playback.state = ParticleState::Finished;
        }
        return;
    };
    if playback.state == ParticleState::Stopping {
        playback.state = ParticleState::Finished;
        return;
    }
    let Some(asset) = Assets::try_load_asset::<ParticleEffectAsset>(&playback.effect.asset) else {
        Services::get()
            .logger()
            .log(0, Severity::Warning, &format!("particles: no effect asset with uid {}", playback.effect.asset));
        playback.state = ParticleState::Finished;
        return;
    };
    let effect = &playback.effect;
    let looping = effect.looping.unwrap_or(asset.looping);
    let mut sim = ParticleSimulation::new(asset, effect.seed.unwrap_or(playback.handle.0), looping);
    *budget -= sim.prewarm(position, playback.rotation, effect.rate_scale, effect.scale, *budget);
    sims.insert(playback.handle, sim);
}
/// One tick of one effect: simulate, move it through its states, and return its draw call if a peer has particles to show.
fn advance(sims: &mut HashMap<ParticleHandle, ParticleSimulation>, playback: &mut ParticlePlayback, peer: bool, dt: f32, budget: &mut u32) -> Option<ParticleDrawCall> {
    let sim = sims.get_mut(&playback.handle)?;
    let position = place(playback, peer)?;
    let effect = &playback.effect;
    match playback.state {
        ParticleState::Paused => {}
        ParticleState::Playing => *budget -= sim.tick(dt, position, playback.rotation, effect.rate_scale, effect.scale, *budget),
        ParticleState::Stopping => {
            sim.stop_emitting();
            sim.tick(dt, position, playback.rotation, effect.rate_scale, effect.scale, 0);
        }
        ParticleState::Finished => return None,
    }
    if playback.state == ParticleState::Playing && sim.is_done_emitting() {
        playback.state = ParticleState::Stopping;
    }
    if playback.state == ParticleState::Stopping && sim.particles().is_empty() {
        playback.state = ParticleState::Finished;
    }
    playback.live_particles = sim.particles().len() as u32;
    if !peer || sim.particles().is_empty() || playback.state == ParticleState::Finished {
        return None;
    }
    Some(sim.draw_call(position, playback.rotation, playback.effect.tint))
}
