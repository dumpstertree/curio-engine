#[cfg(test)]
mod tests {
    use crate::checks::{cover, file};
    use covers_core::{Cover, CoverOptions, Ground};
    use placement_core::{Placed, PlacementFile, Shape, Space};
    use std::sync::Arc;

    const PLAIN: &str = "layers: [{ id: a, element: strand, density: 80, height: { value: 0.4, vary: 0 }, edge: 1 }]";

    fn field() -> Space {
        let mut space = Space::new(24, 24, 0.5);
        space.origin = [-3.0, 5.0];
        space
    }

    #[test]
    fn nothing_grows_on_closed_ground_or_outside_it() {
        let mut space = field();
        space.open = (0..space.squares())
            .map(|i| !(8..12).contains(&(i % 24)))
            .collect();
        let grown = cover(PLAIN, &Ground::new(space.clone()));
        let mut count = 0;
        for tile in grown.tiles() {
            for sprig in grown.grow(tile) {
                let [x, _, z] = sprig.root.place;
                let square = space.square_at([x, z]).expect("outside the space");
                assert!(space.is_open(square), "{x} {z}");
                count += 1;
            }
        }
        assert!(count > 3000, "{count}");
        assert_eq!(grown.at(2.0, 8.0).kind, None);
    }

    #[test]
    fn an_edge_grows_shorter_before_it_grows_thinner() {
        let grown = cover(PLAIN, &Ground::new(field()));
        let at = |inside: f32| grown.at(-3.0 + inside, 11.0);
        let whole = at(3.0);
        assert!((whole.density - 80.0).abs() < 0.01 && (whole.height - 0.4).abs() < 1e-4);
        let half = at(0.6);
        assert!(half.density > whole.density * 0.99 && half.height < whole.height * 0.7, "{half:?}");
        let last = at(0.1);
        assert!(last.density < whole.density * 0.3 && last.height < whole.height * 0.4, "{last:?}");
    }

    #[test]
    fn it_keeps_clear_of_shapes_and_follows_the_ground_up_and_down() {
        let mut space = field();
        space.add_shape(Shape::new("road").line(&[[-3.0, 11.0], [9.0, 11.0]]));
        space.add_shape(Shape::new("rock").point(3.0, 14.0, 1.0));
        space.height = Some(
            (0..space.squares())
                .map(|i| (i % 24) as f32 * 0.2)
                .collect(),
        );
        let grown = cover(&PLAIN.replace("edge: 1", "edge: 0.2, clear: { road: 1.5, rock: 0.5 }"), &Ground::new(space.clone()));
        for tile in grown.tiles() {
            for sprig in grown.grow(tile) {
                let [x, y, z] = sprig.root.place;
                assert!((z - 11.0).abs() >= 1.5 && (x - 3.0).hypot(z - 14.0) >= 1.5, "{x} {z}");
                assert!((y - space.height_at([x, z])).abs() < 1e-5);
                // it leans out of the slope, between straight up and square to it
                assert!(sprig.root.normal[0] < 0.0 || !(-2.5..8.5).contains(&x));
                assert!(sprig.root.up[1] >= sprig.root.normal[1]);
            }
        }
        // just outside is not kept clear too
        assert!(grown.at(0.0, 13.0).density > 70.0);
    }

    #[test]
    fn it_uses_the_maps_of_a_placement_and_what_it_left_behind() {
        let mut space = field();
        space.tag_where("sun", |at| at[0] > 3.0);
        let placement = PlacementFile::read("maps:\n  - { id: sunny, type: tag, values: { sun: 1 } }\nrules:\n  - { id: tree, things: { tree: 1 }, chance: 1, max: 1, leaves: { shade: 3 } }").0;
        let placed = placement.place(&space, 3);
        let tree = placed.items[0].position;
        let text = "maps: [{ id: under, type: trace, trace: shade }]\nlayers: [{ id: a, element: strand, density: 50, needs: { sunny: [0.5, 1] }, edge: 0 }, { id: b, element: chip, density: 50, needs: { under: [0.5, 1] }, edge: 0 }]";
        let ground = Ground {
            placed: Some(Arc::new(placed)),
            placement: Some(Arc::new(placement)),
            ..Ground::new(space)
        };
        let grown = Cover::new(&file(text), &ground, &CoverOptions::default());
        assert!(grown.fixes.is_empty(), "{:?}", grown.fixes);
        let density = |x: f32, z: f32, id: &str| {
            grown
                .at(x, z)
                .layers
                .iter()
                .find(|x| x.id == id)
                .map_or(0.0, |x| x.density)
        };
        assert_eq!(density(1.0, 11.0, "a"), 0.0);
        assert!((density(6.0, 11.0, "a") - 50.0).abs() < 0.01);
        assert!(density(tree[0], tree[2], "b") > 45.0);
        let away = [if tree[0] < 3.0 { 8.0 } else { -2.0 }, if tree[2] < 11.0 { 16.0 } else { 6.0 }];
        assert_eq!(density(away[0], away[1], "b"), 0.0);
    }

    #[test]
    fn covers_on_one_ground_read_what_the_others_left() {
        let ground = Ground::new(field());
        let first = cover("leaves: covered\nlayers: [{ id: a, element: strand, density: 300, width: 0.05, gaps: 0.5, gap_size: 2 }]", &ground);
        let mut placed = Placed::default();
        first.leave_in(&mut placed);
        assert_eq!(placed.traces["covered"].len(), 24 * 24);
        let ground = Ground { placed: Some(Arc::new(placed)), ..ground };
        let second = cover("layers: [{ id: b, element: chip, density: 100, needs: { covered: [0, 0.3] }, edge: 0 }]", &ground);
        let (mut bare, mut both) = (0, 0);
        for i in 0..400 {
            let (x, z) = (-2.0 + (i % 20) as f32 * 0.5, 6.0 + (i / 20) as f32 * 0.5);
            match (first.at(x, z).thick, second.at(x, z).density) {
                (thick, density) if thick > 0.8 => both += (density > 0.0) as u32,
                (thick, density) if thick == 0.0 => bare += (density > 50.0) as u32,
                _ => {}
            }
        }
        assert!(bare > 60 && both < 10, "{bare} {both}");
    }

    #[test]
    fn a_painted_map_is_laid_over_a_field() {
        let mut space = field();
        space.maps.insert(
            "mine".to_string(),
            (0..space.squares())
                .map(|i| if i % 24 < 12 { 0.0 } else { 0.5 })
                .collect(),
        );
        let text = "fields: { tall: { size: 3, paint: mine } }\nlayers: [{ id: a, element: strand, density: 50, height: { value: 1, by: tall } }]";
        let painted = cover(text, &Ground::new(space.clone()));
        let plain = cover(&text.replace(", paint: mine", ""), &Ground::new(space));
        for n in 0..20 {
            let z = 7.0 + n as f32 * 0.4;
            // half way leaves it, and the lowest takes all of it away
            assert_eq!(painted.at(6.0, z), plain.at(6.0, z));
            assert!(painted.at(0.0, z).height < 1e-3);
        }
    }
}
