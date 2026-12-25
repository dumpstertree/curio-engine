//! Surfaces for Curio: the `.surface` format, checking it, and making the look of floors and walls. A file says what a
//! surface is laid with, how it has aged and what marks are on it; a `Place` says where it lies. Every texel is worked out
//! from its place and the seed alone, so any piece made by itself is the same as in the whole, and no seam can show.
//! Nothing here needs the engine or a GPU; `surfaces` draws it, and `surfaces_editor` designs it.
pub use design_core::{Colour, Curve, FieldDefault, Fix, ModelMesh, ModelVertex, Picture, Setting};
pub use placement_core;

mod format {
    pub mod field;
    pub mod field_kind;
    pub mod fields;
    pub mod layer_type;
    pub mod owner;
    pub mod part_file;
    pub mod read;
    pub mod reference;
    pub mod surface_file;
    pub mod write;
}

pub use format::field::Field;
pub use format::field_kind::FieldKind;
pub use format::fields::{FIELDS, FOLLOWS, OWN_MAPS, PATTERNS, field, fields_of};
pub use format::layer_type::LayerType;
pub use format::owner::Owner;
pub use format::part_file::PartFile;
pub use format::read::{MAX_LAYERS, clamped, setting};
pub use format::reference::reference;
pub use format::surface_file::SurfaceFile;
use format::{read, write};

mod place {
    pub mod band;
    pub mod column;
    pub mod end;
    pub mod face;
    pub mod floor;
    pub mod parts;
    #[allow(clippy::module_inception)]
    pub mod place;
    pub mod skin;
    pub mod spot;
    pub mod stain;
    pub mod stain_sheet;
    pub mod wall_lines;
}

pub use place::band::Band;
pub use place::column::Column;
pub use place::end::End;
pub use place::face::Face;
pub use place::floor::Floor;
pub use place::parts::Parts;
pub use place::place::Place;
pub use place::skin::Skin;
pub use place::spot::Spot;
pub use place::stain::Stain;
pub use place::stain_sheet::StainSheet;

mod pieces {
    pub mod cobble_cell;
    pub mod nearby;
    pub mod outlines;
    pub mod pattern_plan;
    pub mod piece;
}

mod make {
    pub mod chart;
    pub mod crack_line;
    pub mod cracks_near;
    pub mod follows;
    pub mod here;
    pub mod layer_at;
    pub mod layer_plan;
    pub mod look;
    pub mod made;
    pub mod mark_plan;
    pub mod mesher;
    pub mod own_map;
    pub mod patch;
    pub mod pattern_look;
    pub mod piece_at;
    pub mod piece_kept;
    pub mod sheet;
    pub mod sheet_vertex;
    pub mod sheets;
    pub mod shown;
    pub mod source;
    pub mod spot_plan;
    pub mod stand;
    pub mod surface;
    pub mod surface_at;
    pub mod surface_options;
    pub mod texel;
    pub mod worker;
}

pub use make::follows::Follows;
pub use make::layer_at::LayerAt;
pub use make::look::Look;
pub use make::made::Made;
pub use make::piece_at::PieceAt;
pub use make::sheet::Sheet;
pub use make::sheet_vertex::SheetVertex;
pub use make::surface::Surface;
pub use make::surface_at::SurfaceAt;
pub use make::surface_options::SurfaceOptions;

mod starters {
    pub mod starting_points;
}
pub use starters::starting_points::STARTING_POINTS;
