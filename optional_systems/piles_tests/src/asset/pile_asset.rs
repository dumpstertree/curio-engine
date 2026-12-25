#[cfg(test)]
mod tests {
    use curio_core::AssetCommon;
    use piles::PileAsset;
    use piles_core::{PileOptions, STARTING_POINTS};

    #[test]
    fn a_broken_file_loads_as_an_empty_pile_and_says_why() {
        let broken = PileAsset::from_bits(&b"pieces: [ {shape: stone".to_vec());
        assert!(!broken.fixes.is_empty());
        assert!(
            piles_core::build(&broken.pile, &PileOptions::seed(1))
                .placed
                .is_empty()
        );
        let binary = PileAsset::from_bits(&vec![0xff, 0x00, 0x13, 0x80]);
        assert!(binary.pile.pieces.is_empty());
    }

    #[test]
    fn a_game_can_take_the_plain_mesh_data_without_the_facet() {
        let wall = PileAsset::from_bits(&STARTING_POINTS[2].1.as_bytes().to_vec());
        assert!(wall.fixes.is_empty());
        let built = wall.build(&PileOptions::seed(9));
        assert!(!built.levels[0].mesh.is_empty() && built.picture.width > 0);
        assert!(built.height() > 0.0 && built.placed.iter().all(|x| x.size > 0.0));
    }

    #[test]
    fn approved_seeds_count_through_the_designers_list() {
        let pile = PileAsset::from_bits(&b"seeds: [3, 8, 11]\n".to_vec());
        assert_eq!([0, 1, 2, 3].map(|n| pile.approved_seed(n)), [3, 8, 11, 3]);
        let none = PileAsset::from_bits(&b"seeds: []\n".to_vec());
        assert_eq!(none.approved_seed(5), 5);
    }
}
