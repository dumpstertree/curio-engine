//! Works out what goes where in a space. A `PlacementFile` (`.placement`) says what things need, prefer and keep away
//! from; a `Space` (`.space`, or made by the game) says where they may go; `PlacementFile::place` gives a list of them. No
//! name of a shape, map, tag, trace or thing means anything here: they are the game's.
mod maths;
pub mod format {
    pub(crate) mod around;
    pub(crate) mod at;
    pub(crate) mod colour;
    pub(crate) mod curve;
    pub(crate) mod field;
    pub(crate) mod field_default;
    pub(crate) mod field_kind;
    pub(crate) mod fields;
    pub(crate) mod fix;
    pub(crate) mod like;
    pub(crate) mod list_kind;
    pub(crate) mod map_type;
    pub(crate) mod name_kind;
    pub(crate) mod owner;
    pub(crate) mod piece;
    pub(crate) mod placement_file;
    pub(crate) mod read;
    pub(crate) mod reference;
    pub(crate) mod setting;
    pub(crate) mod stand_in;
    pub(crate) mod turn;
    pub(crate) mod write;
    pub(crate) mod yaml;
}
pub mod space {
    pub(crate) mod read_space;
    pub(crate) mod shape;
    #[allow(clippy::module_inception)]
    pub(crate) mod space;
    pub(crate) mod space_maps;
    pub(crate) mod write_space;
}
pub mod place {
    pub(crate) mod area_plan;
    pub(crate) mod barriers;
    pub(crate) mod filler;
    pub(crate) mod gather_plan;
    pub(crate) mod item;
    pub(crate) mod like_score;
    pub(crate) mod map_context;
    pub(crate) mod map_set;
    pub(crate) mod near;
    pub(crate) mod near_options;
    pub(crate) mod noise;
    pub(crate) mod obstruction;
    pub(crate) mod place_options;
    pub(crate) mod placed;
    pub(crate) mod reach;
    pub(crate) mod rng;
    pub(crate) mod rule_plan;
    pub(crate) mod rule_report;
    pub(crate) mod rule_run;
    pub(crate) mod run;
    pub(crate) mod spot;
    pub(crate) mod standing;
    pub(crate) mod step;
    pub(crate) mod stop;
    pub(crate) mod taken;
    pub(crate) mod taken_grid;
}
pub mod starters {
    pub(crate) mod sample_spaces;
    pub(crate) mod starting_points;
}

pub use format::around::Around;
pub use format::at::At;
pub use format::colour::Colour;
pub use format::curve::Curve;
pub use format::field::Field;
pub use format::field_default::FieldDefault;
pub use format::field_kind::FieldKind;
pub use format::fields::{FIELDS, field};
pub use format::fix::Fix;
pub use format::like::Like;
pub use format::list_kind::ListKind;
pub use format::map_type::MapType;
pub use format::name_kind::NameKind;
pub use format::owner::Owner;
pub use format::piece::Piece;
pub use format::placement_file::PlacementFile;
pub use format::read::clamped;
pub use format::reference::reference;
pub use format::setting::Setting;
pub use format::stand_in::StandIn;
pub use format::turn::Turn;
pub use format::yaml::{data_text, read_data};
pub use place::filler::Filler;
pub use place::item::Item;
pub use place::like_score::LikeScore;
pub use place::noise::noise_map;
pub use place::obstruction::Obstruction;
pub use place::place_options::PlaceOptions;
pub use place::placed::Placed;
pub use place::rule_report::RuleReport;
pub use place::standing::Standing;
pub use place::stop::Stop;
/// A value of a rule's `data`: whatever YAML the designer wrote.
pub use serde_yaml::Value as DataValue;
pub use space::shape::Shape;
pub use space::space::Space;
pub use space::space_maps::SpaceMaps;
pub use starters::sample_spaces::{EMPTY_SPACE, sample_space, sample_spaces};
pub use starters::starting_points::STARTING_POINTS;

/// A rule's own names and values, handed to the game untouched.
pub type Data = std::collections::BTreeMap<String, DataValue>;
