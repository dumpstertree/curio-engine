use crate::ground_look::GroundLook;
use crate::tile_view::TileView;
use crate::{colours, scenery};
use covers_core::{Colour, Cover, Picture};
use curio_core::TextureAsset;
use curio_editor_api::{DrawnMesh, DrawnVegetation, GpuTexture, MeshData};
use design_assets::foliage_settings;
use editor_meshes::vegetation;
use ext_rendering::{VegetationSettings, VegetationVertex};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// tiles that were in none of this many drawings are dropped
const KEPT_FOR: u64 = 200;
const GROUND: &str = "6a5844";

type Tiles = HashMap<([i32; 2], usize), (Rc<TileView>, u64)>;

/// A cover as the editor's view draws it: its picture on the GPU, and the tiles that were looked at.
pub struct GrownView {
    pub cover: Cover,
    picture: GpuTexture,
    ground_colour: Colour,
    // the ground's shape, and its picture as each thing it was asked to show
    sheet: OnceCell<(Arc<MeshData>, Arc<DrawnVegetation>)>,
    pictures: RefCell<HashMap<GroundLook, GpuTexture>>,
    tiles: RefCell<Tiles>,
    // how each layer takes light and wind
    settings: Vec<VegetationSettings>,
    count: OnceCell<usize>,
    drawings: Cell<u64>,
    /// How long the tiles that were last missing took to build.
    pub seconds: Cell<f32>,
}

fn upload(picture: &Picture) -> GpuTexture {
    let asset = Arc::new(TextureAsset::new_from_buffer(Some("cover"), picture.width.max(1), picture.height.max(1), &picture.rgba));
    // the view is a field of the texture asset, which the Arc keeps where it is
    unsafe { GpuTexture::new((&asset.view as *const _) as *const (), asset.clone()) }
}

impl GrownView {
    pub fn new(cover: Cover, ground_colour: Option<Colour>) -> GrownView {
        GrownView {
            picture: upload(cover.picture()),
            settings: cover.foliage.iter().map(foliage_settings).collect(),
            cover,
            ground_colour: ground_colour
                .or(Colour::parse(GROUND))
                .unwrap_or(Colour::new(0.4, 0.35, 0.27)),
            sheet: OnceCell::new(),
            pictures: RefCell::default(),
            tiles: RefCell::default(),
            count: OnceCell::new(),
            drawings: Cell::new(0),
            seconds: Cell::new(0.0),
        }
    }

    /// About how many elements the whole ground has.
    pub fn count(&self) -> usize {
        *self.count.get_or_init(|| self.cover.count().unwrap_or(0))
    }

    /// The tiles of `list`, those that are missing built.
    pub fn tiles(&self, list: &[([i32; 2], usize)]) -> Vec<Rc<TileView>> {
        let mut tiles = self.tiles.borrow_mut();
        let missing: Vec<_> = list
            .iter()
            .filter(|x| !tiles.contains_key(x))
            .copied()
            .collect();
        let now = self.drawings.get() + 1;
        self.drawings.set(now);
        if !missing.is_empty() {
            let start = std::time::Instant::now();
            for (key, mesh) in missing.iter().zip(self.cover.build(&missing)) {
                tiles.insert(*key, (Rc::new(TileView::new(mesh, &self.settings)), now));
            }
            self.seconds.set(start.elapsed().as_secs_f32());
        }
        let out = list
            .iter()
            .filter_map(|x| {
                let tile = tiles.get_mut(x)?;
                tile.1 = now;
                Some(tile.0.clone())
            })
            .collect();
        tiles.retain(|_, x| x.1 + KEPT_FOR > now);
        out
    }

    /// Lets go of every tile, as they are most of what a cover takes.
    pub fn rest(&self) {
        self.tiles.borrow_mut().clear();
    }

