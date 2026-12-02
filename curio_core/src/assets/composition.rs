use crate::{AssetCommon, CompositionFacet};
use serde::{Deserialize, Serialize};

/// Representation of a Form hierachy including Facets to be spawned during runtime
#[derive(Serialize, Deserialize)]
pub struct Composition {
    pub enabled: bool,
    /// Name or uid of a Composition to spawn this one from; empty means no base.
    /// Optional on disk: the editor leaves the line out for objects without a base.
    #[serde(default)]
    pub base: String,
    pub name: String,
    pub components: Vec<CompositionFacet>,
    pub children: Vec<Composition>,
}
impl AssetCommon<Composition> for Composition {
    fn from_bits(bits: &Vec<u8>) -> Composition {
        let string = String::from_utf8(bits.to_vec()).expect("Failed to convert bits to String for Composition::from_bits");
        return serde_yaml::from_str::<Composition>(&string).expect("Failed to cast Composition from bits");
    }
}
