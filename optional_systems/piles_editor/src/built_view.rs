use crate::shown::Shown;
use crate::{ViewMode, colours};
use curio_core::TextureAsset;
use curio_editor_api::{DrawnMesh, GpuTexture, MeshData, Vertex};
use piles_core::{Built, Hold, PileMesh, PileVertex};
use std::cell::OnceCell;
use std::sync::Arc;

// a placed piece, its part, and their triangles
type PieceMesh = (u32, u16, Arc<MeshData>);

const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// A built pile as the editor's view draws it, its picture on the GPU.
pub struct BuiltView {
    pub built: Built,
    picture: GpuTexture,
    // the full pile in one, for the seeds strip
    whole: Arc<MeshData>,
    // each level's meshes by piece and part, made when first shown
    levels: Vec<OnceCell<Vec<PieceMesh>>>,
}

impl BuiltView {
    pub fn new(built: Built) -> BuiltView {
        let p = &built.picture;
        let asset = Arc::new(if p.width > 0 && p.height > 0 {
            TextureAsset::new_from_buffer(Some("pile"), p.width, p.height, &p.rgba)
        } else {
            TextureAsset::new_from_buffer(Some("pile"), 1, 1, &[255; 4])
        });
        let whole = built.levels.first().map(|x| MeshData {
            vertices: x.mesh.vertices.iter().map(vertex).collect(),
            indices: x.mesh.indices.clone(),
        });
        BuiltView {
            // the view is a field of the texture asset, which the Arc keeps where it is
            picture: unsafe { GpuTexture::new((&asset.view as *const _) as *const (), asset.clone()) },
            whole: Arc::new(whole.unwrap_or_default()),
            levels: built.levels.iter().map(|_| OnceCell::new()).collect(),
            built,
        }
    }

    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// The full pile as one mesh.
    pub fn whole(&self) -> Vec<DrawnMesh> {
        if self.whole.indices.is_empty() {
            return vec![];
        }
        vec![drawn(0, self.whole.clone(), [1.0; 3], Some(self.picture.clone()))]
    }

    /// The pieces of `level` as `mode` shows them. Each is an object of its own, so a click picks it: its place in
    /// `Built::placed`, or a part's in its piece when that is opened.
    pub fn drawing(&self, level: usize, mode: ViewMode, shown: &Shown) -> Vec<DrawnMesh> {
        let level = level.min(self.levels.len().saturating_sub(1));
        let Some(meshes) = self.levels.get(level) else { return vec![] };
        let meshes = meshes.get_or_init(|| split(&self.built.levels[level].mesh));
        let picked = shown.picked.and_then(|x| self.built.placed.get(x));
        let mut out = vec![];
        for (index, part, mesh) in meshes {
            let Some(piece) = self.built.placed.get(*index as usize) else {
                // the mound inside, which is not a piece
                if shown.alone.is_none() {
                    let colour = if mode == ViewMode::Lit || mode == ViewMode::Wireframe { [1.0; 3] } else { [0.45; 3] };
                    let texture = (mode == ViewMode::Lit || mode == ViewMode::Wireframe).then(|| self.picture.clone());
                    out.push(drawn(crate::scenery::SCENERY, mesh.clone(), colour, texture));
                }
                continue;
            };
            if shown.alone.is_some_and(|x| x != piece.piece) || shown.steps.is_some_and(|x| *index as usize >= x) {
                continue;
            }
            let own = shown.opened && *part != u16::MAX;
            let number = if own { *part as usize } else { *index as usize };
            let chosen = if own { shown.part == Some(number) } else { !shown.opened && shown.piece == Some(piece.piece) };
            let bright = if chosen { 1.45 } else { 1.0 };
            let (colour, texture) = match mode {
                ViewMode::Lit | ViewMode::Wireframe => ([1.0; 3], Some(self.picture.clone())),
                ViewMode::Plain => ([0.8; 3], None),
                ViewMode::Pieces => (colours::nth(if own { number } else { piece.piece }), None),
                ViewMode::Holds => {
                    let colour = match picked {
                        // the picked one white, and what holds it in its own colour
                        Some(_) if shown.picked == Some(*index as usize) => [1.0; 3],
                        Some(x) if !x.holds.contains(&Hold::Piece(*index as usize)) => [0.3; 3],
                        _ => colours::held(piece.touching, piece.is_shaky()),
                    };
                    (colour, None)
                }
            };
            let bright = if mode == ViewMode::Holds { 1.0 } else { bright };
            out.push(drawn(number, mesh.clone(), colour.map(|x| x * bright), texture));
        }
        out
    }
}

fn drawn(object: usize, mesh: Arc<MeshData>, colour: [f32; 3], texture: Option<GpuTexture>) -> DrawnMesh {
    DrawnMesh {
        object,
        mesh,
        matrix: IDENTITY,
        tint: [colour[0], colour[1], colour[2], 1.0],
        texture,
        lit: true,
        vegetation: None,
    }
}

fn vertex(v: &PileVertex) -> Vertex {
    Vertex { position: v.position, normal: v.normal, uv: v.uv }
}

// the triangles of a piece and of a part follow each other
fn split(mesh: &PileMesh) -> Vec<PieceMesh> {
    let mut out: Vec<(u32, u16, MeshData)> = vec![];
    for t in mesh.indices.as_chunks::<3>().0 {
        let corners = t.map(|i| mesh.vertices[i as usize]);
        let key = (corners[0].piece, corners[0].part);
        if out.last().is_none_or(|x| (x.0, x.1) != key) {
            out.push((key.0, key.1, MeshData::default()));
        }
        let mesh = &mut out.last_mut().unwrap().2;
        let first = mesh.vertices.len() as u32;
        mesh.vertices.extend(corners.iter().map(vertex));
        mesh.indices.extend([first, first + 1, first + 2]);
    }
    out.into_iter()
        .map(|(piece, part, mesh)| (piece, part, Arc::new(mesh)))
        .collect()
}
