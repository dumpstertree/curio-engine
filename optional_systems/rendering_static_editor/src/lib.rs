//! What the Curio editor knows about `rendering_static`, as an editor plugin.
mod mesh_cache;
mod static_renderer;

use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
use static_renderer::StaticRenderer;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("GLB models")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .facet_renderer(StaticRenderer::default())
);
