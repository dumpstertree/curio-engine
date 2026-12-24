#[cfg(test)]
mod tests {
    use curio_core::AssetCommon;
    use plants::PlantAsset;
    use plants_core::{GrowOptions, STARTING_POINTS};

    #[test]
    fn a_game_can_take_the_plain_mesh_data_without_the_facet() {
        let oak = PlantAsset::from_bits(&STARTING_POINTS[0].1.as_bytes().to_vec());
        assert!(oak.fixes.is_empty());
        let grown = oak.grow(&GrowOptions::seed(9));
        let level = &grown.levels[0];
        assert!(!level.bark.vertices.is_empty() && !level.leaves.indices.is_empty());
        assert!(grown.picture.width > 0 && grown.height > 0.0);
    }

    #[test]
    fn a_broken_file_loads_as_an_empty_plant_and_says_why() {
        let broken = PlantAsset::from_bits(&b"layers: [ {type: oak".to_vec());
        assert!(!broken.fixes.is_empty());
        assert!(
            broken
                .grow(&GrowOptions::seed(1))
                .levels
                .iter()
                .all(|l| l.bark.is_empty() && l.leaves.is_empty())
        );
        let binary = PlantAsset::from_bits(&vec![0xff, 0x00, 0x13, 0x80]);
        assert!(binary.plant.layers.is_empty());
    }

    #[test]
    fn approved_seeds_count_through_the_designers_list() {
        let plant = PlantAsset::from_bits(&b"seeds: [3, 8, 11]\n".to_vec());
        assert_eq!([0, 1, 2, 3].map(|n| plant.approved_seed(n)), [3, 8, 11, 3]);
        let none = PlantAsset::from_bits(&b"seeds: []\n".to_vec());
        assert_eq!(none.approved_seed(5), 5);
    }
}
