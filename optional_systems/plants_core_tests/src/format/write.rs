#[cfg(test)]
mod tests {
    use plants_core::{Curve, LayerFile, LayerType, PlantFile, STARTING_POINTS, Setting, Value};

    #[test]
    fn every_starting_point_reads_back_the_same_after_writing() {
        for (name, text) in STARTING_POINTS {
            let (plant, fixes) = PlantFile::read(text);
            assert!(fixes.is_empty(), "{name}: {fixes:?}");
            let (again, fixes) = PlantFile::read(&plant.write());
            assert!(fixes.is_empty(), "{name}: {fixes:?}");
            assert_eq!(again, plant, "{name}");
        }
    }

    #[test]
    fn a_new_plant_made_in_code_writes_what_it_set() {
        let mut plant = PlantFile::default();
        let mut trunk = LayerFile::new("trunk", LayerType::Trunk);
        trunk
            .settings
            .insert("taper".to_string(), Setting::Value(Value::new(1.0, 0.1, Curve::new(&[[0.0, 1.0], [1.0, 0.3]]))));
        plant.layers.push(trunk);
        plant
            .settings
            .insert("crown.height".to_string(), Setting::Value(Value::plain(3.5)));
        let text = plant.write();
        assert!(text.contains("crown:\n  height: 3.5"), "{text}");
        assert!(text.contains("along"), "{text}");
        assert_eq!(PlantFile::read(&text).0, plant);
    }
}
