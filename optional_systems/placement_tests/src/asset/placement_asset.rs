#[cfg(test)]
mod tests {
    use curio_core::AssetCommon;
    use placement::placement_core::{STARTING_POINTS, sample_space};
    use placement::{PlaceOptions, PlacementAsset, Shape, Space, SpaceAsset};

    #[test]
    fn a_game_loads_both_files_and_gets_a_list() {
        let placement = PlacementAsset::from_bits(&STARTING_POINTS[3].1.as_bytes().to_vec());
        assert!(placement.fixes.is_empty());
        let mut made = sample_space("Hills").unwrap();
        made.maps
            .insert("sunlight".to_string(), vec![0.5; made.squares()]);
        let saved = SpaceAsset::from_bits(&made.write().into_bytes());
        assert!(saved.fixes.is_empty());
        assert_eq!(saved.space, made);
        let placed = placement.place(&saved.space, 9);
        assert!(!placed.items.is_empty() && placed.reports.is_empty());
        assert_eq!(placed.items, placement.place(&made, 9).items);
        let more = placement.place_with(
            &made,
            10,
            &PlaceOptions {
                over: Some(&placed),
                report: true,
                ..Default::default()
            },
        );
        assert_eq!(more.reports.len(), 4);
    }

    #[test]
    fn a_games_own_shapes_can_be_named_anything() {
        let placement = PlacementAsset::from_bits(&b"rules: [ { id: r, things: { '???': 1 }, clear: { 'x y z': 3 } } ]".to_vec());
        let mut space = Space::new(20, 20, 1.0);
        space.add_shape(Shape::new("x y z").point(10.0, 10.0, 0.0));
        let placed = placement.place(&space, 1);
        assert!(
            placed
                .items
                .iter()
                .all(|i| i.thing == "???" && (i.position[0] - 10.0).hypot(i.position[2] - 10.0) >= 2.99)
        );
        assert!(placed.fixes.is_empty() && !placed.items.is_empty());
    }

    #[test]
    fn broken_files_load_as_empty_ones_and_say_why() {
        assert!(
            !PlacementAsset::from_bits(&b"rules: [ {id".to_vec())
                .fixes
                .is_empty()
        );
        assert!(
            !SpaceAsset::from_bits(&vec![0xff, 0x00, 0x13])
                .fixes
                .is_empty()
        );
    }
}
