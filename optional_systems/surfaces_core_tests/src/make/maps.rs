#[cfg(test)]
mod tests {
    use crate::checks::surface;
    use covers_core::{Cover, CoverFile, CoverOptions, Ground};
    use placement_core::{Placed, PlacementFile, Space};
    use std::sync::Arc;
    use surfaces_core::{Place, Surface, SurfaceOptions};

    const PAVED: &str = "age: 1\npattern: { kind: tiles, size: [1, 1], gap: 0.05 }\nlayers: [{ id: gone, type: missing, amount: 0.5, size: 5 }, { id: damp, type: stain, amount: 0.5, size: 4, leaves: wet }]";

    fn paved() -> (Space, Surface) {
        let space = Space::new(48, 48, 0.5);
        let s = surface(PAVED, &Place::of_space(space.clone(), 0.0), &SurfaceOptions::default());
        (space, s)
    }

    #[test]
    fn its_maps_say_what_is_there() {
        let (space, s) = paved();
        let maps = s.maps();
        assert_eq!(maps.keys().collect::<Vec<_>>(), ["broken", "paved", "wet"]);
        for i in 0..space.squares() {
            let at = s.floor_at(space.centre(i));
            // a square in the middle of a tile is all of it
            if at.piece.is_none_or(|x| x.edge > 0.4) {
                assert!((maps["paved"][i] > 0.5) == at.is_paved());
            }
            assert!((maps["paved"][i] + maps["broken"][i] - 1.0).abs() < 1e-5);
        }
        let share = maps["paved"].iter().sum::<f32>() / space.squares() as f32;
        assert!((0.25..0.75).contains(&share), "{share}");
        // without a space there is nothing to give a value for
        assert!(
            surface(PAVED, &Place::default(), &SurfaceOptions::default())
                .maps()
                .is_empty()
        );
    }

    #[test]
    fn a_placement_reads_paved_as_a_trace_or_from_the_space() {
        let (mut space, s) = paved();
        let mut left = Placed::default();
        s.leave_in(&mut left);
        let rule = "rules: [{ id: tufts, things: [tuft], max: 60, chance: 1, spacing: 0.3, needs: { paved: [0, 0.2] } }]";
        let (by_trace, wrong) = PlacementFile::read(&format!("maps: [{{ id: paved, type: trace, trace: paved }}]\n{rule}"));
        assert!(wrong.is_empty(), "{wrong:?}");
        let options = placement_core::PlaceOptions { over: Some(&left), ..Default::default() };
        let placed = by_trace.place_with(&space, 3, &options);
        s.add_to(&mut space);
        let (by_map, wrong) = PlacementFile::read(&format!("maps: [{{ id: paved, type: game }}]\n{rule}"));
        assert!(wrong.is_empty(), "{wrong:?}");
        for items in [&placed.items, &by_map.place(&space, 3).items] {
            assert!(items.len() > 30, "{}", items.len());
            for item in items {
                let square = space
                    .square_at([item.position[0], item.position[2]])
                    .unwrap();
                assert!(space.maps["paved"][square] <= 0.2);
            }
        }
    }

    #[test]
    fn a_cover_reads_paved_as_a_trace_or_from_the_space() {
        let (mut space, s) = paved();
        let grass = CoverFile::read("layers: [{ id: a, element: strand, density: 40, needs: { paved: [0, 0.4] } }]").0;
        let mut left = Placed::default();
        s.leave_in(&mut left);
        let traced = Ground {
            placed: Some(Arc::new(left)),
            ..Ground::new(space.clone())
        };
        s.add_to(&mut space);
        for ground in [traced, Ground::new(space.clone())] {
            let cover = Cover::new(&grass, &ground, &CoverOptions::default());
            assert!(cover.fixes.is_empty(), "{:?}", cover.fixes);
            let (mut on, mut off) = (0, 0);
            for z in 0..24 {
                for sprig in (0..24).flat_map(|x| cover.square([x, z])) {
                    let at = s.floor_at([sprig.root.place[0], sprig.root.place[2]]);
                    if at.is_paved() { on += 1 } else { off += 1 }
                }
            }
            assert!(off > 1000 && on * 8 < off, "{on} on it and {off} off it");
        }
    }

    #[test]
    fn a_map_says_how_old_each_place_is() {
        let mut space = Space::new(20, 20, 1.0);
        space
            .maps
            .insert("old".to_string(), (0..400).map(|i| (i % 20 >= 10) as u8 as f32).collect());
        let s = surface("age: 0.5\nage_by: old\npattern: { kind: bricks }\nlayers: [{ id: a, type: missing, amount: 0.6, size: 1 }]", &Place::of_space(space, 0.0), &SurfaceOptions::default());
        let gone = |from: f32| {
            (0..400)
                .filter(|k| {
                    !s.floor_at([from + (k % 20) as f32 * 0.4, (k / 20) as f32])
                        .is_paved()
                })
                .count()
        };
        assert_eq!(gone(0.5), 0);
        assert!(gone(11.5) > 150);
    }
}
