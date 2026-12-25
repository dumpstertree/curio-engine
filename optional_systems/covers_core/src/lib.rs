//! Covers for Curio: the `.cover` format, checking it, and growing a continuous surface of small elements over any ground.
//! Every element is worked out from its square metre, its layer and the seed alone, so any piece of ground built by itself
//! is the same as in the whole. Nothing here needs the engine or a GPU; `covers` draws it, and `covers_editor` designs it.
pub use design_core::{Colour, Curve, FieldDefault, Fix, Foliage, ModelMesh, ModelVertex, Picture, Setting, Value};
pub use placement_core;

mod format {
    pub mod cover_file;
    pub mod element_type;
    pub mod field;
    pub mod field_kind;
    pub mod fields;
    pub mod owner;
    pub mod part_file;
    pub mod read;
    pub mod reference;
    pub mod write;
}

pub use format::cover_file::CoverFile;
pub use format::element_type::ElementType;
pub use format::field::Field;
pub use format::field_kind::FieldKind;
pub use format::fields::{FIELDS, MADE_PICTURES, field, fields_of};
pub use format::owner::Owner;
pub use format::part_file::PartFile;
pub use format::read::{MAX_PATTERNS, clamped, setting};
pub use format::reference::reference;
use format::{read, write};

mod ground {
    #[allow(clippy::module_inception)]
    pub mod ground;
    pub mod ground_colour;
    pub mod land;
    pub mod reach;
    pub mod soil;
}

pub use ground::ground::Ground;
pub use ground::ground_colour::GroundColour;

mod grow {
    pub mod cover_at;
    pub mod followed;
    pub mod form;
    pub mod grower;
    pub mod layer_at;
    pub mod layer_plan;
    pub mod number_plan;
    pub mod pattern_plan;
    pub mod root;
    pub mod source;
    pub mod spot;
    pub mod sprig;
    pub mod swells;
}

pub use grow::cover_at::CoverAt;
pub use grow::followed::Followed;
pub use grow::form::Form;
pub use grow::layer_at::LayerAt;
pub use grow::root::Root;
pub use grow::sprig::Sprig;

mod build {
    pub mod cards;
    pub mod cost;
    pub mod cover;
    pub mod cover_mesh;
    pub mod cover_options;
    pub mod cover_vertex;
    pub mod elements;
    pub mod layer_paint;
    pub mod look;
    pub mod mean;
    pub mod near_far;
    pub mod paints;
    pub mod stain;
    pub mod step;
}

pub use build::cost::Cost;
pub use build::cover::{Cover, TILE};
pub use build::cover_mesh::CoverMesh;
pub use build::cover_options::CoverOptions;
pub use build::cover_vertex::CoverVertex;
pub use build::near_far::NearFar;
pub use build::stain::Stain;
pub use build::step::Step;

mod starters {
    pub mod starting_points;
}
pub use starters::starting_points::STARTING_POINTS;
