use crate::preview::{PreviewBounds, PreviewReport, PreviewRequest, PreviewScene, PreviewUiBox, PREVIEW_REPORT, PREVIEW_REQUEST};
use camera::Camera;
use curio_core::{Color, Composition, Ledger, Nerve, NetworkModes, Quaternion, Vector3};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    form::Form,
    traits::{habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use glam::{Mat4, Quat, Vec3};
use habit::habit;
use lighting::Light;
use rendering_dynamic::facet::renderer_dynamic::RendererDynamic;
use rendering_static::RendererStatic;
use std::sync::Arc;
use ui_overlay::{SysRecordUi, UiNode};

/// Spawns the scene the editor asked for (`PREVIEW_REQUEST`) into the preview Curio, keeps the camera on the
/// editor's orbit and reports what it found (`PREVIEW_REPORT`). Linked only into the editor, so games never run it.
#[habit]
pub struct PreviewStage {
    started: bool,
    generation: u64,
    asset_epoch: u64,
    camera: Option<Form>,
    content: Option<Form>,
    /// every spawned composition form with its child-index path from the root
    paths: Vec<(Form, Vec<usize>)>,
}

impl Scope for PreviewStage {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all()
    }
}

impl Habit for PreviewStage {
    fn tick(&mut self, ledger: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        let request = PREVIEW_REQUEST.lock().clone();

        if self.camera.is_none() {
            self.camera = Some(
                world
                    .spawner("preview-camera")
                    .facet(Camera::builder().build())
                    .spawn(),
            );
            world
                .spawner("preview-light")
                .facet(
                    Light::builder()
                        .direction(Vector3::new(-0.4, -0.8, -0.5))
                        .color(Color::white())
                        .intensity(1.0)
                        .build(),
                )
                .spawn();
        }

        if !self.started || request.generation != self.generation || request.asset_epoch != self.asset_epoch {
            self.started = true;
            self.generation = request.generation;
            self.asset_epoch = request.asset_epoch;
            self.respawn(world, &request);
        }

        if let Some(camera) = &self.camera {
            let eye = Vector3::new(request.eye[0], request.eye[1], request.eye[2]);
            let target = Vector3::new(request.target[0], request.target[1], request.target[2]);
            camera.edit_facet::<Transform3D>(|transform| {
                transform.position = eye;
                transform.rotation = Quaternion::from_look_rotation(target - eye, Vector3::up());
            });
        }

        self.report_ui_boxes(ledger);
    }
}

impl PreviewStage {
    fn respawn(&mut self, world: &mut Context3D, request: &PreviewRequest) {
        if let Some(content) = self.content.take() {
            content.destroy();
        }
        self.paths.clear();

        let mut report = PreviewReport { generation: request.generation, ..Default::default() };
        {
            let mut shared = PREVIEW_REPORT.lock();
            report.gpu_error = shared.gpu_error.clone();
            // a scene that panicked keeps its error and stays empty until it changes
            if shared.failed == Some((request.generation, request.asset_epoch)) {
                report.failed = shared.failed;
                report.error = shared.error.clone();
                report.ready = true;
                *shared = report;
                return;
            }
            // a panic inside the spawn below is caught by the runner, which marks this scene failed
            *shared = report.clone();
        }

        match &request.scene {
            PreviewScene::Empty => {}
            PreviewScene::Composition { yaml } => self.spawn_composition(world, yaml, &mut report),
        }

        let mut shared = PREVIEW_REPORT.lock();
        report.ui_boxes = std::mem::take(&mut shared.ui_boxes);
        report.ready = true;
        *shared = report;
    }

    fn spawn_composition(&mut self, world: &mut Context3D, yaml: &str, report: &mut PreviewReport) {
        let composition = match serde_yaml::from_str::<Composition>(yaml) {
            Ok(composition) => composition,
            Err(e) => {
                report.error = Some(format!("The composition does not parse: {e}"));
                return;
            }
        };
        let name = composition.name.clone();
        let root = world
            .spawner(&name)
            .composition(Some(Arc::new(composition)))
            .spawn();

        collect_paths(&root, Vec::new(), &mut self.paths);

        let mut bounds = PreviewBounds::default();
        world.edit::<(&RendererStatic, &Transform3D)>(|query| {
            for (_, (renderer, transform)) in query {
                if let Some(asset) = &renderer.asset {
                    bounds.add_model(asset, transform_matrix(transform));
                }
            }
        });
        world.edit::<(&RendererDynamic, &Transform3D)>(|query| {
            for (_, (_, transform)) in query {
                bounds.add_point(transform_matrix(transform).transform_point3(Vec3::ZERO));
            }
        });
        report.bounds = bounds.get();
        self.content = Some(root);
    }

    fn report_ui_boxes(&self, ledger: &mut Ledger) {
        let mut boxes = Vec::new();
        for (form, path) in &self.paths {
            if !form.enabled_in_hierachy() {
                continue;
            }
            let Some(node) = form.get_facet::<UiNode>() else { continue };
            if node.rect.width <= 0.0 && node.rect.height <= 0.0 {
                continue;
            }
            let corners = node
                .rect
                .turned_corners(node.rotation, node.scale)
                .map(|c| [c.x, c.y]);
            boxes.push(PreviewUiBox { path: path.clone(), corners, depth: node.depth });
        }
        let viewport = ledger.read::<SysRecordUi>().viewport;
        let mut report = PREVIEW_REPORT.lock();
        report.ui_boxes = boxes;
        report.viewport = [viewport.x, viewport.y];
    }
}

fn collect_paths(form: &Form, path: Vec<usize>, out: &mut Vec<(Form, Vec<usize>)>) {
    for (i, child) in form.children().iter().enumerate() {
        let mut child_path = path.clone();
        child_path.push(i);
        collect_paths(child, child_path, out);
    }
    out.push((form.clone(), path));
}

// the matrix the renderer habits draw with (`Transform3D::get_matrix`, local only: b-4u9r)
fn transform_matrix(transform: &Transform3D) -> Mat4 {
    let p = transform.position;
    let r = transform.rotation;
    let s = transform.scale;
    Mat4::from_scale_rotation_translation(Vec3::new(s.x, s.y, s.z), Quat::from_xyzw(r.x, r.y, r.z, r.w), Vec3::new(p.x, p.y, p.z))
}
