//! What the formats of the plant, pile, cover and surface designers share, so a curve, a colour, a wall or a seeded choice is the same
//! thing in each. Changing `rng` or `noise` changes everything already designed.
mod colour;
mod curve;
mod field_default;
mod fix;
mod foliage;
mod lattice;
pub mod maths;
mod model_mesh;
mod model_vertex;
pub mod noise;
mod obstacle;
mod picture;
pub mod reading;
pub mod rng;
mod setting;
pub mod share;
mod surface;
mod value;
pub mod writing;

pub use colour::Colour;
pub use curve::Curve;
pub use field_default::FieldDefault;
pub use fix::Fix;
pub use foliage::Foliage;
pub use lattice::Lattice;
pub use model_mesh::ModelMesh;
pub use model_vertex::ModelVertex;
pub use obstacle::Obstacle;
pub use picture::Picture;
pub use setting::Setting;
pub use surface::Surface;
pub use value::Value;
