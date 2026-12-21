#[cfg(test)]
mod tests {
    use collision::{collect_live_colliders, live_world_matrix, Collider, ColliderCollector, ColliderShapeDef, ColliderSnapshot, CollisionPair, Contact, SysRecordCollider, SysRecordCollision};
    use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, FieldState, Gpu, Ledger, Logger, Matrix4x4, Nerve, NetworkModes, RecordOverride, Services, Severity, Vector3};
    use gameplay::built_in::facet::transform::transform3d::{update_transform3d, Transform3D};
    use gameplay::{context_3d::Context3D, form::Form, form_guid::FormGuid, form_ref::FormRef, traits::field_override::FieldOverride, traits::habit::Habit};

    fn state<'a>(fields: &'a [FieldState], name: &str) -> &'a serde_json::Value {
        fields
            .iter()
            .find(|f| f.field_name == name)
            .map(|f| &f.data)
            .unwrap_or_else(|| panic!("field '{}' missing from get_state", name))
    }

    fn snapshot(guid: u128, sensor: bool, group: u32, mask: u32) -> ColliderSnapshot {
        ColliderSnapshot {
            guid: FormGuid::from_u128(guid),
            matrix: Matrix4x4::default(),
            shape: ColliderShapeDef::default(),
            sensor,
            filter_group: group,
            filter_mask: mask,
        }
    }

    // ---------- defaults ----------

    #[test]
    fn collider_defaults() {
        let collider = Collider::default();
        assert_eq!(collider.shape, ColliderShapeDef::Box { size: Vector3::one() });
        assert!(!collider.sensor);
        assert_eq!(collider.filter_group, 0);
        assert_eq!(collider.filter_mask, 0);
    }

    // ---------- builder ----------

    #[test]
    fn builder_sets_every_field() {
        let collider = Collider::builder()
            .capsule_shape(0.4, 2.0)
            .sensor(true)
            .filter_group(2)
            .filter_mask(5)
            .build();
        assert_eq!(collider.shape, ColliderShapeDef::Capsule { radius: 0.4, height: 2.0 });
        assert!(collider.sensor);
        assert_eq!(collider.filter_group, 2);
        assert_eq!(collider.filter_mask, 5);
    }

    #[test]
    fn builder_shape_helpers_override_last_shape() {
        let collider = Collider::builder()
            .box_shape(Vector3::new(1.0, 2.0, 3.0))
            .sphere_shape(4.0)
            .build();
        assert_eq!(collider.shape, ColliderShapeDef::Sphere { diameter: 4.0 });
    }

    // ---------- filters ----------

    #[test]
    fn zero_mask_collides_with_everything() {
        let a = snapshot(1, false, 0, 0);
        let b = snapshot(2, false, 8, 0); // mask 0 => this collider accepts anything
        assert!(a.filter_allows(&b));
        assert!(b.filter_allows(&a));
    }

    #[test]
    fn matching_group_and_mask_allows() {
        let a = snapshot(1, false, 1, 2); // group 1, wants 2
        let b = snapshot(2, false, 2, 1); // group 2, wants 1
        assert!(a.filter_allows(&b));
        assert!(b.filter_allows(&a));
    }

    #[test]
    fn one_sided_mask_blocks() {
        // a wants 2 but b (group 4) does not want a's group
        let a = snapshot(1, false, 1, 2);
        let b = snapshot(2, false, 4, 0);
        assert!(!a.filter_allows(&b));
        assert!(!b.filter_allows(&a));
    }

    // ---------- shape encode / decode ----------

    #[test]
    fn shape_round_trips_through_encode_decode() {
        let shapes = vec![ColliderShapeDef::Box { size: Vector3::new(1.0, 2.0, 3.0) }, ColliderShapeDef::Sphere { diameter: 2.5 }, ColliderShapeDef::Capsule { radius: 0.5, height: 1.75 }];
        for shape in shapes {
            let decoded = ColliderShapeDef::decode(&shape.encode());
            assert_eq!(decoded, Some(shape.clone()), "failed to round trip {:?}", shape);
        }
    }

    #[test]
    fn decode_rejects_garbage() {
        assert_eq!(ColliderShapeDef::decode("triangle 1,2,3"), None);
        assert_eq!(ColliderShapeDef::decode(""), None);
        assert_eq!(ColliderShapeDef::decode("box"), None);
        assert_eq!(ColliderShapeDef::decode("box (1,2)"), None);
        assert_eq!(ColliderShapeDef::decode("sphere nope"), None);
    }

    // ---------- facet apply / get_state ----------

    #[test]
    fn apply_shape_updates() {
        let mut collider = Collider::default();
        collider.apply("shape", "sphere 3.0");
        assert_eq!(collider.shape, ColliderShapeDef::Sphere { diameter: 3.0 });
    }

    #[test]
    fn apply_bad_shape_keeps_current() {
        let mut collider = Collider::builder().sphere_shape(3.0).build();
        collider.apply("shape", "nonsense");
        assert_eq!(collider.shape, ColliderShapeDef::Sphere { diameter: 3.0 });
    }

    #[test]
    fn apply_sensor_group_mask() {
        let mut collider = Collider::default();
        collider.apply("sensor", "true");
        collider.apply("group", "4");
        collider.apply("mask", "1");
        assert!(collider.sensor);
        assert_eq!(collider.filter_group, 4);
        assert_eq!(collider.filter_mask, 1);
    }

    #[test]
    fn apply_bad_values_keep_current() {
        let mut collider = Collider::builder()
            .sensor(true)
            .filter_group(3)
            .filter_mask(7)
            .build();
        collider.apply("sensor", "maybe");
        collider.apply("group", "abc");
        collider.apply("mask", "xyz");
        assert!(collider.sensor);
        assert_eq!(collider.filter_group, 3);
        assert_eq!(collider.filter_mask, 7);
    }

    #[test]
    fn get_state_exposes_all_fields() {
        let collider = Collider::builder()
            .sphere_shape(2.0)
            .sensor(true)
            .filter_group(2)
            .filter_mask(9)
            .build();
        let fields = collider.get_state();
        assert_eq!(state(&fields, "shape").as_str(), Some("sphere 2"));
        assert_eq!(state(&fields, "sensor").as_bool(), Some(true));
        assert_eq!(state(&fields, "group").as_u64(), Some(2));
        assert_eq!(state(&fields, "mask").as_u64(), Some(9));
    }

    // ---------- pair helpers ----------

    #[test]
    fn pair_helpers_find_the_other_side() {
        let pair = CollisionPair {
            collider_a: snapshot(5, false, 0, 0),
            collider_b: snapshot(9, false, 0, 0),
            contact: Some(Contact {
                point: Vector3::zero(),
                normal_a: Vector3::new(1.0, 0.0, 0.0),
                normal_b: Vector3::new(-1.0, 0.0, 0.0),
            }),
        };
        assert!(pair.involves(FormGuid::from_u128(5)));
        assert!(pair.involves(FormGuid::from_u128(9)));
        assert!(!pair.involves(FormGuid::from_u128(1)));
        assert_eq!(pair.other_guid(FormGuid::from_u128(5)), Some(FormGuid::from_u128(9)));
        assert_eq!(pair.other_guid(FormGuid::from_u128(9)), Some(FormGuid::from_u128(5)));
        assert_eq!(pair.other_guid(FormGuid::from_u128(1)), None);
    }

    // ---------- records ----------

    #[test]
    fn collider_record_starts_empty() {
        let record = SysRecordCollider::default();
        assert!(record.colliders.is_empty());
    }

    #[test]
    fn collision_record_starts_empty() {
        let record = SysRecordCollision::default();
        assert!(record.overlaps.is_empty());
        assert!(record.started.is_empty());
        assert!(record.ended.is_empty());
    }

    #[test]
    fn collision_record_state_shows_counts() {
        let record = SysRecordCollision::default();
        let fields = record.get_state();
        assert_eq!(state(&fields, "overlaps").as_str(), Some("0"));
        assert_eq!(state(&fields, "started").as_str(), Some("0"));
        assert_eq!(state(&fields, "ended").as_str(), Some("0"));
    }

    // ---------- collector habit ----------

    // the ledger logs through the Services singleton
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

    fn new_context() -> Context3D {
        stand_up_services();
        Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new())))
    }

    // runs the collector once, without the transform walk, as it runs before it in a game
    fn collect(context: &mut Context3D) -> Vec<ColliderSnapshot> {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledger = Ledger::new(network.clone());
        let mut nerve = Nerve::new(network);
        ColliderCollector {}.did_tick(&mut ledger, context, &mut nerve);
        ledger.read::<SysRecordCollider>().colliders.clone()
    }

    fn position_of(colliders: &[ColliderSnapshot], form: &Form) -> Vector3 {
        colliders
            .iter()
            .find(|c| c.guid == form.instance_id())
            .expect("collider missing from the record")
            .matrix
            .extract_position()
    }

    fn assert_near(a: Vector3, b: Vector3) {
        assert!((a - b).magnitude() < 0.0001, "{:?} != {:?}", (a.x, a.y, a.z), (b.x, b.y, b.z));
    }

    #[test]
    fn collector_records_a_collider_spawned_this_tick_under_its_parent() {
        let mut context = new_context();
        let parent = context.spawner("parent").position(10.0, 0.0, 0.0).spawn();
        let kid = context
            .spawner("kid")
            .position(3.0, 0.0, 0.0)
            .facet(Collider::default())
            .spawn();
        FormRef::set_parent(kid.clone(), Some(parent));

        let colliders = collect(&mut context);
        assert_eq!(colliders.len(), 1);
        assert_near(position_of(&colliders, &kid), Vector3::new(13.0, 0.0, 0.0));
    }

    #[test]
    fn collector_records_this_ticks_move_not_the_cached_world_matrix() {
        let mut context = new_context();
        let form = context
            .spawner("mover")
            .position(1.0, 0.0, 0.0)
            .facet(Collider::default())
            .spawn();
        update_transform3d(&mut context);
        form.edit_facet::<Transform3D>(|t| t.position = Vector3::new(4.0, 2.0, 0.0));

        let colliders = collect(&mut context);
        assert_near(position_of(&colliders, &form), Vector3::new(4.0, 2.0, 0.0));
    }

    #[test]
    fn collector_passes_through_a_parent_without_transform() {
        stand_up_services();
        let world = std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new()));
        let mut context = Context3D::new(world.clone());
        let root = context.spawner("root").position(10.0, 0.0, 0.0).spawn();
        let entity = world.borrow_mut().spawn(());
        let plain = FormRef::new("plain", world.clone(), entity);
        let kid = context
            .spawner("kid")
            .position(1.0, 2.0, 3.0)
            .facet(Collider::default())
            .spawn();
        FormRef::set_parent(plain.clone(), Some(root));
        FormRef::set_parent(kid.clone(), Some(plain.clone()));

        assert!(live_world_matrix(&plain).is_none());
        let colliders = collect(&mut context);
        assert_near(position_of(&colliders, &kid), Vector3::new(11.0, 2.0, 3.0));
        assert_eq!(collect_live_colliders(&context).len(), 1);
    }
}
