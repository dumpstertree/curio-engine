#[cfg(test)]
mod tests {
    use covers::CoverAsset;
    use covers_core::STARTING_POINTS;
    use curio_core::AssetCommon;

    #[test]
    fn a_cover_file_is_read_as_an_asset() {
        let cover = CoverAsset::from_bits(&STARTING_POINTS[0].1.as_bytes().to_vec());
        assert!(cover.fixes.is_empty() && cover.file.layers.len() == 1);
        assert_eq!(cover.file.approved_seed(2), 3);
    }

    #[test]
    fn a_broken_file_is_an_empty_cover_and_says_so() {
        for bits in [vec![0xff, 0xfe, 0x00], b"layers: [".to_vec(), vec![]] {
            let cover = CoverAsset::from_bits(&bits);
            assert!(cover.file.layers.is_empty());
            assert_eq!(cover.fixes.is_empty(), bits.is_empty());
        }
    }
}
