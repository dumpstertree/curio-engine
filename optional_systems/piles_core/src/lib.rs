//! Piles for Curio: the `.pile` format, checking it, settling the pieces on each other, and building a pile's mesh and
//! picture. Nothing here needs the engine or a GPU; `piles` draws what this builds, and `piles_editor` designs it.
pub use design_core::{Colour, Curve, FieldDefault, Fix, Obstacle, Picture, Setting, Surface, Value};

mod format {
    pub mod field;
    pub mod field_kind;
    pub mod fields;
    pub mod level;
    pub mod owner;
    pub mod piece_file;
    pub mod pile_file;
    pub mod read;
    pub mod reference;
    pub mod shape_type;
    pub mod write;
}

pub use format::field::Field;
pub use format::field_kind::FieldKind;
pub use format::fields::{FIELDS, field, fields_of};
pub use format::level::Level;
pub use format::owner::Owner;
pub use format::piece_file::PieceFile;
pub use format::pile_file::PileFile;
pub use format::read::{clamped, setting};
pub use format::reference::reference;
pub use format::shape_type::ShapeType;
use format::{read, write};

mod shape {
    pub mod face;
    pub mod make;
    pub mod model_mesh;
    pub mod model_vertex;
    pub mod rolls;
    pub mod simple;
    pub mod solid;
}

pub use shape::make::turned;
pub use shape::model_mesh::ModelMesh;
pub use shape::model_vertex::ModelVertex;

mod settle {
    pub mod contact;
    pub mod footprint;
    pub mod heap_core;
    pub mod heap_shape;
    pub mod height_grid;
    pub mod hold;
    pub mod left_out;
    pub mod placed_piece;
    pub mod seat;
    pub mod settler;
    pub mod surroundings;
    pub mod turning;
    pub mod why;
}

pub use settle::heap_shape::HeapShape;
pub use settle::hold::Hold;
pub use settle::left_out::LeftOut;
pub use settle::placed_piece::PlacedPiece;
pub use settle::surroundings::Surroundings;
pub use settle::why::Why;

mod build {
    pub mod built;
    pub mod built_level;
    pub mod level_maker;
    pub mod paint;
    pub mod palette;
    pub mod pile_builder;
    pub mod pile_group;
    pub mod pile_mesh;
    pub mod pile_options;
    pub mod pile_vertex;
}

pub use build::built::Built;
pub use build::built_level::BuiltLevel;
pub use build::palette::Palette;
pub use build::pile_builder::{build, build_alone, build_with};
pub use build::pile_group::PileGroup;
pub use build::pile_mesh::PileMesh;
pub use build::pile_options::PileOptions;
pub use build::pile_vertex::{NOT_A_PIECE, PileVertex};

mod starters {
    pub mod starting_points;
}
pub use starters::starting_points::STARTING_POINTS;
