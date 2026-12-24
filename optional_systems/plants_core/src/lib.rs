//! Plants for Curio: the `.plant` format, checking it, and growing a plant's meshes and picture from it. Nothing here
//! needs the engine or a GPU; `plants` draws what this grows, and `plants_editor` designs it.
mod format {
    pub mod colour;
    pub mod curve;
    pub mod field;
    pub mod field_default;
    pub mod field_kind;
    pub mod fields;
    pub mod fix;
    pub mod layer_file;
    pub mod layer_type;
    pub mod level;
    pub mod plant_file;
    pub mod plant_state;
    pub mod read;
    pub mod reference;
    pub mod setting;
    pub mod value;
    pub mod write;
}

pub use format::colour::Colour;
pub use format::curve::Curve;
pub use format::field::Field;
pub use format::field_default::FieldDefault;
pub use format::field_kind::FieldKind;
pub use format::fields::{FIELDS, field, fields_of};
pub use format::fix::Fix;
pub use format::layer_file::LayerFile;
pub use format::layer_type::LayerType;
pub use format::level::Level;
pub use format::plant_file::PlantFile;
pub use format::plant_state::PlantState;
pub use format::read::{clamped, setting};
pub use format::reference::reference;
pub use format::setting::Setting;
pub use format::value::Value;
use format::{read, write};

pub(crate) mod grow {
    pub mod climb;
    pub mod crown;
    pub mod grow_options;
    pub mod grower;
    pub mod lamp;
    pub mod marked_point;
    pub mod maths;
    pub mod model_placement;
    pub mod noise;
    pub mod obstacle;
    pub mod plant_growth;
    pub mod ribbon;
    pub mod rng;
    pub mod skeleton;
    pub mod sprite;
    pub mod sprite_form;
    pub mod stem;
    pub mod stem_point;
    pub mod surface;
    pub mod surroundings;
}

pub(crate) mod build {
    pub mod atlas;
    pub mod builder;
    pub mod grown;
    pub mod grown_level;
    pub mod grown_mesh;
    pub mod level_stats;
    pub mod mesh_builder;
    pub mod paint;
    pub mod picture;
    pub mod plant_vertex;
}

pub use build::atlas::Atlas;
pub use build::builder::Builder;
pub use build::grown::Grown;
pub use build::grown_level::GrownLevel;
pub use build::grown_mesh::GrownMesh;
pub use build::level_stats::LevelStats;
pub use build::mesh_builder::MeshBuilder;
pub use build::picture::Picture;
pub use build::plant_vertex::PlantVertex;
pub use grow::crown::Crown;
pub use grow::grow_options::GrowOptions;
pub use grow::grower::Grower;
pub use grow::lamp::Lamp;
pub use grow::marked_point::MarkedPoint;
pub use grow::model_placement::ModelPlacement;
pub use grow::obstacle::Obstacle;
pub use grow::plant_growth::grow;
pub use grow::ribbon::Ribbon;
pub use grow::skeleton::Skeleton;
pub use grow::sprite::Sprite;
pub use grow::sprite_form::SpriteForm;
pub use grow::stem::Stem;
pub use grow::stem_point::StemPoint;
pub use grow::surface::Surface;
pub use grow::surroundings::Surroundings;

pub(crate) mod starters {
    pub mod starting_points;
}
pub use starters::starting_points::{STARTING_POINTS, test_corner};
