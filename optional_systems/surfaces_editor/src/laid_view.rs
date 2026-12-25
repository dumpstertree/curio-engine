use crate::laid_sheet::LaidSheet;
use crate::{StandOn, colours};
use curio_core::TextureAsset;
use curio_editor_api::{GpuTexture, MeshData, Vertex};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use surfaces_core::{Look, Made, Parts, Picture, Place, Surface};

/// A surface as the editor's view draws it, made as each thing it was asked to show.
pub struct LaidView {
    pub surface: Surface,
    parts: Parts,
    looks: RefCell<HashMap<Look, Rc<Vec<LaidSheet>>>>,
    /// How many pictures it has, the longest side of one, how many texels and triangles, and the seconds they took.
    cost: OnceCell<(usize, u32, usize, usize, f32)>,
}

fn upload(picture: &Picture) -> GpuTexture {
    let asset = Arc::new(TextureAsset::new_from_buffer(Some("surface"), picture.width.max(1), picture.height.max(1), &picture.rgba));
    // the view is a field of the texture asset, which the Arc keeps where it is
    unsafe { GpuTexture::new((&asset.view as *const _) as *const (), asset.clone()) }
}

impl LaidView {
    pub fn new(surface: Surface, on: &StandOn) -> LaidView {
        let all = surface.place().parts();
        let parts = match on {
            StandOn::Room | StandOn::Mesh(_) => all,
            StandOn::Floor => Parts { floors: all.floors, ..Parts::default() },
            StandOn::Wall => Parts {
                faces: longest(surface.place()).into_iter().collect(),
                ..Parts::default()
            },
            StandOn::Column => Parts { columns: all.columns, ..Parts::default() },
        };
        LaidView {
            surface,
            parts,
            looks: RefCell::default(),
            cost: OnceCell::new(),
        }
    }

    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    /// The pictures and meshes that show it as `look`.
    pub fn sheets(&self, look: Look) -> Rc<Vec<LaidSheet>> {
        if let Some(x) = self.looks.borrow().get(&look) {
            return x.clone();
        }
        let start = std::time::Instant::now();
        let mut made = self.surface.make_as(&self.parts, look);
        if look == Look::Real {
            self.cost
                .get_or_init(|| cost(&made, start.elapsed().as_secs_f32()));
        }
        let is_heat = matches!(look, Look::Broken | Look::Height | Look::Layer(_) | Look::Map);
        let sheets: Vec<LaidSheet> = made
            .sheets
            .iter_mut()
            .map(|sheet| {
                if is_heat {
                    for p in sheet.picture.rgba.as_chunks_mut::<4>().0 {
                        let [r, g, b] = colours::heat(p[0] as f32 / 255.0);
                        *p = [r, g, b, p[3]];
                    }
                }
                LaidSheet {
                    mesh: Arc::new(MeshData {
                        vertices: sheet
                            .vertices
                            .iter()
                            .map(|v| Vertex { position: v.position, normal: v.normal, uv: v.uv })
                            .collect(),
                        indices: std::mem::take(&mut sheet.indices),
                    }),
                    picture: upload(&sheet.picture),
                }
            })
            .collect();
        let sheets = Rc::new(sheets);
        // a piece is outlined for as long as it is chosen, and there are many of them
        let mut looks = self.looks.borrow_mut();
        looks.retain(|x, _| !matches!(x, Look::Piece(_)));
        looks.insert(look, sheets.clone());
        sheets
    }

    /// How many pictures it has, the longest side of one, how many texels and triangles, and the seconds they took.
    pub fn cost(&self) -> (usize, u32, usize, usize, f32) {
        self.sheets(Look::Real);
        self.cost.get().copied().unwrap_or_default()
    }
}

fn cost(made: &Made, seconds: f32) -> (usize, u32, usize, usize, f32) {
    let side = made
        .sheets
        .iter()
        .map(|x| x.picture.width.max(x.picture.height))
        .max()
        .unwrap_or(0);
    (made.sheets.len(), side, made.texels(), made.triangles(), seconds)
}

/// The longest wall of a place.
pub fn longest(place: &Place) -> Option<usize> {
    (0..place.faces.len()).max_by(|a, b| place.faces[*a].width.total_cmp(&place.faces[*b].width))
}
