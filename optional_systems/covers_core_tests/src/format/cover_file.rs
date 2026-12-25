#[cfg(test)]
mod tests {
    use crate::checks::starter;
    use covers_core::{CoverFile, ElementType, PartFile};

    #[test]
    fn a_field_is_renamed_wherever_it_is_used() {
        let mut file = starter("Meadow");
        assert!(!file.rename_pattern("tall", "lean"), "that name is taken");
        assert!(!file.rename_pattern("tall", " "));
        assert!(file.rename_pattern("tall", "swell"));
        let text = file.write();
        assert!(!text.contains("tall"), "{text}");
        assert!(CoverFile::read(&text).1.is_empty());
        assert_eq!(file.layers[0].value("height").by, "swell");
        assert!(file.rename_pattern("hue", "shade"));
        assert_eq!(file.layers[0].text("colour_by"), "shade");
    }

    #[test]
    fn new_ids_are_never_taken() {
        let taken = [PartFile::layer("strand", ElementType::Strand), PartFile::layer("strand_2", ElementType::Strand)];
        assert_eq!(CoverFile::new_id(&taken, "Strand"), "strand_3");
        assert_eq!(CoverFile::new_id(&taken, ""), "layer");
    }

    #[test]
    fn another_element_drops_only_the_shape() {
        let mut layer = starter("Meadow").layers[0].clone();
        layer.set_element(ElementType::Chip);
        assert!(layer.settings.contains_key("density") && layer.settings.contains_key("colours"));
        assert!(!layer.settings.contains_key("height") && !layer.settings.contains_key("bend"));
    }
}
