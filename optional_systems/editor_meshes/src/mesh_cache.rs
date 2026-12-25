use crate::vegetation;
use curio_editor_api::{Drawing, DrawnMesh, DrawnVegetation, GpuTexture, MeshData, Vertex};
use ext_rendering::{DrawCall, Material, MaterialShader, Mesh};
use std::collections::HashMap;
use std::sync::Arc;

// long enough for a looping clip to come round, so its frames are not copied again each time
const KEPT_FOR: u64 = 300;

// the material it was made for, what was made, and the drawing it was last in
type Sways = (Arc<Material>, Arc<DrawnVegetation>, u64);

/// Turns the engine's draw calls into the editor's, copying each mesh once.
#[derive(Default)]
pub struct MeshCache {
    // by address, which stays taken for as long as the mesh is kept here; with the drawing it was last in
    meshes: HashMap<*const Mesh, (Arc<Mesh>, Arc<MeshData>, u64)>,
    // how a mesh sways and takes light with a material, by both their addresses
    vegetation: HashMap<(*const Mesh, *const Material), Sways>,
    drawings: u64,
}

impl MeshCache {
    pub fn add(&mut self, object: usize, call: &DrawCall, out: &mut Drawing) {
        let (_, mesh, used) = self
            .meshes
            .entry(Arc::as_ptr(&call.mesh))
            .or_insert_with(|| (call.mesh.clone(), Arc::new(copy(&call.mesh)), 0));
        *used = self.drawings;
        let material = &call.materials;
        let vegetation = (material.shader_kind() == MaterialShader::Vegetation).then(|| {
            let entry = self
                .vegetation
                .entry((Arc::as_ptr(&call.mesh), Arc::as_ptr(material)))
                .or_insert_with(|| (material.clone(), vegetation(call.mesh.verticies.iter().copied(), material.vegetation()), 0));
            entry.2 = self.drawings;
            entry.1.clone()
        });
        let color = material.color("tint").map_or(call.tint, |x| x * call.tint);
        let texture = material.texture("diffuse").map(|texture| {
            // the view is a field of the texture asset, which the Arc keeps where it is
            unsafe { GpuTexture::new((&texture.view as *const _) as *const (), texture.clone()) }
        });
        for matrix in &call.matrix {
            out.meshes.push(DrawnMesh {
                object,
                mesh: mesh.clone(),
                matrix: matrix.model,
                tint: [color.as_r_01(), color.as_g_01(), color.as_b_01(), color.as_a_01()],
                texture: texture.clone(),
                lit: material.shader_kind() != MaterialShader::Unlit,
                vegetation: vegetation.clone(),
            });
        }
    }

    /// Ends a drawing, and drops the meshes that were in none for a while.
    pub fn finish(&mut self) {
        let now = self.drawings;
        self.meshes.retain(|_, (_, _, used)| *used + KEPT_FOR > now);
        self.vegetation
            .retain(|_, (_, _, used)| *used + KEPT_FOR > now);
        self.drawings += 1;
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
