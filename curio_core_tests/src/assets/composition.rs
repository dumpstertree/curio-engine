#[cfg(test)]
mod tests {
    use curio_core::{AssetCommon, Composition};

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
