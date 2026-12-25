#[cfg(test)]
mod tests {
    use crate::checks::{floor, only_floor, picture, surface};
    use std::collections::{BTreeMap, BTreeSet};
    use surfaces_core::{Column, Look, PATTERNS, Place, SurfaceOptions};

    #[test]
    fn every_pattern_lays_pieces_about_as_large_as_asked() {
        for kind in PATTERNS.iter().filter(|x| **x != "none") {
            for turn in [0, 30] {
                let s = surface(&format!("age: 0\npattern: {{ kind: {kind}, size: [0.8, 0.5], gap: 0.05, turn: {turn} }}"), &floor(16.0), &SurfaceOptions::default());
                let mut pieces = BTreeMap::new();
                for k in 0..64 * 64 {
                    let at = s
                        .floor_at([(k % 64) as f32 * 0.25 + 0.1, (k / 64) as f32 * 0.25 + 0.1])
                        .piece
                        .unwrap();
                    *pieces.entry(at.key).or_insert(0) += 1;
                }
                let area = 256.0 / pieces.len() as f32;
                let wanted = if *kind == "cobbles" { 0.64 } else { 0.4 };
                // those cut by the side are counted whole
                assert!((area / wanted - 0.93).abs() < 0.2, "{kind} turned {turn}: {area} m² each");
            }
        }
    }

    #[test]
    fn pieces_do_not_overlap_and_joints_go_all_round() {
        // no two pieces touch: going from one to another there is always a joint
        for kind in PATTERNS.iter().filter(|x| **x != "none") {
            let s = surface(&format!("age: 0\npattern: {{ kind: {kind}, size: [0.8, 0.5], gap: 0.1, uneven: 1 }}"), &floor(6.0), &SurfaceOptions { texels: 32.0, ..Default::default() });
            for z in 0..12 {
                let mut before: Option<u64> = None;
                for x in 0..192 {
                    let at = s
                        .floor_at([x as f32 / 32.0, z as f32 * 0.5 + 0.02])
                        .piece
                        .unwrap();
                    let own = (at.edge > 0.0).then_some(at.key);
                    if let (Some(a), Some(b)) = (before, own) {
                        assert_eq!(a, b, "{kind} at {x} {z}");
                    }
                    before = own;
                }
            }
        }
    }

    #[test]
    fn chequered_tiles_take_turns_and_a_border_keeps_to_the_walls() {
        let place = crate::checks::room(6.0, 1.0);
        let s = surface(
            "age: 0\npattern: { kind: tiles, size: [1, 1], uneven: 0, vary: 0, edge: 0, gap: 0, chequer: true, colours: ['ffffff', '000000', 'ff0000'], border: 0.5, border_colour: '00ff00' }",
            &place,
            &SurfaceOptions::default(),
        );
        for z in 1..5 {
            for x in 1..5 {
                let c = s.floor_at([x as f32 + 0.5, z as f32 + 0.5]).colour.bytes();
                assert_eq!(c[0] > 128, (x + z) % 2 == 0, "{x} {z} {c:?}");
                assert!(c[0].abs_diff(c[1]) < 3, "the third colour is not used");
            }
        }
        for at in [[0.2, 3.0], [5.8, 3.0], [3.0, 0.2], [3.0, 5.8]] {
            let c = s.floor_at(at).colour.bytes();
            assert!(c[1] > 200 && c[0] < 40, "{at:?} {c:?}");
        }
    }

    #[test]
    fn a_whole_number_of_pieces_goes_round_a_column() {
        for kind in ["slabs", "tiles", "bricks", "cobbles", "plates"] {
            let place = Place {
                columns: vec![Column::round([4.0, 0.0, 3.0], 0.7, 3.0, 16)],
                ..Default::default()
            };
            let s = surface(&format!("age: 0\npattern: {{ kind: {kind}, size: [0.5, 0.4], gap: 0.04, chequer: true }}"), &place, &SurfaceOptions::default());
            let girth = place.columns[0].girth();
            for up in 0..20 {
                let up = 0.07 + up as f32 * 0.14;
                let a = s.column_at(0, 0.001, up).unwrap();
                let b = s.column_at(0, girth - 0.001, up).unwrap();
                let (a, b) = (a.piece.unwrap(), b.piece.unwrap());
                // the same piece, or one to each side of a joint
                assert!(a.key == b.key || (a.edge.abs() < 0.12 && b.edge.abs() < 0.12), "{kind} at {up}: {a:?} {b:?}");
            }
            assert!(picture(s.make_all()).width >= 69);
        }
    }

    #[test]
    fn rivets_grain_and_veins_show() {
        let look = |more: &str| only_floor(&surface(&format!("age: 0\npattern: {{ kind: plates, vary: 0, {more} }}"), &floor(4.0), &SurfaceOptions::default()), Look::Real);
        let plain = look("reseed: 0");
        for more in ["rivets: 0.3", "grain: 1", "veins: 1", "turn: 20", "reseed: 4"] {
            let other = look(more);
            let changed = plain
                .rgba
                .chunks(4)
                .zip(other.rgba.chunks(4))
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 60, "{more}: {changed}");
        }
        let shades: BTreeSet<&[u8]> = plain.rgba.chunks(4).collect();
        assert!(shades.len() > 5);
    }
}
