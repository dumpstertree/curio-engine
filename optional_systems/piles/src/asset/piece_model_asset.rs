use curio_core::AssetCommon;
use gltf::image::{Data, Format};
use piles_core::{Colour, ModelMesh, ModelVertex, Picture};

/// A `.glb` that a pile's `model` piece names, as the plain data piles are built from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PieceModelAsset {
    pub model: ModelMesh,
}

impl AssetCommon<PieceModelAsset> for PieceModelAsset {
    fn from_bits(bits: &Vec<u8>) -> PieceModelAsset {
        // a model that cannot be read is empty, and the pile puts a block there and says so
        PieceModelAsset { model: read(bits).unwrap_or_default() }
    }
}

fn read(bits: &[u8]) -> Option<ModelMesh> {
    let (gltf, buffers, images) = gltf::import_slice(bits).ok()?;
    let mut mesh = ModelMesh {
        // the last is for a triangle with no material
        pictures: gltf
            .materials()
            .map(|x| picture(&x, &images))
            .chain([plain([1.0; 3])])
            .collect(),
        ..Default::default()
    };
    let last = mesh.pictures.len() - 1;
    let scene = gltf.default_scene().or(gltf.scenes().next())?;
    let mut nodes: Vec<(gltf::Node, [[f32; 4]; 4])> = scene
        .nodes()
        .map(|x| {
            let matrix = x.transform().matrix();
            (x, matrix)
        })
        .collect();
    while let Some((node, matrix)) = nodes.pop() {
        for part in node.mesh().iter().flat_map(|x| x.primitives()) {
            if part.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = part.reader(|x| buffers.get(x.index()).map(|x| x.0.as_slice()));
            let Some(positions) = reader.read_positions() else { continue };
            let first = mesh.vertices.len() as u32;
            mesh.vertices.extend(positions.map(|p| ModelVertex {
                position: [0, 1, 2].map(|k| (0..3).map(|c| matrix[c][k] * p[c]).sum::<f32>() + matrix[3][k]),
                uv: [0.0; 2],
            }));
            if let Some(uvs) = reader.read_tex_coords(0) {
                for (vertex, uv) in mesh.vertices[first as usize..]
                    .iter_mut()
                    .zip(uvs.into_f32())
                {
                    vertex.uv = uv;
                }
            }
            let count = mesh.vertices.len() as u32 - first;
            let indices: Vec<u32> = match reader.read_indices() {
                Some(x) => x.into_u32().collect(),
                None => (0..count).collect(),
            };
            let picture = part.material().index().unwrap_or(last) as u16;
            // a node that mirrors its mesh turns its triangles round
            let m = matrix;
            let mirrored = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[1][0] * (m[0][1] * m[2][2] - m[0][2] * m[2][1]) + m[2][0] * (m[0][1] * m[1][2] - m[0][2] * m[1][1]) < 0.0;
            for t in indices.as_chunks::<3>().0 {
                if t.iter().all(|i| *i < count) {
                    let [a, b, c] = t.map(|i| i + first);
                    mesh.triangles
                        .push((if mirrored { [a, c, b] } else { [a, b, c] }, picture));
                }
            }
        }
        for child in node.children() {
            let own = child.transform().matrix();
            let joined = [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| (0..4).map(|k| matrix[k][r] * own[c][k]).sum()));
            nodes.push((child, joined));
        }
    }
    let real = mesh
        .vertices
        .iter()
        .all(|v| v.position.iter().chain(&v.uv).all(|x| x.is_finite()));
    real.then_some(mesh)
}

fn plain(rgb: [f32; 3]) -> Picture {
    let mut picture = Picture::new(1, 1);
    let [r, g, b] = Colour { rgb }.bytes();
    picture.set(0, 0, [r, g, b, 255]);
    picture
}

// a material's own colour, over its picture if it has one
fn picture(material: &gltf::Material, images: &[Data]) -> Picture {
    let look = material.pbr_metallic_roughness();
    let [r, g, b, _] = look.base_color_factor();
    // the factor is linear, and pictures are sRGB
    let tint = [r, g, b].map(|x| if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 });
    let Some(image) = look
        .base_color_texture()
        .and_then(|x| images.get(x.texture().source().index()))
    else {
        return plain(tint);
    };
    // bytes for each pixel, where its channels are, and how far apart
    let (size, channels) = match image.format {
        Format::R8 => (1, [0, 0, 0]),
        Format::R8G8 => (2, [0, 0, 0]),
        Format::R8G8B8 => (3, [0, 1, 2]),
        Format::R8G8B8A8 => (4, [0, 1, 2]),
        // the high byte of each
        Format::R16 => (2, [1, 1, 1]),
        Format::R16G16 => (4, [1, 1, 1]),
        Format::R16G16B16 => (6, [1, 3, 5]),
        Format::R16G16B16A16 => (8, [1, 3, 5]),
        Format::R32G32B32FLOAT | Format::R32G32B32A32FLOAT => return plain(tint),
    };
    Picture {
        width: image.width,
        height: image.height,
        rgba: image
            .pixels
            .chunks_exact(size)
            .flat_map(|p| {
                let [r, g, b] = [0, 1, 2].map(|i| (p[channels[i]] as f32 * tint[i]).round() as u8);
                [r, g, b, 255]
            })
            .collect(),
    }
}
