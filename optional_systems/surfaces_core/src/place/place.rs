use crate::{Column, Face, Floor, Parts, Stain, StainSheet};
use placement_core::{Placed, PlacementFile, Space};
use std::sync::Arc;

/// Where a surface lies and what each spot of it is like, as a game or the editor describes it.
#[derive(Debug, Clone, Default)]
pub struct Place {
    /// The ground: its maps, its shapes and what is open. None is flat ground without an end.
    pub space: Option<Arc<Space>>,
    /// What placement left behind: traces to read, and things to paint marks at.
    pub placed: Option<Arc<Placed>>,
    /// A placement whose maps the surface may use beside its own.
    pub placement: Option<Arc<PlacementFile>>,
    /// The seed those maps are worked out with, so they are the placement's own; none takes the surface's.
    pub map_seed: Option<u64>,
    pub floors: Vec<Floor>,
    pub faces: Vec<Face>,
    pub columns: Vec<Column>,
    /// What stands on it and stains it, under the layers above the last `missing` one.
    pub stains: Vec<Stain>,
    pub stain_sheets: Vec<StainSheet>,
}

impl Place {
    /// The open ground of `space`, with walls `walls` metres high round it; 0 for none.
    pub fn of_space(space: impl Into<Arc<Space>>, walls: f32) -> Place {
        let space = space.into();
        let (sound, _) = space.checked();
        Place {
            floors: Floor::of_space(&sound),
            faces: if walls > 0.0 { Face::round_space(&sound, walls) } else { vec![] },
            space: Some(space.clone()),
            ..Place::default()
        }
    }

    /// Everything there is to make.
    pub fn parts(&self) -> Parts {
        Parts {
            floors: (0..self.floors.len()).collect(),
            faces: (0..self.faces.len()).collect(),
            columns: (0..self.columns.len()).collect(),
        }
    }
}
