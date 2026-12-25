#[cfg(test)]
mod tests {
    use curio_core::AssetCommon;
    use surfaces::SurfaceAsset;
    use surfaces_core::STARTING_POINTS;

    #[test]
    fn a_surface_file_is_read_as_an_asset() {
        let surface = SurfaceAsset::from_bits(&STARTING_POINTS[0].1.as_bytes().to_vec());
        assert!(surface.fixes.is_empty() && surface.file.layers.len() == 7);
        assert_eq!(surface.file.approved_seed(2), 3);
    }

    #[test]
    fn a_broken_file_is_an_empty_surface_and_says_so() {
        for bits in [vec![0xff, 0xfe, 0x00], b"layers: [".to_vec(), vec![]] {
            let surface = SurfaceAsset::from_bits(&bits);
            assert!(surface.file.layers.is_empty());
            assert_eq!(surface.fixes.is_empty(), bits.is_empty());
        }
    }
}
