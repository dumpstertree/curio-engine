#[cfg(test)]
mod tests {
    use crate::checks::{room, surface};
    use placement_core::{PlacementFile, Shape, Space};
    use std::sync::Arc;
    use surfaces_core::{Column, Picture, Place, Spot, Surface, SurfaceOptions};

    // red to the left, blue to the right and see-through in its lower half
    fn sign() -> (String, Picture) {
        let mut picture = Picture::new(16, 16);
        for y in 0..8 {
            for x in 0..16 {
                picture.set(x, y, if x < 8 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
            }
        }
        ("sign.png".to_string(), picture)
    }

    fn options() -> SurfaceOptions {
        SurfaceOptions { pictures: vec![sign()], ..Default::default() }
    }

    const MARK: &str = "{ id: sign, type: mark, picture: sign.png, at: shrine, size: 1, strength: 1 }";

    fn shrine() -> Place {
        let mut place = room(6.0, 4.0);
        for (i, along) in [(0, 2.0), (1, 3.0), (2, 4.0), (3, 1.0)] {
            place.faces[i].spots.push(Spot::new("shrine", along, 2.0));
        }
        place
    }

    #[test]
    fn it_is_painted_the_right_way_up_on_every_wall() {
        let s = surface(&format!("layers: [{MARK}]"), &shrine(), &options());
        for (face, along) in [(0, 2.0), (1, 3.0), (2, 4.0), (3, 1.0)] {
            let at = |dx: f32, dy: f32| s.face_at(face, along + dx, 2.0 + dy).unwrap();
            let (left, right) = (at(-0.3, 0.3).colour.bytes(), at(0.3, 0.3).colour.bytes());
            assert!(left[0] > 250 && left[2] < 5 && right[2] > 250 && right[0] < 5, "{left:?} {right:?}");
            assert!(at(0.3, -0.3).amount("sign") == 0.0 && at(0.7, 0.3).amount("sign") == 0.0);
        }
        assert_eq!(s.marks().len(), 4);
    }

    #[test]
    fn it_runs_on_over_two_faces_of_one_wall() {
        let mut place = shrine();
        let long = place.faces[0].clone();
        place.faces[0].width = 2.0;
        let mut rest = long.clone();
        rest.foot[0] = 2.0;
        rest.width = 4.0;
        rest.spots.clear();
        place.faces.push(rest);
        let s = surface(&format!("layers: [{MARK}]"), &place, &options());
        assert!(s.face_at(0, 1.7, 2.3).unwrap().colour.bytes()[0] > 250);
        assert!(s.face_at(4, 0.3, 2.3).unwrap().colour.bytes()[2] > 250);
    }

    #[test]
    fn a_shape_or_a_placement_puts_it_on_the_floor() {
        let mut space = Space::new(20, 20, 0.5);
        space.add_shape(Shape::new("shrine").point(3.0, 3.0, 0.0));
        let rules = PlacementFile::read("rules: [{ id: altar, things: [altar], max: 2, chance: 1, spacing: 2 }]").0;
        let placed = rules.place(&space, 5);
        let place = Place {
            placed: Some(Arc::new(placed.clone())),
            ..Place::of_space(space, 0.0)
        };
        let s = surface(&format!("layers: [{MARK}]"), &place, &options());
        assert!(s.floor_at([2.7, 2.7]).colour.bytes()[0] > 250 && s.floor_at([3.3, 2.7]).colour.bytes()[2] > 250);
        let s = surface(&format!("layers: [{}]", MARK.replace("shrine", "altar")), &place, &options());
        assert_eq!(s.marks().len(), 2);
        for ((_, corners), item) in s.marks().iter().zip(&placed.items) {
            let middle = [0, 2].map(|k| (corners[0][k] + corners[2][k]) * 0.5);
            assert!((middle[0] - item.position[0]).abs() < 1e-3 && (middle[1] - item.position[2]).abs() < 1e-3);
        }
    }

    #[test]
    fn it_is_moved_turned_and_sized() {
        let s = surface(&format!("layers: [{}]", MARK.replace("size: 1", "size: 2, offset: [0.5, -1], turn: 90")), &shrine(), &options());
        // its middle is at 2.5 along and 3 up, and what was its left is now up
        let at = |dx: f32, dy: f32| s.face_at(0, 2.5 + dx, 3.0 + dy).unwrap();
        assert!(at(0.6, 0.6).colour.bytes()[0] > 250, "{:?}", at(0.6, 0.6).colour);
        assert!(at(0.6, -0.6).colour.bytes()[2] > 250);
        assert_eq!(at(-0.6, 0.6).amount("sign"), 0.0);
    }

    #[test]
    fn it_goes_round_a_column() {
        let mut column = Column::round([3.0, 0.0, 3.0], 1.0, 3.0, 24);
        column.spots.push(Spot::new("shrine", 2.0, 1.5));
        let place = Place { columns: vec![column], ..Default::default() };
        let s = surface(&format!("layers: [{MARK}]"), &place, &options());
        let at = |along: f32, up: f32| s.column_at(0, along, up).unwrap().colour.bytes();
        assert!(at(1.7, 1.8)[0] > 250 && at(2.3, 1.8)[2] > 250);
        assert_eq!(s.column_at(0, 2.3, 1.2).unwrap().amount("sign"), 0.0);
    }

    // the share of the sign that still shows its own colours
    fn left(s: &Surface) -> f32 {
        let mut all = 0;
        let mut own = 0;
        for k in 0..400 {
            let (dx, dy) = ((k % 20) as f32 * 0.045 - 0.43, (k / 20) as f32 * 0.02 + 0.05);
            let c = s.face_at(0, 2.0 + dx, 2.0 + dy).unwrap().colour.bytes();
            all += 1;
            own += (c[0].max(c[2]) > 245 && c[1] < 10) as i32;
        }
        own as f32 / all as f32
    }

    #[test]
    fn what_lies_over_it_cracks_chips_and_grows_over_it() {
        let make = |over: &str| surface(&format!("age: 1\npattern: {{ kind: bricks, size: [0.5, 0.25], gap: 0.03 }}\nlayers: [{MARK}{over}]"), &shrine(), &options());
        let whole = left(&make(""));
        assert!(whole > 0.95, "{whole}");
        for over in ["{ id: a, type: crack, amount: 1 }", "{ id: a, type: chip, amount: 0.8, size: 0.08 }", "{ id: a, type: growth, amount: 0.7, size: 0.5 }"] {
            let now = left(&make(&format!(", {over}")));
            assert!(now < whole - 0.05, "{over}: {now}");
        }
        // under it they do not show
        let under = surface(&format!("age: 1\nlayers: [{{ id: a, type: growth, amount: 1 }}, {MARK}]"), &shrine(), &options());
        assert!(left(&under) > 0.95);
    }

    #[test]
    fn it_is_gone_where_its_piece_is() {
        for order in ["GONE, MARK", "MARK, GONE"] {
            let layers = order
                .replace("GONE", "{ id: gone, type: missing, amount: 0.5, size: 0.5, spill: 0 }")
                .replace("MARK", MARK);
            let s = surface(&format!("age: 1\npattern: {{ kind: bricks, size: [0.3, 0.15], gap: 0.03 }}\nlayers: [{layers}]"), &shrine(), &options());
            let (mut there, mut gone) = (0, 0);
            for k in 0..400 {
                let at = s
                    .face_at(0, 1.55 + (k % 20) as f32 * 0.045, 2.05 + (k / 20) as f32 * 0.02)
                    .unwrap();
                if at.is_paved() {
                    there += 1;
                    assert!(at.amount("sign") > 0.9);
                } else {
                    gone += 1;
                    assert!(at.colour.bytes()[0].max(at.colour.bytes()[2]) < 200, "{order}");
                }
            }
            assert!(there > 40 && gone > 40, "{there} {gone}");
        }
    }

    #[test]
    fn it_may_fade() {
        let text = format!("layers: [{}]", MARK.replace("size: 1", "size: 1, with_age: [[0, 1], [1, 0.3]]"));
        let share = |age: f32| left(&surface(&text, &shrine(), &SurfaceOptions { age: Some(age), ..options() }));
        assert!(share(0.0) > 0.95 && (0.1..0.6).contains(&share(1.0)), "{}", share(1.0));
    }
}