    /// Meshes of `layer`s for the view, drawn from the cover's picture, or plain in `colour` when it says so for a layer
    /// and step.
    pub fn meshes(&self, list: &[([i32; 2], usize)], alone: Option<usize>, colour: impl Fn(usize, usize) -> Option<[f32; 3]>) -> Vec<DrawnMesh> {
        let mut out = vec![];
        for ((tile, step), view) in list.iter().zip(self.tiles(list)) {
            for (layer, mesh, vegetation) in &view.layers {
                if alone.is_some_and(|x| x != *layer) {
                    continue;
                }
                let plain = colour(*layer, *step);
                let drawn = scenery::drawn(*layer, mesh.clone(), self.cover.origin(*tile), plain.unwrap_or([1.0; 3]), plain.is_none().then(|| self.picture.clone()));
                out.push(DrawnMesh { vegetation: Some(vegetation.clone()), ..drawn });
            }
        }
        out
    }

    /// One mesh of the cover's own, as an object of the view.
    pub fn mesh(&self, object: usize, mesh: covers_core::CoverMesh) -> Vec<DrawnMesh> {
        TileView::new(mesh, &self.settings)
            .layers
            .into_iter()
            .map(|(_, mesh, vegetation)| DrawnMesh {
                vegetation: Some(vegetation),
                ..scenery::drawn(object, mesh, [0.0; 3], [1.0; 3], Some(self.picture.clone()))
            })
            .collect()
    }

    /// The ground, painted as `look` says.
    pub fn ground(&self, look: GroundLook) -> Option<DrawnMesh> {
        let (lo, hi) = self.cover.bounds()?;
        let (sheet, vegetation) = self
            .sheet
            .get_or_init(|| {
                let sheet = scenery::ground(&self.cover, lo, hi);
                let still = sheet
                    .vertices
                    .iter()
                    .map(|_| VegetationVertex::default().vertex());
                let vegetation = vegetation(still, &[foliage_settings(&self.cover.stain_foliage())]);
                (Arc::new(sheet), vegetation)
            })
            .clone();
        let mut pictures = self.pictures.borrow_mut();
        let picture = pictures
            .entry(look)
            .or_insert_with(|| upload(&self.paint(look, lo, hi)));
        Some(DrawnMesh {
            // stained it takes light as what grows on it does; a heat map is no part of the cover
            vegetation: (look == GroundLook::Stained).then_some(vegetation),
            ..scenery::drawn(scenery::SCENERY, sheet, [0.0; 3], [1.0; 3], Some(picture.clone()))
        })
    }

    fn paint(&self, look: GroundLook, lo: [f32; 2], hi: [f32; 2]) -> Picture {
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        let per_metre = (1024.0 / size[0].max(size[1]).max(1.0)).min(10.0);
        let mut out = match look {
            GroundLook::Stained => self.cover.stain(lo, hi, per_metre).over(self.ground_colour),
            _ => {
                let [w, h] = size.map(|x| ((x * per_metre.min(5.0)) as u32).clamp(1, 1024));
                let mut picture = Picture::new(w, h);
                for v in 0..h {
                    for u in 0..w {
                        let at = [lo[0] + (u as f32 + 0.5) / w as f32 * size[0], lo[1] + (v as f32 + 0.5) / h as f32 * size[1]];
                        let level = match look {
                            GroundLook::Field(i) => self
                                .cover
                                .pattern_at(i, at[0], at[1])
                                .map_or(0.0, |x| x.level),
                            _ => self.cover.at(at[0], at[1]).thick,
                        };
                        let [r, g, b] = colours::heat(level);
                        picture.set(u, v, [r, g, b, 255]);
                    }
                }
                picture
            }
        };
        // closed ground stands apart
        let (w, h) = (out.width, out.height);
        for v in 0..h {
            for u in 0..w {
                let at = [lo[0] + (u as f32 + 0.5) / w as f32 * size[0], lo[1] + (v as f32 + 0.5) / h as f32 * size[1]];
                if !self.cover.is_open(at) {
                    out.set(u, v, [44, 44, 50, 255]);
                }
            }
        }
        out
    }
}
