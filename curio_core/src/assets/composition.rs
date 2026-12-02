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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_is_optional() {
        // Exactly what the editor's New Comp writes.
        let comp = Composition::from_bits(&b"enabled: true\nname: \"New GameObject\"\ncomponents: []\nchildren: []\n".to_vec());
        assert_eq!(comp.base, "");
        assert_eq!(comp.name, "New GameObject");
    }

    #[test]
    fn base_is_optional_on_children() {
        let text = "enabled: true\nname: root\nbase: ''\ncomponents: []\nchildren:\n- enabled: true\n  name: child\n  components: []\n  children: []\n";
        let comp = Composition::from_bits(&text.as_bytes().to_vec());
        assert_eq!(comp.children.len(), 1);
        assert_eq!(comp.children[0].base, "");
    }

    #[test]
    fn base_is_kept_when_present() {
        let text = "enabled: true\nname: root\nbase: button\ncomponents: []\nchildren: []\n";
        assert_eq!(Composition::from_bits(&text.as_bytes().to_vec()).base, "button");
    }
}
