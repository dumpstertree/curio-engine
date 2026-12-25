#[cfg(test)]
mod tests {
    use surfaces_core::{LayerType, PartFile, Setting};

    #[test]
    fn a_layer_made_another_type_keeps_what_means_the_same() {
        let mut layer = PartFile::layer("a", LayerType::Stain);
        for (name, value) in [("amount", 0.7), ("size", 3.0), ("strength", 0.2), ("soft", 0.1)] {
            layer
                .settings
                .insert(name.to_string(), Setting::Number(value));
        }
        layer.set_kind(LayerType::Crack);
        assert_eq!((layer.id.as_str(), layer.kind()), ("a", Some(LayerType::Crack)));
        assert_eq!([layer.number("amount"), layer.number("strength"), layer.number("size")], [0.7, 0.2, 1.5]);
        assert!(!layer.settings.contains_key("soft"));
    }

    #[test]
    fn what_a_file_leaves_out_takes_its_default() {
        let layer = PartFile::layer("a", LayerType::Mark);
        assert_eq!((layer.number("amount"), layer.two("offset"), layer.number("nonsense")), (1.0, [0.0; 2], 0.0));
        assert_eq!(layer.title(), "a");
    }
}
