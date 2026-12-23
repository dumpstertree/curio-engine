use bytemuck::{self, cast_slice};
use curio_core::{ASSET_UID_TEXTURE_FONT_ATLAS, Assets, GraphicsMapping, Ledger, PassCounts, Services, Severity, TextureAsset, Vector2};
use egui_wgpu::wgpu::{
    self, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, BlendState, Buffer, BufferAddress, BufferDescriptor, BufferUsages, ColorTargetState, ColorWrites, CommandEncoder, FragmentState, LoadOp,
    MultisampleState, Operations, PipelineLayout, PipelineLayoutDescriptor, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor, RenderPassTimestampWrites, RenderPipeline, RenderPipelineDescriptor, SamplerBindingType, ShaderModuleDescriptor, ShaderSource, ShaderStages, StoreOp,
    TextureFormat, TextureSampleType, TextureView, TextureViewDimension, VertexAttribute, VertexBufferLayout, VertexFormat, VertexState, VertexStepMode,
};
use spine::{SpineAsset, SpineFrame};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::data::ui_texture::UiTexture;
use crate::{DEFAULT_FONT, SysRecordUi, UiClip, UiFontDesc, UiFontGrid, UiKind, UiPath, UiScreen, UiSpine, UiVector, UiVectorMesh};

/// A painted corner of a UI quad, in normalized device coordinates.
///
/// The pass converts screen pixels to NDC on the CPU, so the shader only
/// has to pick a texel (for glyphs) or pass the tint through (for boxes).
/// repr(C) packs the fields tightly — position (8 bytes) plus uv (8 bytes)
/// puts the tint at byte 16, exactly where desc() reads it. this used to
/// need two filler words because the buffer layout read the tint at 16
/// while repr(C) had put it at 12: the GPU read [g, b, a, pad], alpha came
/// out of the padding as 0, and every quad blended fully transparent with
/// no validation error. the uv pair now occupies that gap and keeps the
/// stride at 32
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, PartialEq)]
pub struct UiVertex {
    pub position: [f32; 2],
    // texture coords for this corner. flat boxes carry (-1, -1): the
    // fragment keeps the pure tint for those. glyph quads carry the
    // shared font atlas cell, v growing downward like UI y
    pub uv: [f32; 2],
    pub tint: [f32; 4],
}
impl UiVertex {
    pub const fn new(position: [f32; 2], uv: [f32; 2], tint: [f32; 4]) -> UiVertex {
        UiVertex { position, uv, tint }
    }
    pub fn desc() -> VertexBufferLayout<'static> {
        egui_wgpu::wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<UiVertex>() as BufferAddress,
            step_mode: egui_wgpu::wgpu::VertexStepMode::Vertex,
            attributes: &[
                egui_wgpu::wgpu::VertexAttribute {
                    // position (already NDC)
                    offset: std::mem::size_of::<[f32; 0]>() as BufferAddress,
                    shader_location: 0,
                    format: egui_wgpu::wgpu::VertexFormat::Float32x2,
                },
                egui_wgpu::wgpu::VertexAttribute {
                    // uv at byte 8
                    offset: std::mem::size_of::<[f32; 2]>() as BufferAddress,
                    shader_location: 1,
                    format: egui_wgpu::wgpu::VertexFormat::Float32x2,
                },
                egui_wgpu::wgpu::VertexAttribute {
                    // tint at byte 16 — position (8) plus uv (8)
                    offset: std::mem::size_of::<[f32; 4]>() as BufferAddress,
                    shader_location: 2,
                    format: egui_wgpu::wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Draws every screen's UI boxes and text labels onto the swapchain after
/// post-processing.
///
/// This is not egui: the layout habit already resolved each box in screen
/// pixels, so the pass is one dynamic vertex buffer and one tiny shader.
/// Text quads sample the same built-in font atlas 3D text samples — only
/// the asset and the default.font grid convention are shared, not the
/// mesh/material plumbing. Each screen lands inside its GraphicsMapping
/// rect on the swapchain.
pub struct UiOverlayPass {
    // built on the first frame that has anything to draw
    pipeline: Option<RenderPipeline>,
    glyph_pipeline: Option<RenderPipeline>,
    vertex_buffer: Option<Buffer>,
    vertex_capacity: usize,
    // the shared atlas: curio_core's built-in texture asset, held as an
    // Arc so the GPU texture stays alive while the bind group borrows its
    // view. the grid is parsed from the same default.font 3D text reads
    font_atlas: Option<Arc<TextureAsset>>,
    font_grid: Option<UiFontGrid>,
    font_layout: Option<BindGroupLayout>,
    font_bind_group: Option<BindGroup>,
    // one bind group per image texture, on the font layout; None marks a uid that failed to load (logged once)
    images: HashMap<i16, Option<(Arc<TextureAsset>, BindGroup)>>,
    // each spine asset with its atlas page's texture and bind group; None marks one that failed to load (logged once)
    spines: HashMap<i16, Option<(Arc<SpineAsset>, Arc<TextureAsset>, BindGroup)>>,
    // (asset, animation) pairs already logged as missing, so a bad name warns once instead of every frame
    missing_animations: HashSet<(i16, String)>,
    // triangulated Vector paths by (path, even-odd, detail level); None marks one with nothing to fill
    vectors: HashMap<(String, bool, i32), Option<Arc<UiVectorMesh>>>,
    // the pipeline references this by handle — it must outlive the frame
    pipeline_layout: Option<PipelineLayout>,
}

impl UiOverlayPass {
    pub fn new() -> UiOverlayPass {
        UiOverlayPass {
            pipeline: None,
            glyph_pipeline: None,
            vertex_buffer: None,
            vertex_capacity: 0,
            font_atlas: None,
            font_grid: None,
            font_layout: None,
            font_bind_group: None,
            images: HashMap::new(),
            spines: HashMap::new(),
            missing_animations: HashSet::new(),
            vectors: HashMap::new(),
            pipeline_layout: None,
        }
    }

    pub fn draw_ui_overlays(&mut self, ledger: &mut Vec<Ledger>, encoder: &mut CommandEncoder, output_view: &TextureView, mappings: &[GraphicsMapping]) {
        self.draw_ui_overlays_timed(ledger, encoder, output_view, mappings, None);
    }

    /// `draw_ui_overlays` with GPU timestamps on its pass; false when there was nothing to draw, so no pass (and no timestamp) was recorded.
    pub fn draw_ui_overlays_timed(&mut self, ledger: &mut Vec<Ledger>, encoder: &mut CommandEncoder, output_view: &TextureView, mappings: &[GraphicsMapping], timestamp_writes: Option<RenderPassTimestampWrites>) -> bool {
        let screens = ledger.len().min(mappings.len());
        // glyphs need the font grid while gathering, so build it before the first gather that has draw calls
        if self.pipeline.is_none()
            && ledger
                .iter()
                .take(screens)
                .any(|screen| !screen.read::<SysRecordUi>().draw_calls.is_empty())
        {
            self.build_pipeline(ledger);
        }

        // gather every screen's boxes into one vertex list
        let mut vertices: Vec<UiVertex> = Vec::new();
        // runs of vertices sharing one texture, in paint order: (texture, first vertex)
        let mut batches: Vec<(UiTexture, usize)> = vec![(UiTexture::Font, 0)];
        let gpu = &Services::get().gpu;
        let capture = Vector2::new(gpu.capture_width as f32, gpu.capture_height as f32);
        for screen_index in 0..screens {
            // keep the record's mapping the one this pass paints with, for SysRecordUi::screen()
            let mapping = &mappings[screen_index];
            let recorded = ledger[screen_index].read::<SysRecordUi>().mapping.clone();
            if recorded.viewport_min != mapping.viewport_min || recorded.viewport_max != mapping.viewport_max {
                ledger[screen_index].write::<SysRecordUi>(|state_ui| state_ui.mapping = mapping.clone());
            }
            let state_ui = ledger[screen_index].read::<SysRecordUi>();
            if state_ui.draw_calls.is_empty() {
                continue;
            }
            let mut screen = UiScreen::new(state_ui.viewport, mapping, capture);
            if !screen.is_valid() {
                // the habit has not run on this screen yet
                screen.viewport = screen.pixels();
                if !screen.is_valid() {
                    continue;
                }
            }

            for draw_call in state_ui.draw_calls.iter() {
                let rect = draw_call.rect;
                if !(rect.width > 0.0 && rect.height > 0.0) || draw_call.scale.x == 0.0 || draw_call.scale.y == 0.0 {
                    continue;
                }
                // the clip in NDC: a straight line stays straight, so cutting there matches cutting in pixels
                let clip = draw_call.clip.as_ref().map(|clip| {
                    clip.mapped(|p| {
                        let [x, y] = screen.to_ndc(p.x, p.y);
                        Vector2::new(x, y)
                    })
                });
                if clip.as_ref().is_some_and(|clip| clip.is_empty()) {
                    continue;
                }
                let clip = clip.as_ref();
                let color = draw_call.color;
                // authored colours are sRGB like the design tools they come from; the target is an
                // sRGB view that encodes on write, so the shader must be handed linear values
                let tint = [srgb_to_linear(color.as_r_01()), srgb_to_linear(color.as_g_01()), srgb_to_linear(color.as_b_01()), color.as_a_01()];

                // a point of the upright box → turned and scaled about its centre → NDC
                let place = |px: f32, py: f32| {
                    let turned = rect.turn_point(px, py, draw_call.rotation, draw_call.scale);
                    screen.to_ndc(turned.x, turned.y)
                };
                let top_left = place(rect.x, rect.y);
                let top_right = place(rect.x + rect.width, rect.y);
                let bottom_left = place(rect.x, rect.y + rect.height);
                let bottom_right = place(rect.x + rect.width, rect.y + rect.height);

                let image = match draw_call.image {
                    Some(uid) if draw_call.kind == UiKind::Image && self.image_ready(uid, &ledger[screen_index]) => Some(uid),
                    _ => None,
                };
                if draw_call.kind == UiKind::Vector {
                    // the path's triangles stretched from its view over the box, then a 1 px feather
                    // outside each outline edge fading to clear, since the target has no multisampling
                    if let Some(vector) = &draw_call.vector
                        && vector.view.x > 0.0
                        && vector.view.y > 0.0
                    {
                        let stretch = Vector2::new(rect.width / vector.view.x, rect.height / vector.view.y);
                        let zoom = stretch.x.max(stretch.y) * draw_call.scale.x.abs().max(draw_call.scale.y.abs());
                        if let Some(mesh) = self.vector_mesh(vector, zoom) {
                            let to_pixels = |p: Vector2| rect.turn_point(rect.x + p.x * stretch.x, rect.y + p.y * stretch.y, draw_call.rotation, draw_call.scale);
                            let pixels: Vec<Vector2> = mesh.points.iter().map(|p| to_pixels(*p)).collect();
                            let flat_uv = [-1.0, -1.0];
                            for triangle in &mesh.triangles {
                                let corner = |index: u32| {
                                    let p = pixels[index as usize];
                                    UiVertex::new(screen.to_ndc(p.x, p.y), flat_uv, tint)
                                };
                                emit(&mut vertices, clip, [corner(triangle[0]), corner(triangle[1]), corner(triangle[2])]);
                            }
                            let clear = [tint[0], tint[1], tint[2], 0.0];
                            for [from, to, corner] in &mesh.edges {
                                let (a, b, inside) = (pixels[*from as usize], pixels[*to as usize], pixels[*corner as usize]);
                                let along = b - a;
                                let length = along.magnitude();
                                if length <= 0.0 {
                                    continue;
                                }
                                let mut out = Vector2::new(along.y / length, -along.x / length);
                                let to_inside = inside - a;
                                if out.x * to_inside.x + out.y * to_inside.y > 0.0 {
                                    out = out * -1.0;
                                }
                                let (a_out, b_out) = (a + out, b + out);
                                let at = |p: Vector2, color: [f32; 4]| UiVertex::new(screen.to_ndc(p.x, p.y), flat_uv, color);
                                emit(&mut vertices, clip, [at(a, tint), at(b, tint), at(a_out, clear)]);
                                emit(&mut vertices, clip, [at(a_out, clear), at(b, tint), at(b_out, clear)]);
                            }
                        }
                    }
                } else if draw_call.kind == UiKind::Spine {
                    // the frame's triangles fitted in the box, turned and scaled with it; nothing when it cannot load
                    if let Some(spine) = &draw_call.spine
                        && let Some((frame, bounds)) = self.spine_frame(spine, &ledger[screen_index])
                    {
                        switch_texture(&mut batches, UiTexture::Spine(spine.asset), vertices.len());
                        for mesh in frame.meshes() {
                            let corner = |index: &u32| {
                                let (position, uv) = (mesh.positions.get(*index as usize)?, mesh.uvs.get(*index as usize)?);
                                let fitted = UiSpine::fit(rect, bounds, position[0], position[1]);
                                Some(UiVertex::new(place(fitted.x, fitted.y), *uv, tint))
                            };
                            for triangle in mesh.indices.chunks_exact(3) {
                                if let (Some(a), Some(b), Some(c)) = (corner(&triangle[0]), corner(&triangle[1]), corner(&triangle[2])) {
                                    emit(&mut vertices, clip, [a, b, c]);
                                }
                            }
                        }
                    }
                } else if let Some(uid) = image {
                    // the whole texture stretched over the box, v down like ui y
                    switch_texture(&mut batches, UiTexture::Image(uid), vertices.len());
                    emit_quad(&mut vertices, clip, [top_left, top_right, bottom_right, bottom_left], [0.0, 0.0, 1.0, 1.0], tint);
                } else if draw_call.paints_box() {
                    // one quad, two triangles, wound counter-clockwise in NDC; the flat uv marks the fragment's no-texture path
                    emit_quad(&mut vertices, clip, [top_left, top_right, bottom_right, bottom_left], [-1.0, -1.0, -1.0, -1.0], tint);
                }

                // glyphs: monospace, one advance per character, centred in
                // the box and clipped to its right edge. cells come from the
                // shared atlas grid, exactly as 3D text reads them
                if draw_call.paints_glyphs() {
                    match &self.font_grid {
                        Some(grid) => {
                            switch_texture(&mut batches, UiTexture::Font, vertices.len());
                            // a Text leaf's colour is its ink; any other kind's colour is its box, so its label keeps black ink
                            let ink = if draw_call.kind == UiKind::Text { tint } else { [0.0, 0.0, 0.0, tint[3]] };
                            let size = draw_call.font_size;
                            let line_width = (draw_call.text.chars().count() as f32) * size;
                            let pen_y = if size > rect.height { rect.y } else { rect.y + (rect.height - size) * 0.5 };
                            let mut pen_x = if line_width > rect.width { rect.x } else { rect.x + (rect.width - line_width) * 0.5 };
                            for ch in draw_call.text.chars() {
                                if ch == ' ' {
                                    pen_x += size;
                                    continue;
                                }
                                if pen_x + size > rect.x + rect.width {
                                    break;
                                }
                                match grid.glyph_uv(ch) {
                                    Some([u_min, v_top, u_max, v_bottom]) => {
                                        // cells sit in the upright box, so they lean with it
                                        let cell_top_left = place(pen_x, pen_y);
                                        let cell_top_right = place(pen_x + size, pen_y);
                                        let cell_bottom_left = place(pen_x, pen_y + size);
                                        let cell_bottom_right = place(pen_x + size, pen_y + size);
                                        // the cell's top edge is v_top since v grows downward in the texture
                                        emit_quad(&mut vertices, clip, [cell_top_left, cell_top_right, cell_bottom_right, cell_bottom_left], [u_min, v_top, u_max, v_bottom], ink);
                                    }
                                    None => {}
                                }
                                pen_x += size;
                            }
                        }
                        None => {}
                    }
                }
            }
        }
        if vertices.is_empty() {
            return false;
        }
        self.submit(&vertices, &batches, encoder, output_view, timestamp_writes);
        true
    }

    // `vector`'s triangles, cut finely enough for curves drawn `zoom` times their path size; built once per detail level
    fn vector_mesh(&mut self, vector: &UiVector, zoom: f32) -> Option<Arc<UiVectorMesh>> {
        let level = if zoom > 0.0 && zoom.is_finite() { zoom.log2().ceil().clamp(-4.0, 8.0) as i32 } else { 0 };
        let key = (vector.path.clone(), vector.even_odd, level);
        if let Some(mesh) = self.vectors.get(&key) {
            return mesh.clone();
        }
        // a quarter pixel on screen at this level, in path units
        let tolerance = 0.25 / 2f32.powi(level);
        let mesh = UiVectorMesh::fill(&UiPath::parse(&vector.path).flatten(tolerance), vector.even_odd);
        let mesh = if mesh.triangles.is_empty() { None } else { Some(Arc::new(mesh)) };
        // a path that changes every frame should not grow the cache without bound
        if self.vectors.len() >= 4096 {
            self.vectors.clear();
        }
        self.vectors.insert(key, mesh.clone());
        mesh
    }

    // loads `uid` and its bind group on first use; false (and one log line) when it cannot be loaded
    fn image_ready(&mut self, uid: i16, ledger: &Ledger) -> bool {
        if !self.images.contains_key(&uid) {
            let loaded = Assets::try_load_asset::<TextureAsset>(&uid).map(|texture| {
                let bind_group = self.texture_bind_group(&texture, "ui image");
                (texture, bind_group)
            });
            if loaded.is_none() {
                ledger.log(Severity::Warning, &format!("ui_overlay: image texture {} is not registered or has no data, so it paints as a flat quad", uid));
            }
            self.images.insert(uid, loaded);
        }
        matches!(self.images.get(&uid), Some(Some(_)))
    }

    // the frame `spine` shows now and its animation's bounds, loading the asset on first use; None (logged once) when it cannot be drawn
    fn spine_frame(&mut self, spine: &UiSpine, ledger: &Ledger) -> Option<(Arc<SpineFrame>, [f32; 4])> {
        if !self.spines.contains_key(&spine.asset) {
            let loaded = Assets::try_load_asset::<SpineAsset>(&spine.asset).and_then(|asset| {
                let image = image::load_from_memory_with_format(asset.texture_png(), image::ImageFormat::Png).ok()?;
                let texture = Arc::new(TextureAsset::new_from_image(Some("ui spine"), &image));
                let bind_group = self.texture_bind_group(&texture, "ui spine");
                Some((asset, texture, bind_group))
            });
            if loaded.is_none() {
                ledger.log(Severity::Warning, &format!("ui_overlay: spine asset {} is not registered or its atlas page is not a png, so it paints nothing", spine.asset));
            }
            self.spines.insert(spine.asset, loaded);
        }
        let (asset, _, _) = self.spines.get(&spine.asset)?.as_ref()?;
        let name = if spine.animation.is_empty() {
            asset
                .animation_names()
                .into_iter()
                .next()
                .unwrap_or_default()
        } else {
            spine.animation.clone()
        };
        let Some(animation) = asset.animation(&name) else {
            if self.missing_animations.insert((spine.asset, name.clone())) {
                ledger.log(Severity::Warning, &format!("ui_overlay: spine asset {} has no animation '{}', so it paints nothing", spine.asset, name));
            }
            return None;
        };
        let frame = animation.frame(animation.frame_index_for_time(spine.time, spine.looping))?;
        Some((frame, animation.bounds()?))
    }

    fn texture_bind_group(&self, texture: &TextureAsset, label: &str) -> BindGroup {
        Services::get()
            .gpu
            .device()
            .create_bind_group(&BindGroupDescriptor {
                label: Some(label),
                layout: self.font_layout.as_ref().unwrap(),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(&texture.view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&texture.sampler),
                    },
                ],
            })
    }

    // the shared atlas, its font grid and bind group, and the pipeline; built once
    fn build_pipeline(&mut self, ledger: &mut Vec<Ledger>) {
        let device = Services::get().gpu.device();
        if self.pipeline.is_none() {
            // the atlas is loaded once and cached on the pass. load_asset
            // hands back an Arc, so the pass keeps the Arc while bind group
            // entries borrow the view/sampler inside it
            let atlas = Assets::load_asset::<TextureAsset>(&ASSET_UID_TEXTURE_FONT_ATLAS);
            match UiFontDesc::parse(DEFAULT_FONT) {
                Some(desc) => {
                    self.font_grid = Some(UiFontGrid::new(desc, atlas.texture.width(), atlas.texture.height()));
                }
                None => {
                    if ledger.len() > 0 {
                        ledger[0].log(Severity::Warning, &"ui_overlay: default.font could not be parsed — text labels will be skipped");
                    }
                }
            }

            let font_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("ui font atlas layout"),
                entries: &[
                    egui_wgpu::wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Texture {
                            multisampled: false,
                            view_dimension: TextureViewDimension::D2,
                            sample_type: TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    egui_wgpu::wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Sampler(SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            self.font_bind_group = Some(device.create_bind_group(&BindGroupDescriptor {
                label: Some("ui font atlas"),
                layout: &font_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(&atlas.view),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&atlas.sampler),
                    },
                ],
            }));

            // the pass keeps the Arc alive so the GPU texture/sampler stay
            // valid while the bind group borrows the view inside it
            self.font_atlas = Some(atlas);

            // pinned wgpu wants a PipelineLayout wrapping the bind group
            // layouts, not the bind group layout itself
            let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("ui overlay layout"),
                bind_group_layouts: &[&font_layout],
                push_constant_ranges: &[],
            });

            // WebGPU's front face is defined in y-down framebuffer space,
            // which is easy to get backwards for CPU-built NDC quads — UI
            // quads are single-layer and flat, so cull nothing
            let mut ui_primitive: PrimitiveState = PrimitiveState::default();
            ui_primitive.cull_mode = None;

            let shader = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("ui overlay shader"),
                source: ShaderSource::Wgsl(include_str!("ui_overlay.wgsl").into()),
            });
            let build = |label: &str, fragment: &str| {
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pipeline_layout),
                    vertex: VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        buffers: &[UiVertex::desc()],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(FragmentState {
                        module: &shader,
                        entry_point: Some(fragment),
                        targets: &[Some(ColorTargetState {
                            format: TextureFormat::Rgba8UnormSrgb,
                            blend: Some(BlendState::ALPHA_BLENDING),
                            write_mask: ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: ui_primitive,
                    depth_stencil: None,
                    multisample: MultisampleState::default(),
                    multiview: None,
                    cache: None,
                })
            };
            self.pipeline = Some(build("ui overlay pipeline", "fs_main"));
            // glyphs read only the atlas coverage, so the ink colour is the tint alone
            self.glyph_pipeline = Some(build("ui overlay glyph pipeline", "fs_glyph"));
            // the pipeline and bind group reference these layouts by handle,
            // so the pass has to keep all three alive
            self.font_layout = Some(font_layout);
            self.pipeline_layout = Some(pipeline_layout);
        }
    }

    fn submit(&mut self, vertices: &[UiVertex], batches: &[(UiTexture, usize)], encoder: &mut CommandEncoder, output_view: &TextureView, timestamp_writes: Option<RenderPassTimestampWrites>) {
        let device = Services::get().gpu.device();
        let queue = Services::get().gpu.queue();

        // one dynamic vertex buffer, grown like the mesh instance buffer
        if self.vertex_capacity < vertices.len() {
            self.vertex_buffer = Some(device.create_buffer(&BufferDescriptor {
                label: Some("ui vertices"),
                size: (vertices.len() * std::mem::size_of::<UiVertex>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.vertex_capacity = vertices.len();
        }
        queue.write_buffer(self.vertex_buffer.as_ref().unwrap(), 0, bytemuck::cast_slice(vertices));

        // load what post-process painted, blend the boxes over it
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("ui overlay pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: Operations { load: LoadOp::Load, store: StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
        });
        pass.set_vertex_buffer(0, self.vertex_buffer.as_ref().unwrap().slice(..));
        for (index, (texture, start)) in batches.iter().enumerate() {
            let end = batches
                .get(index + 1)
                .map(|next| next.1)
                .unwrap_or(vertices.len());
            if end == *start {
                continue;
            }
            let bind_group = match texture {
                UiTexture::Image(uid) => self
                    .images
                    .get(uid)
                    .and_then(|slot| slot.as_ref())
                    .map(|(_, bind_group)| bind_group),
                UiTexture::Spine(uid) => self
                    .spines
                    .get(uid)
                    .and_then(|slot| slot.as_ref())
                    .map(|(_, _, bind_group)| bind_group),
                UiTexture::Font => None,
            };
            let pipeline = if *texture == UiTexture::Font { &self.glyph_pipeline } else { &self.pipeline };
            pass.set_pipeline(pipeline.as_ref().unwrap());
            pass.set_bind_group(0, bind_group.unwrap_or(self.font_bind_group.as_ref().unwrap()), &[]);
            pass.draw((*start as u32)..(end as u32), 0..1);
            PassCounts::count("ui", (end - start) as u32, 1);
        }
    }
}

// flat quads sample nothing, so only image quads, spine triangles and glyphs switch textures
fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
}

// one triangle, cut to `clip` (NDC) when there is one; the cut keeps uv and tint interpolated as drawn
fn emit(vertices: &mut Vec<UiVertex>, clip: Option<&UiClip>, triangle: [UiVertex; 3]) {
    let Some(clip) = clip else {
        vertices.extend_from_slice(&triangle);
        return;
    };
    let position = |v: &UiVertex| Vector2::new(v.position[0], v.position[1]);
    let lerp = |a: UiVertex, b: UiVertex, t: f32| {
        let mix = |x: f32, y: f32| x + (y - x) * t;
        UiVertex::new(
            [mix(a.position[0], b.position[0]), mix(a.position[1], b.position[1])],
            [mix(a.uv[0], b.uv[0]), mix(a.uv[1], b.uv[1])],
            [mix(a.tint[0], b.tint[0]), mix(a.tint[1], b.tint[1]), mix(a.tint[2], b.tint[2]), mix(a.tint[3], b.tint[3])],
        )
    };
    let kept = clip.cut(triangle.to_vec(), position, lerp);
    for index in 1..kept.len().saturating_sub(1) {
        vertices.extend_from_slice(&[kept[0], kept[index], kept[index + 1]]);
    }
}

// a quad from its corners (top-left, top-right, bottom-right, bottom-left) and uv box [u_min, v_top, u_max, v_bottom]
fn emit_quad(vertices: &mut Vec<UiVertex>, clip: Option<&UiClip>, corners: [[f32; 2]; 4], uv: [f32; 4], tint: [f32; 4]) {
    let [top_left, top_right, bottom_right, bottom_left] = corners;
    let [u_min, v_top, u_max, v_bottom] = uv;
    let bl = UiVertex::new(bottom_left, [u_min, v_bottom], tint);
    let br = UiVertex::new(bottom_right, [u_max, v_bottom], tint);
    let tl = UiVertex::new(top_left, [u_min, v_top], tint);
    let tr = UiVertex::new(top_right, [u_max, v_top], tint);
    emit(vertices, clip, [bl, br, tl]);
    emit(vertices, clip, [tl, br, tr]);
}

fn switch_texture(batches: &mut Vec<(UiTexture, usize)>, texture: UiTexture, at: usize) {
    let last = batches.last_mut().unwrap();
    if last.0 == texture {
        return;
    }
    if last.1 == at {
        last.0 = texture;
    } else {
        batches.push((texture, at));
    }
}
