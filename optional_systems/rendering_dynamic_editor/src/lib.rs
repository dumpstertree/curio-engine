//! What the Curio editor knows about `rendering_dynamic`, as an editor plugin.
mod dynamic_renderer;

use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
use dynamic_renderer::DynamicRenderer;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Spine animations")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .facet_renderer(DynamicRenderer::default())
);
