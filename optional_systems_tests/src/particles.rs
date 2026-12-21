#[cfg(test)]
mod tests {
    use curio_core::{Color, CurioNetwork, CurioNetworkParticipant, Ledger, NetworkModes, Quaternion, Vector3};
    use ext_particles::{
        Effect, EffectPosition, ExtensionsLedger, ParticleBillboard, ParticleBlend, ParticleBurst, ParticleColorKey, ParticleCommand, ParticleCurveKey, ParticleDrawCall, ParticleEffectAsset, ParticleEmitter, ParticleEmitterRequest, ParticleHandle, ParticleRng, ParticleShape, ParticleSheet,
        ParticleSimulation, ParticleSpace, ParticleState, SysRecordParticleSettings, SysRecordParticles, DEFAULT_MAX_PARTICLES,
    };
    use gameplay::form_guid::FormGuid;
    use gameplay::traits::field_override::FieldOverride;
    use std::sync::Arc;

    fn ledger() -> Ledger {
        Ledger::new(CurioNetwork::new(vec![CurioNetworkParticipant::new(1, NetworkModes::LocalPeer)], 0))
    }
    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }
    /// A long-lived effect that only emits what the test asks for.
    fn asset(edit: impl FnOnce(&mut ParticleEffectAsset)) -> Arc<ParticleEffectAsset> {
        let mut a = ParticleEffectAsset {
            rate: 0.0,
            lifetime: [100.0, 100.0],
            ..ParticleEffectAsset::default()
        };
        edit(&mut a);
        Arc::new(a)
    }
    fn sim(a: Arc<ParticleEffectAsset>, looping: bool) -> ParticleSimulation {
        ParticleSimulation::new(a, 7, looping)
    }
    fn tick(s: &mut ParticleSimulation, dt: f32) -> u32 {
        s.tick(dt, Vector3::zero(), Quaternion::identity(), 1.0, 1.0, u32::MAX)
    }
    fn draw(positions: Vec<Vector3>, blend: ParticleBlend, billboard: ParticleBillboard) -> ParticleDrawCall {
        let n = positions.len();
        ParticleDrawCall {
            texture: None,
            blend,
            billboard,
            stretch: 0.5,
            sheet: None,
            positions,
            velocities: vec![Vector3::new(0.0, 2.0, 0.0); n],
            sizes: vec![2.0; n],
            rotations: vec![0.0; n],
            colors: vec![Color::white(); n],
            frames: vec![0; n],
        }
    }

    // ---------- Effect ----------

    #[test]
    fn effect_defaults_play_once_at_the_origin() {
        let e = Effect::asset(5);
        assert_eq!(e.asset, 5);
        assert_eq!(e.position, EffectPosition::At(Vector3::zero()));
        assert_eq!(e.looping, None);
        assert_eq!(e.tint, Color::white());
        assert_eq!((e.rate_scale, e.scale, e.seed), (1.0, 1.0, None));
    }

    #[test]
    fn effect_builder_sets_every_field() {
        let r = Quaternion::from_euler(Vector3::new(0.0, 90.0, 0.0));
        let e = Effect::asset(5)
            .at(Vector3::new(1.0, 2.0, 3.0))
            .rotation(r)
            .looping(true)
            .tint(Color::red())
            .rate_scale(2.0)
            .scale(0.5)
            .seed(42);
        assert_eq!(e.position, EffectPosition::At(Vector3::new(1.0, 2.0, 3.0)));
        assert_eq!(e.rotation, r);
        assert_eq!(e.looping, Some(true));
        assert_eq!(e.tint, Color::red());
        assert_eq!((e.rate_scale, e.scale, e.seed), (2.0, 0.5, Some(42)));
    }

    // ---------- ParticleEffectAsset ----------

    #[test]
    fn empty_file_is_all_defaults() {
        assert_eq!(ParticleEffectAsset::parse("").unwrap(), ParticleEffectAsset::default());
        assert_eq!(ParticleEffectAsset::parse("rate: 3").unwrap().lifetime, ParticleEffectAsset::default().lifetime);
    }

    #[test]
    fn asset_yaml_parses_every_field() {
        let yaml = "
duration: 2
looping: true
rate: 30
bursts: [{time: 0.5, count: 12}, {count: 4}]
max_particles: 64
space: local
prewarm: true
shape: {type: cone, angle: 25, radius: 0.5}
lifetime: [0.5, 1.5]
speed: [2, 4]
size: [0.1, 0.3]
rotation: [0, 360]
spin: [-90, 90]
gravity: [0, -9.8, 0]
drag: 0.5
color: [{t: 0, color: [1, 0.8, 0.2, 1]}, {t: 1, color: [1, 0, 0, 0]}]
size_over_life: [{t: 0, value: 0.5}, {t: 1, value: 2}]
texture: 410
blend: additive
billboard: velocity
stretch: 0.25
sheet: {columns: 4, rows: 2, fps: 12, random_start: true}
";
        let a = ParticleEffectAsset::parse(yaml).unwrap();
        assert_eq!((a.duration, a.looping, a.rate, a.max_particles, a.prewarm), (2.0, true, 30.0, 64, true));
        assert_eq!(a.bursts, vec![ParticleBurst::new(0.5, 12), ParticleBurst::new(0.0, 4)]);
        assert_eq!(a.space, ParticleSpace::Local);
        assert_eq!(a.shape, ParticleShape::Cone { angle: 25.0, radius: 0.5 });
        assert_eq!((a.lifetime, a.speed, a.size, a.rotation, a.spin), ([0.5, 1.5], [2.0, 4.0], [0.1, 0.3], [0.0, 360.0], [-90.0, 90.0]));
        assert_eq!((a.gravity, a.drag), ([0.0, -9.8, 0.0], 0.5));
        assert_eq!(a.color, vec![ParticleColorKey::new(0.0, [1.0, 0.8, 0.2, 1.0]), ParticleColorKey::new(1.0, [1.0, 0.0, 0.0, 0.0])]);
        assert_eq!(a.size_over_life, vec![ParticleCurveKey::new(0.0, 0.5), ParticleCurveKey::new(1.0, 2.0)]);
        assert_eq!(a.texture, Some(410));
        assert_eq!((a.blend, a.billboard, a.stretch), (ParticleBlend::Additive, ParticleBillboard::Velocity, 0.25));
        assert_eq!(a.sheet, Some(ParticleSheet { columns: 4, rows: 2, fps: 12.0, random_start: true }));
    }

    #[test]
    fn every_shape_parses() {
        let shape = |s: &str| {
            ParticleEffectAsset::parse(&format!("shape: {s}"))
                .unwrap()
                .shape
        };
        assert_eq!(shape("{type: point}"), ParticleShape::Point);
        assert_eq!(shape("{type: sphere, radius: 2}"), ParticleShape::Sphere { radius: 2.0 });
        assert_eq!(shape("{type: box, size: [1, 2, 3]}"), ParticleShape::Box { size: [1.0, 2.0, 3.0] });
    }

    #[test]
    fn bad_asset_yaml_is_an_error() {
        assert!(ParticleEffectAsset::parse("rate: lots").is_err());
        assert!(ParticleEffectAsset::parse("raet: 3").is_err(), "a misspelt field should not be ignored");
        assert!(ParticleEffectAsset::parse("shape: {type: torus}").is_err());
        assert!(ParticleEffectAsset::parse("blend: glow").is_err());
    }

    #[test]
    fn empty_asset_emits_nothing() {
        let mut s = sim(Arc::new(ParticleEffectAsset::empty()), true);
        tick(&mut s, 1.0);
        assert_eq!(s.burst(10, Vector3::zero(), Quaternion::identity(), 1.0, 100), 0);
        assert!(s.particles().is_empty());
    }

    #[test]
    fn color_gradient_interpolates_and_holds_its_ends() {
        let a = asset(|a| a.color = vec![ParticleColorKey::new(0.2, [1.0, 0.0, 0.0, 1.0]), ParticleColorKey::new(0.6, [0.0, 0.0, 1.0, 0.0])]);
        assert_eq!(a.color_at(0.0), [1.0, 0.0, 0.0, 1.0]);
        let mid = a.color_at(0.4);
        assert!(
            mid.iter()
                .zip([0.5, 0.0, 0.5, 0.5])
                .all(|(a, b)| close(*a, b)),
            "{mid:?}"
        );
        assert_eq!(a.color_at(1.0), [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(ParticleEffectAsset::default().color_at(0.5), [1.0; 4]);
    }

    #[test]
    fn size_curve_interpolates_and_holds_its_ends() {
        let a = asset(|a| a.size_over_life = vec![ParticleCurveKey::new(0.0, 0.0), ParticleCurveKey::new(0.5, 1.0), ParticleCurveKey::new(1.0, 0.5)]);
        assert!(close(a.size_at(0.25), 0.5));
        assert!(close(a.size_at(0.75), 0.75));
        assert!(close(a.size_at(2.0), 0.5));
        assert_eq!(ParticleEffectAsset::default().size_at(0.3), 1.0);
    }

    #[test]
    fn max_lifetime_is_the_top_of_the_range() {
        assert_eq!(asset(|a| a.lifetime = [3.0, 1.0]).max_lifetime(), 3.0);
    }

    // ---------- ParticleRng ----------

    #[test]
    fn rng_is_repeatable_and_in_range() {
        let (mut a, mut b) = (ParticleRng::new(9), ParticleRng::new(9));
        for _ in 0..1000 {
            let v = a.next_f32();
            assert_eq!(v, b.next_f32());
            assert!((0.0..1.0).contains(&v));
            let r = a.range([2.0, 3.0]);
            b.range([2.0, 3.0]);
            assert!((2.0..=3.0).contains(&r));
        }
        assert_ne!(ParticleRng::new(1).next_u64(), ParticleRng::new(2).next_u64());
    }

    // ---------- ParticleSimulation ----------

    #[test]
    fn same_seed_gives_the_same_particles() {
        let a = asset(|a| {
            a.rate = 50.0;
            a.lifetime = [0.5, 2.0];
            a.speed = [1.0, 5.0];
            a.shape = ParticleShape::Sphere { radius: 1.0 };
            a.gravity = [0.0, -9.8, 0.0];
        });
        let run = |seed: u64| {
            let mut s = ParticleSimulation::new(a.clone(), seed, true);
            for _ in 0..60 {
                tick(&mut s, 1.0 / 60.0);
            }
            s.particles().to_vec()
        };
        assert!(!run(1).is_empty());
        assert_eq!(run(1), run(1));
        assert_ne!(run(1), run(2));
    }

    #[test]
    fn rate_emits_per_second_and_carries_fractions() {
        let mut s = sim(asset(|a| a.rate = 10.0), true);
        let mut emitted = 0;
        for _ in 0..30 {
            emitted += tick(&mut s, 1.0 / 30.0);
        }
        assert!((9..=10).contains(&emitted), "{emitted}");
        assert_eq!(s.particles().len() as u32, emitted);
    }

    #[test]
    fn rate_scale_multiplies_the_rate() {
        let mut s = sim(asset(|a| a.rate = 10.0), true);
        let emitted = s.tick(1.0, Vector3::zero(), Quaternion::identity(), 3.0, 1.0, u32::MAX);
        assert_eq!(emitted, 30);
    }

    #[test]
    fn bursts_fire_once_per_cycle() {
        let a = asset(|a| {
            a.duration = 1.0;
            a.bursts = vec![ParticleBurst::new(0.5, 4), ParticleBurst::new(0.0, 10)];
        });
        let mut s = sim(a.clone(), false);
        assert_eq!(tick(&mut s, 0.1), 10);
        assert_eq!(tick(&mut s, 0.1), 0);
        assert_eq!(tick(&mut s, 0.4), 4);
        assert_eq!(tick(&mut s, 1.0), 0, "a one-shot effect has no second cycle");

        // 2.875 s in exact steps: two whole cycles and both bursts of the third
        let mut looping = sim(a, true);
        let total: u32 = (0..23).map(|_| tick(&mut looping, 0.125)).sum();
        assert_eq!(total, 3 * 14);
    }

    #[test]
    fn one_long_frame_still_fires_every_cycle() {
        let a = asset(|a| {
            a.duration = 0.25;
            a.bursts = vec![ParticleBurst::new(0.0, 1)];
        });
        let mut s = sim(a, true);
        assert_eq!(tick(&mut s, 1.0), 4);
    }

    #[test]
    fn one_shot_stops_emitting_after_its_duration() {
        let mut s = sim(asset(|a| a.duration = 1.0), false);
        tick(&mut s, 0.5);
        assert!(!s.is_done_emitting());
        tick(&mut s, 0.6);
        assert!(s.is_done_emitting());

        let mut looping = sim(asset(|a| a.duration = 1.0), true);
        tick(&mut looping, 5.0);
        assert!(!looping.is_done_emitting());
    }

    #[test]
    fn particles_die_at_the_end_of_their_lifetime() {
        let mut s = sim(asset(|a| a.lifetime = [1.0, 1.0]), false);
        s.burst(5, Vector3::zero(), Quaternion::identity(), 1.0, 100);
        tick(&mut s, 0.9);
        assert_eq!(s.particles().len(), 5);
        tick(&mut s, 0.2);
        assert!(s.particles().is_empty());
    }

    #[test]
    fn stop_emitting_keeps_live_particles() {
        let mut s = sim(asset(|a| a.rate = 100.0), true);
        tick(&mut s, 0.1);
        let live = s.particles().len();
        s.stop_emitting();
        assert_eq!(tick(&mut s, 0.1), 0);
        assert_eq!(s.particles().len(), live);
    }

    #[test]
    fn the_asset_cap_and_the_budget_limit_emission() {
        let mut s = sim(asset(|a| a.max_particles = 8), true);
        assert_eq!(s.burst(20, Vector3::zero(), Quaternion::identity(), 1.0, 100), 8);
        assert_eq!(s.burst(20, Vector3::zero(), Quaternion::identity(), 1.0, 100), 0);

        let mut s = sim(asset(|_| {}), true);
        assert_eq!(s.burst(20, Vector3::zero(), Quaternion::identity(), 1.0, 3), 3);
    }

    #[test]
    fn gravity_and_drag_change_velocity() {
        let mut s = sim(
            asset(|a| {
                a.speed = [0.0, 0.0];
                a.gravity = [0.0, -10.0, 0.0];
            }),
            true,
        );
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        tick(&mut s, 0.5);
        let p = s.particles()[0];
        assert!(close(p.velocity.y, -5.0));
        assert!(p.position.y < 0.0);

        let mut s = sim(
            asset(|a| {
                a.speed = [4.0, 4.0];
                a.drag = 1.0;
            }),
            true,
        );
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        tick(&mut s, 0.5);
        assert!(close(s.particles()[0].velocity.magnitude(), 2.0));
    }

    #[test]
    fn spin_turns_particles() {
        let mut s = sim(asset(|a| a.spin = [90.0, 90.0]), true);
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        tick(&mut s, 1.0);
        assert!(close(s.particles()[0].rotation, std::f32::consts::FRAC_PI_2));
    }

    #[test]
    fn shapes_place_particles_inside_them() {
        let origin = Vector3::new(10.0, 0.0, 0.0);
        let spawn = |shape: ParticleShape| {
            let mut s = sim(asset(|a| a.shape = shape), true);
            s.burst(200, origin, Quaternion::identity(), 1.0, 1000);
            s.particles().to_vec()
        };
        for p in spawn(ParticleShape::Point) {
            assert_eq!(p.position, origin);
            assert!(close(p.velocity.magnitude(), 1.0));
        }
        for p in spawn(ParticleShape::Sphere { radius: 2.0 }) {
            assert!((p.position - origin).magnitude() <= 2.0 + 1e-4);
        }
        for p in spawn(ParticleShape::Box { size: [2.0, 4.0, 6.0] }) {
            let d = p.position - origin;
            assert!(d.x.abs() <= 1.0 && d.y.abs() <= 2.0 && d.z.abs() <= 3.0);
        }
        let min_cos = 30.0f32.to_radians().cos();
        for p in spawn(ParticleShape::Cone { angle: 30.0, radius: 1.0 }) {
            let d = p.position - origin;
            assert!(close(d.y, 0.0) && (d.x * d.x + d.z * d.z).sqrt() <= 1.0 + 1e-4);
            assert!(p.velocity.y >= min_cos - 1e-4, "{:?} leaves the cone", p.velocity);
        }
    }

    #[test]
    fn rotation_turns_the_shape_and_scale_grows_it() {
        let a = asset(|a| a.shape = ParticleShape::Cone { angle: 0.0, radius: 0.0 });
        let mut s = sim(a, true);
        let down = Quaternion::from_euler(Vector3::new(180.0, 0.0, 0.0));
        s.burst(1, Vector3::zero(), down, 3.0, 1);
        let p = s.particles()[0];
        assert!(close(p.velocity.y, -3.0), "{:?}", p.velocity);
        assert!(close(p.size, 0.75));
    }

    #[test]
    fn local_space_particles_move_with_the_effect() {
        let mut s = sim(
            asset(|a| {
                a.space = ParticleSpace::Local;
                a.speed = [0.0, 0.0];
            }),
            true,
        );
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        let moved = Vector3::new(5.0, 0.0, 0.0);
        assert_eq!(
            s.draw_call(moved, Quaternion::identity(), Color::white())
                .positions,
            vec![moved]
        );

        let mut world = sim(asset(|a| a.speed = [0.0, 0.0]), true);
        world.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        assert_eq!(
            world
                .draw_call(moved, Quaternion::identity(), Color::white())
                .positions,
            vec![Vector3::zero()]
        );
    }

    #[test]
    fn prewarm_starts_a_looping_effect_full() {
        let a = asset(|a| {
            a.rate = 20.0;
            a.duration = 1.0;
            a.prewarm = true;
        });
        let mut s = sim(a.clone(), true);
        let emitted = s.prewarm(Vector3::zero(), Quaternion::identity(), 1.0, 1.0, u32::MAX);
        assert!((19..=20).contains(&emitted), "{emitted}");
        let mut one_shot = sim(a, false);
        assert_eq!(one_shot.prewarm(Vector3::zero(), Quaternion::identity(), 1.0, 1.0, u32::MAX), 0);
    }

    #[test]
    fn draw_call_applies_colour_size_and_frame_over_life() {
        let a = asset(|a| {
            a.lifetime = [2.0, 2.0];
            a.size = [1.0, 1.0];
            a.color = vec![ParticleColorKey::new(0.0, [1.0, 1.0, 1.0, 1.0]), ParticleColorKey::new(1.0, [0.0, 0.0, 0.0, 0.0])];
            a.size_over_life = vec![ParticleCurveKey::new(0.0, 1.0), ParticleCurveKey::new(1.0, 3.0)];
            a.sheet = Some(ParticleSheet { columns: 2, rows: 2, fps: 0.0, random_start: false });
            a.texture = Some(3);
            a.blend = ParticleBlend::Additive;
        });
        let mut s = sim(a, true);
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        tick(&mut s, 1.0);
        let call = s.draw_call(Vector3::zero(), Quaternion::identity(), Color::new_01(1.0, 0.0, 1.0, 1.0));
        assert_eq!(call.len(), 1);
        assert_eq!((call.texture, call.blend), (Some(3), ParticleBlend::Additive));
        assert!(close(call.sizes[0], 2.0));
        assert_eq!(call.colors[0], Color::new_01(0.5, 0.0, 0.5, 0.5));
        assert_eq!(call.frames[0], 2);
    }

    #[test]
    fn flipbook_with_fps_loops_its_frames() {
        let a = asset(|a| a.sheet = Some(ParticleSheet { columns: 2, rows: 1, fps: 4.0, random_start: false }));
        let mut s = sim(a, true);
        s.burst(1, Vector3::zero(), Quaternion::identity(), 1.0, 1);
        tick(&mut s, 0.75);
        assert_eq!(
            s.draw_call(Vector3::zero(), Quaternion::identity(), Color::white())
                .frames[0],
            1
        );
        tick(&mut s, 0.25);
        assert_eq!(
            s.draw_call(Vector3::zero(), Quaternion::identity(), Color::white())
                .frames[0],
            0
        );
    }

    // ---------- ParticleDrawCall::quads ----------

    #[test]
    fn camera_billboards_face_the_camera() {
        let call = draw(vec![Vector3::new(0.0, 0.0, 5.0)], ParticleBlend::Alpha, ParticleBillboard::Camera);
        let q = call.quads(Vector3::zero(), Quaternion::identity())[0];
        let forward = Quaternion::identity() * Vector3::forward();
        assert!(close(Vector3::dot(q.axis_x, forward), 0.0) && close(Vector3::dot(q.axis_y, forward), 0.0));
        assert!(close(q.axis_x.magnitude(), 1.0) && close(q.axis_y.magnitude(), 1.0), "half of size 2");
        assert_eq!(q.uv, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(q.color, [1.0; 4]);
    }

    #[test]
    fn rotation_spins_a_billboard_in_its_plane() {
        let mut call = draw(vec![Vector3::new(0.0, 0.0, 5.0)], ParticleBlend::Alpha, ParticleBillboard::Camera);
        let flat = call.quads(Vector3::zero(), Quaternion::identity())[0];
        call.rotations[0] = std::f32::consts::FRAC_PI_2;
        let spun = call.quads(Vector3::zero(), Quaternion::identity())[0];
        assert!(close(Vector3::dot(spun.axis_x, flat.axis_y), 1.0));
    }

    #[test]
    fn alpha_quads_come_back_far_to_near_and_additive_in_order() {
        let positions = vec![Vector3::new(0.0, 0.0, 2.0), Vector3::new(0.0, 0.0, 9.0), Vector3::new(0.0, 0.0, 5.0)];
        let z = |b: ParticleBlend| {
            draw(positions.clone(), b, ParticleBillboard::Camera)
                .quads(Vector3::zero(), Quaternion::identity())
                .iter()
                .map(|q| q.center.z)
                .collect::<Vec<f32>>()
        };
        assert_eq!(z(ParticleBlend::Alpha), vec![9.0, 5.0, 2.0]);
        assert_eq!(z(ParticleBlend::Additive), vec![2.0, 9.0, 5.0]);
    }

    #[test]
    fn velocity_billboards_stretch_along_their_travel() {
        let call = draw(vec![Vector3::new(0.0, 0.0, 5.0)], ParticleBlend::Additive, ParticleBillboard::Velocity);
        let q = call.quads(Vector3::zero(), Quaternion::identity())[0];
        // speed 2, stretch 0.5: half length 1 + 2 * 0.5 / 2
        assert!(close(q.axis_y.y, 1.5) && close(q.axis_y.x, 0.0));
        assert!(close(q.axis_x.magnitude(), 1.0) && close(q.axis_x.y, 0.0));
    }

    #[test]
    fn flat_billboards_lie_on_the_ground() {
        let call = draw(vec![Vector3::zero()], ParticleBlend::Alpha, ParticleBillboard::Flat);
        let q = call.quads(Vector3::new(3.0, 4.0, 0.0), Quaternion::identity())[0];
        assert!(close(q.axis_x.y, 0.0) && close(q.axis_y.y, 0.0));
    }

    #[test]
    fn sheet_frames_pick_their_cell() {
        let mut call = draw(vec![Vector3::zero()], ParticleBlend::Alpha, ParticleBillboard::Camera);
        call.sheet = Some(ParticleSheet { columns: 4, rows: 2, fps: 0.0, random_start: false });
        call.frames[0] = 5;
        assert_eq!(call.quads(Vector3::new(0.0, 0.0, -5.0), Quaternion::identity())[0].uv, [0.25, 0.5, 0.5, 1.0]);
    }

    // ---------- SysRecordParticles ----------

    #[test]
    fn play_adds_a_playing_effect_at_its_position() {
        let mut r = SysRecordParticles::default();
        let h = r.play(Effect::asset(1).at(Vector3::new(1.0, 2.0, 3.0)));
        let p = r.playback(h).unwrap();
        assert_eq!(p.state, ParticleState::Playing);
        assert_eq!(p.position, Some(Vector3::new(1.0, 2.0, 3.0)));
        assert_eq!(p.live_particles, 0);
    }

    #[test]
    fn handles_are_unique_and_unknown_ones_read_finished() {
        let mut r = SysRecordParticles::default();
        let a = r.play(Effect::asset(1));
        let b = r.play(Effect::asset(1));
        assert_ne!(a, b);
        assert_eq!(r.state(ParticleHandle(999)), ParticleState::Finished);
    }

    #[test]
    fn follow_waits_for_a_position() {
        let mut r = SysRecordParticles::default();
        let mut e = Effect::asset(1);
        e.position = EffectPosition::Follow(FormGuid::from_u128(12));
        let h = r.play(e);
        assert_eq!(r.playback(h).unwrap().position, None);
    }

    #[test]
    fn pause_resume_stop_move_through_states() {
        let mut r = SysRecordParticles::default();
        let h = r.play(Effect::asset(1));
        r.pause(h);
        assert_eq!(r.state(h), ParticleState::Paused);
        r.resume(h);
        assert_eq!(r.state(h), ParticleState::Playing);
        r.pause(h);
        r.stop(h);
        assert_eq!(r.state(h), ParticleState::Stopping);
        r.resume(h);
        assert_eq!(r.state(h), ParticleState::Stopping, "a stopping effect cannot be resumed");
    }

    #[test]
    fn clear_removes_the_effect_and_its_bursts() {
        let mut r = SysRecordParticles::default();
        let h = r.play(Effect::asset(1));
        let other = r.play(Effect::asset(1));
        r.burst(h, 5);
        r.burst(other, 3);
        r.clear(h);
        assert_eq!(r.state(h), ParticleState::Finished);
        assert_eq!(r.commands, vec![ParticleCommand::Burst { handle: other, count: 3 }]);
    }

    #[test]
    fn bursts_are_queued_only_for_live_effects() {
        let mut r = SysRecordParticles::default();
        let h = r.play(Effect::asset(1));
        r.burst(h, 0);
        r.burst(ParticleHandle(77), 4);
        assert!(r.commands.is_empty());
        r.burst(h, 4);
        assert_eq!(r.commands, vec![ParticleCommand::Burst { handle: h, count: 4 }]);
    }

    #[test]
    fn setters_change_the_playing_effect() {
        let mut r = SysRecordParticles::default();
        let h = r.play(Effect::asset(1));
        r.set_rate_scale(h, 0.5);
        r.set_tint(h, Color::blue());
        let turned = Quaternion::from_euler(Vector3::new(0.0, 45.0, 0.0));
        r.set_transform(h, Vector3::new(0.0, 1.0, 0.0), turned);
        let p = r.playback(h).unwrap();
        assert_eq!((p.effect.rate_scale, p.effect.tint), (0.5, Color::blue()));
        assert_eq!((p.position, p.rotation), (Some(Vector3::new(0.0, 1.0, 0.0)), turned));

        let mut follow = Effect::asset(1);
        follow.position = EffectPosition::Follow(FormGuid::from_u128(3));
        let f = r.play(follow);
        r.set_transform(f, Vector3::one(), turned);
        assert_eq!(r.playback(f).unwrap().position, None, "a followed effect is placed by its Form");
    }

    // ---------- LedgerParticles ----------

    #[test]
    fn ledger_particles_plays_pauses_stops_and_clears() {
        let mut l = ledger();
        let h = l.particles().play(Effect::asset(1).looping(true));
        assert!(l.particles().is_playing(h));
        l.particles().pause(h);
        assert_eq!(l.particles().state(h), ParticleState::Paused);
        l.particles().resume(h);
        l.particles().burst(h, 6);
        l.particles().set_tint(h, Color::green());
        l.particles().set_rate_scale(h, 2.0);
        l.particles()
            .set_transform(h, Vector3::one(), Quaternion::identity());
        assert_eq!(l.read::<SysRecordParticles>().commands.len(), 1);
        assert_eq!(
            l.read::<SysRecordParticles>()
                .playback(h)
                .unwrap()
                .effect
                .tint,
            Color::green()
        );
        assert_eq!(l.particles().live_particles(h), 0);
        l.particles().stop(h);
        assert_eq!(l.particles().state(h), ParticleState::Stopping);
        l.particles().clear(h);
        assert_eq!(l.particles().state(h), ParticleState::Finished);
    }

    #[test]
    fn particle_cap_defaults_and_can_be_set() {
        let mut l = ledger();
        assert_eq!(l.read::<SysRecordParticleSettings>().cap(), DEFAULT_MAX_PARTICLES);
        l.particles().set_max_particles(500);
        assert_eq!(l.read::<SysRecordParticleSettings>().cap(), 500);
    }

    // ---------- ParticleEmitter ----------

    #[test]
    fn emitter_builder_and_defaults() {
        let e = ParticleEmitter::builder()
            .effect(4)
            .play_on_spawn(true)
            .looping(true)
            .follow(false)
            .scale(2.0)
            .build();
        assert_eq!((e.effect, e.play_on_spawn, e.looping, e.follow, e.scale), (Some(4), true, Some(true), Some(false), Some(2.0)));
        assert!(ParticleEmitter::default().is_following());
    }

    #[test]
    fn emitter_makes_an_effect_that_follows_or_stays_put() {
        let place = (Vector3::new(1.0, 0.0, 0.0), Quaternion::from_euler(Vector3::new(0.0, 30.0, 0.0)));
        assert!(ParticleEmitter::default()
            .to_effect(FormGuid::from_u128(9), place.0, place.1)
            .is_none());
        let follow = ParticleEmitter::builder().effect(4).scale(2.0).build();
        let e = follow
            .to_effect(FormGuid::from_u128(9), place.0, place.1)
            .unwrap();
        assert_eq!((e.position, e.scale, e.looping), (EffectPosition::Follow(FormGuid::from_u128(9)), 2.0, None));
        let stay = ParticleEmitter::builder()
            .effect(4)
            .follow(false)
            .looping(false)
            .build();
        let e = stay
            .to_effect(FormGuid::from_u128(9), place.0, place.1)
            .unwrap();
        assert_eq!((e.position, e.rotation, e.looping), (EffectPosition::At(place.0), place.1, Some(false)));
    }

    #[test]
    fn emitter_apply_reads_composition_fields_and_keeps_bad_values() {
        let mut e = ParticleEmitter::default();
        for (f, v) in [("effect", "12"), ("play_on_spawn", "true"), ("looping", "false"), ("follow", "false"), ("scale", "0.5")] {
            e.apply(f, v);
        }
        assert_eq!((e.effect, e.play_on_spawn, e.looping, e.follow, e.scale), (Some(12), true, Some(false), Some(false), Some(0.5)));
        e.apply("scale", "huge");
        e.apply("effect", "");
        assert_eq!((e.effect, e.scale), (Some(12), Some(0.5)));
        let state = e.get_state();
        assert_eq!(state.len(), 5);
    }

    #[test]
    fn emitter_control_calls_queue_a_request() {
        let mut e = ParticleEmitter::default();
        e.play();
        assert_eq!(e.request, Some(ParticleEmitterRequest::Play));
        e.pause();
        assert_eq!(e.request, Some(ParticleEmitterRequest::Pause));
        e.resume();
        assert_eq!(e.request, Some(ParticleEmitterRequest::Resume));
        e.stop();
        assert_eq!(e.request, Some(ParticleEmitterRequest::Stop));
        e.clear();
        assert_eq!(e.request, Some(ParticleEmitterRequest::Clear));
    }
}

#[cfg(test)]
mod habits {
    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Gpu, Ledger, Logger, Nerve, NetworkModes, Quaternion, Services, Severity, Vector3};
    use ext_particles::{Effect, EffectPosition, ExtensionsLedger, ParticleEmitter, ParticleHandle, ParticleState, SysRecordParticles};
    use gameplay::{
        built_in::facet::transform::transform3d::{update_transform3d, Transform3D},
        context_3d::Context3D,
        form::Form,
        traits::habit::Habit,
    };

    // the ledger and context log through the Services singleton
    fn stand_up_services() {
        static SERVICES: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            let null_void: *const () = std::ptr::null();
            let services: *mut Services = Box::into_raw(Box::new(Services {
                logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
                assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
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
            true
        });
        assert!(*SERVICES);
    }
    struct World {
        context: Context3D,
        ledger: Ledger,
        nerve: Nerve,
    }
    fn world() -> World {
        stand_up_services();
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(1, NetworkModes::LocalPeer)], 0);
        World {
            context: Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new()))),
            ledger: Ledger::new(network.clone()),
            nerve: Nerve::new(network),
        }
    }
    /// One frame: world matrices, then the emitter habit, then the position habit.
    fn tick(w: &mut World) {
        update_transform3d(&mut w.context);
        ext_particles::habit::update_particle_emitters::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        ext_particles::habit::update_particle_positions::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
    }
    /// One frame in the game's order: ctor-registered habits run before the transform walk.
    fn tick_game_order(w: &mut World) {
        ext_particles::habit::update_particle_emitters::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        ext_particles::habit::update_particle_positions::Instance {}.tick(&mut w.ledger, &mut w.context, &mut w.nerve);
        update_transform3d(&mut w.context);
    }
    fn emitter_form(w: &mut World, emitter: ParticleEmitter) -> Form {
        w.context
            .spawner("torch")
            .position(2.0, 0.0, 5.0)
            .facet(emitter)
            .spawn()
    }
    fn handle(form: &Form) -> Option<ParticleHandle> {
        form.get_facet::<ParticleEmitter>().unwrap().handle
    }

    #[test]
    fn play_on_spawn_starts_an_effect_that_follows_the_form() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let h = handle(&form).expect("emitter did not start");
        let record = w.ledger.read::<SysRecordParticles>();
        let p = record.playback(h).unwrap();
        assert_eq!(p.state, ParticleState::Playing);
        assert_eq!(p.effect.position, EffectPosition::Follow(form.instance_id()));
        assert_eq!(p.position, Some(Vector3::new(2.0, 0.0, 5.0)));
    }

    #[test]
    fn emitter_without_play_on_spawn_waits_for_play() {
        let mut w = world();
        let form = emitter_form(&mut w, ParticleEmitter::builder().effect(1).build());
        tick(&mut w);
        assert!(handle(&form).is_none());
        form.edit_facet::<ParticleEmitter>(|e| e.play());
        tick(&mut w);
        assert!(handle(&form).is_some());
    }

    #[test]
    fn emitter_that_does_not_follow_stays_where_it_started() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .follow(false)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        form.edit_facet::<Transform3D>(|t| t.position = Vector3::new(9.0, 0.0, 0.0));
        tick(&mut w);
        let h = handle(&form).unwrap();
        assert_eq!(
            w.ledger
                .read::<SysRecordParticles>()
                .playback(h)
                .unwrap()
                .position,
            Some(Vector3::new(2.0, 0.0, 5.0))
        );
    }

    #[test]
    fn emitter_pause_resume_stop_and_clear() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let h = handle(&form).unwrap();
        form.edit_facet::<ParticleEmitter>(|e| e.pause());
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(h), ParticleState::Paused);
        form.edit_facet::<ParticleEmitter>(|e| e.resume());
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(h), ParticleState::Playing);
        form.edit_facet::<ParticleEmitter>(|e| e.stop());
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(h), ParticleState::Stopping);
        form.edit_facet::<ParticleEmitter>(|e| e.clear());
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(h), ParticleState::Finished);
        assert!(handle(&form).is_none());
    }

    #[test]
    fn play_again_restarts_the_emitter() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let first = handle(&form).unwrap();
        form.edit_facet::<ParticleEmitter>(|e| e.play());
        tick(&mut w);
        let second = handle(&form).unwrap();
        assert_ne!(first, second);
        assert_eq!(w.ledger.particles().state(first), ParticleState::Finished);
    }

    #[test]
    fn disabling_the_form_clears_and_enabling_restarts() {
        let mut w = world();
        let mut form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        let first = handle(&form).unwrap();
        form.set_enabled(false);
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(first), ParticleState::Finished);
        assert!(handle(&form).is_none());
        form.set_enabled(true);
        tick(&mut w);
        let again = handle(&form).expect("enabling did not restart the effect");
        assert_eq!(w.ledger.particles().state(again), ParticleState::Playing);
    }

    #[test]
    fn a_stopped_emitter_stays_off_after_a_disable() {
        let mut w = world();
        let mut form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick(&mut w);
        form.edit_facet::<ParticleEmitter>(|e| e.stop());
        tick(&mut w);
        form.set_enabled(false);
        tick(&mut w);
        form.set_enabled(true);
        tick(&mut w);
        assert!(handle(&form).is_none());
    }

    #[test]
    fn emitter_on_a_disabled_form_does_not_start_until_enabled() {
        let mut w = world();
        let mut form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        form.set_enabled(false);
        tick(&mut w);
        assert!(handle(&form).is_none());
        form.set_enabled(true);
        tick(&mut w);
        assert!(handle(&form).is_some());
    }

    #[test]
    fn follow_effect_moves_and_turns_with_its_form() {
        let mut w = world();
        let form = w.context.spawner("mover").position(1.0, 0.0, 0.0).spawn();
        let h = w.ledger.particles().play(Effect::asset(1).follow(&form));
        tick(&mut w);
        assert_eq!(
            w.ledger
                .read::<SysRecordParticles>()
                .playback(h)
                .unwrap()
                .position,
            Some(Vector3::new(1.0, 0.0, 0.0))
        );
        let turned = Quaternion::from_euler(Vector3::new(0.0, 90.0, 0.0));
        form.edit_facet::<Transform3D>(|t| {
            t.position = Vector3::new(4.0, 0.0, 0.0);
            t.rotation = turned;
        });
        tick(&mut w);
        let record = w.ledger.read::<SysRecordParticles>();
        let p = record.playback(h).unwrap();
        assert_eq!(p.position, Some(Vector3::new(4.0, 0.0, 0.0)));
        let facing = p.rotation * Vector3::forward();
        let expected = turned * Vector3::forward();
        assert!((facing - expected).magnitude() < 1e-3, "{facing} vs {expected}");
    }

    #[test]
    fn follow_effect_stops_when_its_form_is_destroyed() {
        let mut w = world();
        let form = w.context.spawner("mover").spawn();
        let h = w
            .ledger
            .particles()
            .play(Effect::asset(1).looping(true).follow(&form));
        tick(&mut w);
        form.destroy();
        tick(&mut w);
        assert_eq!(w.ledger.particles().state(h), ParticleState::Stopping);
    }

    #[test]
    fn fixed_emitter_on_a_new_form_starts_at_the_form_before_the_transform_walk() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .follow(false)
                .play_on_spawn(true)
                .build(),
        );
        tick_game_order(&mut w);
        tick_game_order(&mut w);
        let h = handle(&form).unwrap();
        let record = w.ledger.read::<SysRecordParticles>();
        let p = record.playback(h).unwrap();
        assert_eq!(p.effect.position, EffectPosition::At(Vector3::new(2.0, 0.0, 5.0)));
        assert_eq!(p.position, Some(Vector3::new(2.0, 0.0, 5.0)));
    }

    #[test]
    fn fixed_emitter_on_a_child_starts_at_its_world_position_before_the_transform_walk() {
        let mut w = world();
        let parent = w.context.spawner("wall").position(10.0, 0.0, 0.0).spawn();
        let child = w
            .context
            .spawner("torch")
            .position(1.0, 2.0, 0.0)
            .facet(
                ParticleEmitter::builder()
                    .effect(1)
                    .follow(false)
                    .play_on_spawn(true)
                    .build(),
            )
            .spawn();
        child.set_parent(Some(parent.clone()));
        tick_game_order(&mut w);
        let h = handle(&child).unwrap();
        let record = w.ledger.read::<SysRecordParticles>();
        let position = record.playback(h).unwrap().position.unwrap();
        assert!((position - Vector3::new(11.0, 2.0, 0.0)).magnitude() < 1e-4, "{position}");
    }

    #[test]
    fn follow_emitter_on_a_new_form_starts_at_the_form_before_the_transform_walk() {
        let mut w = world();
        let form = emitter_form(
            &mut w,
            ParticleEmitter::builder()
                .effect(1)
                .play_on_spawn(true)
                .build(),
        );
        tick_game_order(&mut w);
        let h = handle(&form).unwrap();
        assert_eq!(
            w.ledger
                .read::<SysRecordParticles>()
                .playback(h)
                .unwrap()
                .position,
            Some(Vector3::new(2.0, 0.0, 5.0))
        );
    }

    #[test]
    fn follow_effect_uses_this_ticks_move_before_the_transform_walk() {
        let mut w = world();
        let form = w.context.spawner("mover").position(1.0, 0.0, 0.0).spawn();
        let h = w.ledger.particles().play(Effect::asset(1).follow(&form));
        tick_game_order(&mut w);
        form.edit_facet::<Transform3D>(|t| t.position = Vector3::new(4.0, 0.0, 0.0));
        tick_game_order(&mut w);
        assert_eq!(
            w.ledger
                .read::<SysRecordParticles>()
                .playback(h)
                .unwrap()
                .position,
            Some(Vector3::new(4.0, 0.0, 0.0))
        );
    }
}
