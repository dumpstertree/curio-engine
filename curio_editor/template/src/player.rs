use camera::Camera;
use curio_core::{Ledger, Nerve, NetworkModes};
use gameplay::{
    context_3d::Context3D,
    form::Form,
    traits::{habit::Habit, scope::Scope},
};
use habit::habit;
use input::ExtensionsLedger as _;
use time::ExtensionsLedger as _;

const SPEED: f32 = 5.0;

/// A camera that walks around with the "walking" scheme's keys.
#[habit]
pub struct Player {
    camera: Option<Form>,
}

impl Scope for Player {
    fn is_enabled(&mut self, _: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all_peer()
    }
}

impl Habit for Player {
    fn enable(&mut self, _: &mut Ledger, ctx: &mut Context3D, _: &mut Nerve) {
        let camera = ctx
            .spawner("camera")
            .position(0.0, 2.0, -4.0)
            .rotation(8.0, 0.0, 0.0)
            .facet(Camera::builder().fov(60.0).build())
            .spawn();
        self.camera = Some(camera);
    }

    fn tick(&mut self, ledger: &mut Ledger, _: &mut Context3D, _: &mut Nerve) {
        let input = ledger.input();
        let keys = input.scheme("walking");
        let step = SPEED * ledger.time().scaled_delta_time;
        let toward = |positive: &str, negative: &str| (keys.is_down(positive) as i32 - keys.is_down(negative) as i32) as f32 * step;

        let Some(camera) = &self.camera else { return };
        if let Some(mut position) = camera.transform_position() {
            // the camera looks along +Z, which puts +X on its left
            position.x += toward("left", "right");
            position.z += toward("forward", "back");
            camera.set_transform_position(position);
        }
    }
}
