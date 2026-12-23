use curio_core::{Color, Ledger, Nerve, NetworkModes, Vector3};
use gameplay::{
    context_3d::Context3D,
    traits::{habit::Habit, scope::Scope},
};
use habit::habit;
use lighting::SysRecordSun;
use rendering_static::{PrimitiveResolution, Primitives, RendererStatic};

/// Puts up the floor, a few blocks and the sun when the game starts.
#[habit]
pub struct Scene {}

impl Scope for Scene {
    fn is_enabled(&mut self, _: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all_peer()
    }
}

impl Habit for Scene {
    fn enable(&mut self, ledger: &mut Ledger, ctx: &mut Context3D, _: &mut Nerve) {
        ledger.write::<SysRecordSun>(|sun| {
            sun.direction = Vector3::new(0.4, -1.0, 0.3);
            sun.color = Color::new_hex("#fff4e0");
            sun.cast_shadows = true;
        });

        block(ctx, "floor", [0.0, -0.5, 0.0], [40.0, 1.0, 40.0], "#8a7f9a");
        block(ctx, "block", [-3.0, 0.5, 4.0], [1.0, 1.0, 1.0], "#f29ff5");
        block(ctx, "tower", [0.0, 1.5, 7.0], [1.5, 3.0, 1.5], "#fff8cb");
        block(ctx, "slab", [3.5, 0.25, 4.5], [2.5, 0.5, 1.5], "#9dd9a6");
    }
}

fn block(ctx: &mut Context3D, name: &str, position: [f32; 3], scale: [f32; 3], color: &str) {
    ctx.spawner(name)
        .position(position[0], position[1], position[2])
        .scale(scale[0], scale[1], scale[2])
        .facet(
            RendererStatic::builder()
                .asset(Some(Primitives::cube(PrimitiveResolution::Medium)))
                .tint(Color::new_hex(color))
                .build(),
        )
        .spawn();
}
