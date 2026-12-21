pub use asset::particle_effect_asset::ParticleEffectAsset;
pub use data::effect::Effect;
pub use data::effect_position::EffectPosition;
pub use data::particle::Particle;
pub use data::particle_billboard::ParticleBillboard;
pub use data::particle_blend::ParticleBlend;
pub use data::particle_burst::ParticleBurst;
pub use data::particle_color_key::ParticleColorKey;
pub use data::particle_command::ParticleCommand;
pub use data::particle_curve_key::ParticleCurveKey;
pub use data::particle_draw_call::ParticleDrawCall;
pub use data::particle_emitter_request::ParticleEmitterRequest;
pub use data::particle_handle::ParticleHandle;
pub use data::particle_playback::ParticlePlayback;
pub use data::particle_quad::ParticleQuad;
pub use data::particle_rng::ParticleRng;
pub use data::particle_shape::ParticleShape;
pub use data::particle_sheet::ParticleSheet;
pub use data::particle_simulation::ParticleSimulation;
pub use data::particle_space::ParticleSpace;
pub use data::particle_state::ParticleState;
pub use ext::extensions_ledger::ExtensionsLedger;
pub use ext::ledger_particles::LedgerParticles;
pub use facet::particle_emitter::ParticleEmitter;
pub use facet::particle_emitter_builder::ParticleEmitterBuilder;
pub use record::sys_record_particle_draws::SysRecordParticleDraws;
pub use record::sys_record_particle_settings::SysRecordParticleSettings;
pub use record::sys_record_particles::SysRecordParticles;

/// The total particle cap per instance when `SysRecordParticleSettings::max_particles` is left at 0.
pub const DEFAULT_MAX_PARTICLES: u32 = 10_000;

pub(crate) mod asset {
    pub(crate) mod particle_effect_asset;
}
pub(crate) mod data {
    pub(crate) mod effect;
    pub(crate) mod effect_position;
    pub(crate) mod particle;
    pub(crate) mod particle_billboard;
    pub(crate) mod particle_blend;
    pub(crate) mod particle_burst;
    pub(crate) mod particle_color_key;
    pub(crate) mod particle_command;
    pub(crate) mod particle_curve_key;
    pub(crate) mod particle_draw_call;
    pub(crate) mod particle_emitter_request;
    pub(crate) mod particle_handle;
    pub(crate) mod particle_playback;
    pub(crate) mod particle_quad;
    pub(crate) mod particle_rng;
    pub(crate) mod particle_shape;
    pub(crate) mod particle_sheet;
    pub(crate) mod particle_simulation;
    pub(crate) mod particle_space;
    pub(crate) mod particle_state;
}
pub(crate) mod ext {
    pub(crate) mod extensions_ledger;
    pub(crate) mod ledger_particles;
}
pub(crate) mod facet {
    pub(crate) mod particle_emitter;
    pub(crate) mod particle_emitter_builder;
}
pub mod habit {
    pub mod update_particle_emitters;
    pub mod update_particle_positions;
}
pub(crate) mod live {
    pub(crate) mod live_world_matrix;
}
pub(crate) mod record {
    pub(crate) mod sys_record_particle_draws;
    pub(crate) mod sys_record_particle_settings;
    pub(crate) mod sys_record_particles;
}
