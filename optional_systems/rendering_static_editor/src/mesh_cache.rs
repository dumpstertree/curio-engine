use curio_editor_api::{DrawnMesh, GpuTexture, MeshData, Vertex};
use ext_rendering::{DrawCall, MaterialShader, Mesh};
use std::collections::HashMap;
use std::sync::Arc;

/// Turns the engine's draw calls into the editor's, copying each mesh once.
#[derive(Default)]
pub struct MeshCache {
    // by address, which stays taken for as long as the mesh is kept here
    meshes: HashMap<*const Mesh, (Arc<Mesh>, Arc<MeshData>, bool)>,
}

impl MeshCache {
    pub fn add(&mut self, object: usize, call: &DrawCall, out: &mut Vec<DrawnMesh>) {
        let (_, mesh, used) = self
            .meshes
            .entry(Arc::as_ptr(&call.mesh))
            .or_insert_with(|| (call.mesh.clone(), Arc::new(copy(&call.mesh)), true));
        *used = true;
        let material = &call.materials;
        let color = material.color("tint").map_or(call.tint, |x| x * call.tint);
        let texture = material.texture("diffuse").map(|texture| {
            // the view is a field of the texture asset, which the Arc keeps where it is
            unsafe { GpuTexture::new((&texture.view as *const _) as *const (), texture.clone()) }
        });
        for matrix in &call.matrix {
            out.push(DrawnMesh {
                object,
                mesh: mesh.clone(),
                matrix: matrix.model,
                tint: [color.as_r_01(), color.as_g_01(), color.as_b_01(), color.as_a_01()],
                texture: texture.clone(),
                lit: material.shader_kind() != MaterialShader::Unlit,
            });
        }
    }

    /// Drops the meshes that were not added since the last call.
    pub fn forget_unused(&mut self) {
        self.meshes.retain(|_, (_, _, used)| std::mem::take(used));
    }
}

fn copy(mesh: &Mesh) -> MeshData {
    MeshData {
        vertices: mesh
            .verticies
            .iter()
            .map(|x| Vertex { position: x.position, normal: x.normal, uv: x.uv0 })
            .collect(),
        indices: mesh.indicies.clone(),
    }
}
