#[cfg(test)]
mod tests {
    use crate::checks::file;
    use surfaces_core::SurfaceFile;

    #[test]
    fn it_knows_the_maps_and_pictures_it_names() {
        let file = file("age_by: old\nlayers: [{ id: a, type: stain, needs: { wet: [0, 1], up: [0, 1] }, likes: { cold: 1, wet: 0 } }, { id: b, type: mark, picture: a.png }, { id: c, type: mark, picture: a.png }, { id: d, on: false, type: stain, needs: { hidden: [0, 1] } }]");
        assert_eq!(file.map_names(), ["cold", "old", "wet"]);
        assert_eq!(file.picture_names(), ["a.png"]);
    }

    #[test]
    fn seeds_count_through_those_approved() {
        let file = file("seeds: [4, 9]");
        assert_eq!([0, 1, 2].map(|n| file.approved_seed(n)), [4, 9, 4]);
        assert_eq!(SurfaceFile::new_id(&file.layers, "Old Moss"), "old_moss");
    }
}
