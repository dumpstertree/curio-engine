//! What must hold for any result, worked out again from the file and the space alone.
use placement_core::{ListKind, PlaceOptions, Placed, PlacementFile, Space, Stop};

pub fn file(text: &str) -> PlacementFile {
    let (file, fixes) = PlacementFile::read(text);
    assert!(fixes.is_empty(), "{fixes:?}");
    file
}

pub fn report(file: &PlacementFile, space: &Space, seed: u64) -> Placed {
    file.place_with(space, seed, &PlaceOptions { report: true, ..Default::default() })
}

pub fn count(placed: &Placed, rule: &str) -> usize {
    placed
        .items
        .iter()
        .filter(|x| x.rule == rule && x.around.is_none())
        .count()
}

pub fn distance(a: &placement_core::Item, b: &placement_core::Item) -> f32 {
    (a.position[0] - b.position[0]).hypot(a.position[2] - b.position[2])
}

/// Nothing breaks its rule's needs, clearances or spacing, or stands outside the open squares, and the report adds up.
pub fn holds(file: &PlacementFile, space: &Space, placed: &Placed) {
    for (i, item) in placed.items.iter().enumerate() {
        let at = [item.position[0], item.position[2]];
        let square = space
            .square_at(at)
            .unwrap_or_else(|| panic!("{item:?} is outside"));
        assert!(space.is_open(square), "{item:?} is on a closed square");
        let rule = file.resolved(file.find(ListKind::Rules, &item.rule).unwrap());
        let found = placed.report(&item.rule).unwrap();
        // a gathered thing has fields of its own: some piece of the rule must allow it
        let pieces = if item.around.is_some() { file.pieces(&rule.get("around")) } else { vec![rule.clone()] };
        let allowed = pieces.iter().any(|piece| {
            let clear = piece.get("clear").amounts().iter().all(|(name, wanted)| {
                space
                    .shape(name)
                    .is_none_or(|x| x.distance(at) >= wanted * 0.998)
            });
            let needs = piece
                .get("needs")
                .needs()
                .iter()
                .all(|(map, [low, high])| (*low..=*high).contains(&found.value(map, square)));
            let known = piece
                .get("things")
                .amounts()
                .iter()
                .any(|x| x.0 == item.thing);
            clear && needs && known && piece.get("spacing").number() == item.spacing
        });
        assert!(allowed, "{item:?} breaks its rule");
        if item.around.is_none() {
            assert!(
                rule.get("tags")
                    .names()
                    .iter()
                    .all(|x| space.has_tag(square, x))
            );
            assert!(
                !rule
                    .get("not_tags")
                    .names()
                    .iter()
                    .any(|x| space.has_tag(square, x))
            );
        }
        for (j, other) in placed.items.iter().enumerate().skip(i + 1) {
            if other.around == Some(i) || item.around == Some(j) {
                continue;
            }
            let wanted = (item.spacing + other.spacing) / 2.0;
            assert!(distance(item, other) >= wanted * 0.999, "{} and {} are {} apart and not {wanted}", item.thing, other.thing, distance(item, other));
        }
    }
    for found in &placed.reports {
        let rule = file.resolved(file.find(ListKind::Rules, &found.rule).unwrap());
        assert_eq!(found.stopped.iter().sum::<usize>(), found.spots);
        assert_eq!(found.placed(), count(placed, &found.rule));
        assert_eq!(found.items.len(), found.placed() + found.gathered);
        if rule.get("max_per").text() == "space" {
            assert!(found.placed() <= rule.get("max").number() as usize);
        }
        if rule.get("at") == placement_core::Setting::At(placement_core::At::Anywhere) {
            for stop in Stop::ALL.into_iter().skip(1) {
                assert_eq!(found.count(stop), found.squares.iter().filter(|x| **x == stop).count(), "{} {stop:?}", found.rule);
            }
        }
        for square in 0..space.squares() {
            assert!(!found.why(space, square).is_empty());
        }
    }
}
