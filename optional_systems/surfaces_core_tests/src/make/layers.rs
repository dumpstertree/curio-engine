#[cfg(test)]
mod tests {
    use crate::checks::{floor, mean, only_face, only_floor, room, surface};
    use placement_core::{Shape, Space};
    use surfaces_core::{Look, Place, Spot, Surface, SurfaceOptions};

    fn fine() -> SurfaceOptions {
        SurfaceOptions { texels: 40.0, ..Default::default() }
    }

    #[test]
    fn a_crack_that_follows_a_piece_never_crosses_a_joint() {
        for kind in ["slabs", "tiles", "bricks", "cobbles", "planks", "plates"] {
            let s = surface(&format!("age: 1\npattern: {{ kind: {kind}, gap: 0.05, turn: 20 }}\nlayers: [{{ id: a, type: crack, amount: 1 }}]"), &floor(6.0), &fine());
            let (cracks, pieces) = (only_floor(&s, Look::Layer(0)), only_floor(&s, Look::Pieces));
            let mut seen = 0;
            for (crack, piece) in cracks.rgba.chunks(4).zip(pieces.rgba.chunks(4)) {
                if crack[0] > 0 {
                    // joints are darker than any piece
                    assert!(piece[0] > 60, "{kind}");
                    seen += 1;
                }
            }
            assert!(seen > 300, "{kind}: {seen}");
        }
        // one that follows nothing does
        let s = surface("age: 1\npattern: { kind: tiles, gap: 0.1 }\nlayers: [{ id: a, type: crack, amount: 1, follows: none }]", &floor(6.0), &fine());
        let (cracks, pieces) = (only_floor(&s, Look::Layer(0)), only_floor(&s, Look::Pieces));
        assert!(
            cracks
                .rgba
                .chunks(4)
                .zip(pieces.rgba.chunks(4))
                .any(|(a, b)| a[0] > 0 && b[0] < 60)
        );
    }

    #[test]
    fn growth_that_follows_joints_starts_from_them() {
        for kind in ["slabs", "bricks", "cobbles"] {
            let s = surface(&format!("age: 1\npattern: {{ kind: {kind}, gap: 0.06 }}\nlayers: [{{ id: a, type: growth, amount: 0.7, follows: joints, spread: 0.3, ragged: 0 }}]"), &floor(8.0), &fine());
            let growth = only_floor(&s, Look::Layer(0));
            let pieces = only_floor(&s, Look::Pieces);
            let (w, h) = (growth.width as usize, growth.height as usize);
            let is = |i: usize| growth.rgba[i * 4] > 0;
            // spread out from every joint that has some, it reaches all there is
            let mut reached: Vec<bool> = (0..w * h)
                .map(|i| is(i) && pieces.rgba[i * 4] < 60)
                .collect();
            let mut next: Vec<usize> = (0..w * h).filter(|i| reached[*i]).collect();
            assert!(next.len() > 1000, "{kind}");
            while let Some(i) = next.pop() {
                let (x, y) = (i % w, i / w);
                for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if x < w && y < h && is(y * w + x) && !reached[y * w + x] {
                        reached[y * w + x] = true;
                        next.push(y * w + x);
                    }
                }
            }
            // but for what comes in over the side of the picture
            let inner = |i: usize| (20..w - 20).contains(&(i % w)) && (20..h - 20).contains(&(i / w));
            let (all, far) = (0..w * h)
                .filter(|i| inner(*i) && is(*i))
                .fold((0, 0), |x, i| (x.0 + 1, x.1 + !reached[i] as usize));
            assert!(far * 1000 <= all, "{kind}: {far} of {all}");
        }
    }

    #[test]
    fn each_way_of_following_keeps_to_its_own() {
        for kind in ["stain", "growth", "worn", "dust", "crack"] {
            for (follows, inside, joint) in [("piece", true, false), ("joints", false, true), ("edges", true, false), ("none", true, true)] {
                let s = surface(
                    &format!("age: 1\npattern: {{ kind: tiles, size: [1.5, 1.5], gap: 0.12 }}\nlayers: [{{ id: a, type: {kind}, amount: 1, follows: {follows}, spread: 0.1, size: 0.6 }}]"),
                    &floor(6.0),
                    &fine(),
                );
                let layer = only_floor(&s, Look::Layer(0));
                let pieces = only_floor(&s, Look::Pieces);
                let has = |joints: bool| {
                    layer
                        .rgba
                        .chunks(4)
                        .zip(pieces.rgba.chunks(4))
                        .any(|(a, b)| a[0] > 0 && (b[0] < 60) == joints)
                };
                if !(inside && !joint) {
                    assert!(has(true), "{kind} {follows}");
                } else {
                    assert!(has(false) && !has(true), "{kind} {follows}");
                }
                if follows != "joints" && follows != "none" {
                    continue;
                }
                // the middle of a piece is out of reach of what follows joints
                let middle = s.floor_at([0.0; 2]).piece.unwrap().middle;
                let there = s.floor_at([middle[0], middle[2]]).amount("a");
                assert!(follows == "none" || there == 0.0, "{kind} {follows}");
            }
        }
    }

    #[test]
    fn about_as_much_shows_as_asked() {
        for kind in ["stain", "growth", "worn"] {
            for amount in [0.2, 0.5, 0.8] {
                let s = surface(&format!("age: 1\nlayers: [{{ id: a, type: {kind}, amount: {amount}, size: 0.8 }}]"), &floor(24.0), &SurfaceOptions::default());
                let much = mean(&only_floor(&s, Look::Layer(0)));
                assert!((much - amount).abs() < 0.13, "{kind}: {much} of {amount}");
            }
        }
    }

    #[test]
    fn needs_likes_and_clear_say_where() {
        let mut space = Space::new(16, 16, 0.5);
        space.add_shape(Shape::new("door").point(2.0, 2.0, 0.5));
        space
            .maps
            .insert("wet".to_string(), (0..256).map(|i| (i % 16) as f32 / 15.0).collect());
        let place = Place::of_space(space, 2.0);
        let s = surface(
            "age: 1\nlayers: [{ id: a, type: stain, amount: 1, needs: { wet: [0.5, 1] } }, { id: b, type: stain, amount: 1, clear: { door: 1 } }, { id: c, type: stain, amount: 1, likes: { wet: 1 } }]",
            &place,
            &SurfaceOptions::default(),
        );
        assert_eq!(s.floor_at([1.0, 4.0]).amount("a"), 0.0);
        assert!(s.floor_at([7.0, 4.0]).amount("a") > 0.9);
        assert_eq!(s.floor_at([2.0, 3.2]).amount("b"), 0.0);
        assert!(s.floor_at([2.0, 6.0]).amount("b") > 0.9);
        assert!(s.floor_at([7.8, 4.0]).amount("c") > s.floor_at([1.0, 4.0]).amount("c"));
        // the wall by the wet end is wet too, all the way up
        let east = place
            .faces
            .iter()
            .position(|x| x.along == [0.0, 1.0])
            .unwrap();
        let west = place
            .faces
            .iter()
            .position(|x| x.along == [0.0, -1.0])
            .unwrap();
        for up in [0.1, 1.0, 1.9] {
            assert!(s.face_at(east, 4.0, up).unwrap().amount("a") > 0.9);
            assert_eq!(s.face_at(west, 4.0, up).unwrap().amount("a"), 0.0);
        }
    }

    #[test]
    fn a_wall_knows_its_foot_top_and_corners() {
        let mut place = room(6.0, 4.0);
        place.faces[0].shade = 1.0;
        let amount = |name: &str, lo: f32| {
            let s = surface(&format!("age: 1\nlayers: [{{ id: a, type: stain, amount: 1, needs: {{ {name}: [{lo}, 1] }} }}]"), &place, &SurfaceOptions::default());
            move |face: usize, along: f32, up: f32| s.face_at(face, along, up).unwrap().amount("a") > 0.3
        };
        let (up, foot, top, corner, shade) = (amount("up", 0.5), amount("foot", 0.3), amount("top", 0.3), amount("corner", 0.3), amount("shade", 0.5));
        assert!(up(1, 3.0, 3.5) && !up(1, 3.0, 1.0));
        assert!(foot(1, 3.0, 0.2) && !foot(1, 3.0, 2.0));
        assert!(top(1, 3.0, 3.8) && !top(1, 3.0, 2.0));
        assert!(corner(1, 0.2, 2.0) && corner(1, 5.8, 2.0) && !corner(1, 3.0, 2.0));
        assert!(shade(0, 3.0, 2.0) && !shade(1, 3.0, 2.0));
        // the floor at a wall's foot is near one, and no place on it is up
        let s = surface("age: 1\nlayers: [{ id: a, type: stain, amount: 1, needs: { foot: [0.3, 1] } }, { id: b, type: stain, amount: 1, needs: { up: [0.1, 1] } }]", &place, &SurfaceOptions::default());
        assert!(s.floor_at([0.2, 3.0]).amount("a") > 0.3 && s.floor_at([3.0, 3.0]).amount("a") == 0.0);
        assert_eq!(s.floor_at([0.2, 3.0]).amount("b"), 0.0);
    }

    #[test]
    fn dust_gathers_in_corners_and_joints() {
        let s = surface("age: 1\npattern: { kind: tiles, size: [1, 1], gap: 0.08 }\nlayers: [{ id: a, type: dust, amount: 0.6, spread: 0.15 }]", &room(10.0, 1.0), &fine());
        let dust = only_floor(&s, Look::Layer(0));
        let pieces = only_floor(&s, Look::Pieces);
        let part = |of: &dyn Fn(usize) -> bool| {
            let list: Vec<u8> = (0..dust.rgba.len() / 4)
                .filter(|i| of(*i))
                .map(|i| dust.rgba[i * 4])
                .collect();
            list.iter().map(|x| *x as f32).sum::<f32>() / list.len() as f32 / 255.0
        };
        let w = dust.width as usize;
        let side = |i: usize| (i % w).min(w - 1 - i % w).min(i / w).min(w - 1 - i / w);
        let joints = part(&|i| pieces.rgba[i * 4] < 60 && side(i) > 60);
        let tops = part(&|i| pieces.rgba[i * 4] >= 60 && side(i) > 60);
        let feet = part(&|i| pieces.rgba[i * 4] >= 60 && side(i) < 10);
        assert!(joints > tops * 3.0 && feet > tops * 2.0, "{joints} {tops} {feet}");
    }

    #[test]
    fn chips_break_edges_and_not_middles() {
        let s = surface("age: 1\npattern: { kind: tiles, size: [1, 1], gap: 0.05 }\nlayers: [{ id: a, type: chip, amount: 0.6, size: 0.1 }]", &floor(6.0), &fine());
        let mut chipped = 0;
        for k in 0..14400 {
            let at = s.floor_at([(k % 120) as f32 * 0.05, (k / 120) as f32 * 0.05]);
            if at.amount("a") > 0.0 {
                chipped += 1;
                let edge = at.piece.unwrap().edge;
                assert!(edge > 0.0 && edge < 0.14, "{edge}");
                assert!(at.height < 0.0);
            }
        }
        assert!(chipped > 300, "{chipped}");
    }

    #[test]
    fn streaks_run_down_from_the_top_and_from_pieces() {
        let run = |more: &str| {
            surface(
                &format!("age: 1\npattern: {{ kind: tiles, size: [1, 1], gap: 0.05 }}\nlayers: [{{ id: a, type: run, amount: 1, length: 1.5, {more} }}]"),
                &room(8.0, 4.0),
                &SurfaceOptions::default(),
            )
        };
        let rows = |s: &Surface| -> Vec<f32> {
            let p = only_face(s, 0, Look::Layer(0));
            (0..p.height)
                .map(|y| (0..p.width).map(|x| p.get(x, y)[0] as f32).sum::<f32>() / p.width as f32)
                .collect()
        };
        let down = rows(&run("follows: none"));
        assert!(down[2] > 40.0 && down[2] > down[14] && down[26..].iter().all(|x| *x == 0.0), "{down:?}");
        // each piece has its own, thinning toward its foot
        let each = rows(&run("follows: piece"));
        assert!(each[40..].iter().any(|x| *x > 10.0));
        // a floor has no way down
        assert_eq!(mean(&only_floor(&run("follows: none"), Look::Layer(0))), 0.0);
    }

    #[test]
    fn a_plume_rises_from_its_spot_and_widens() {
        let mut place = room(6.0, 4.0);
        place.faces[2].spots.push(Spot::new("torch", 2.0, 1.5));
        let s = surface("age: 1\nlayers: [{ id: a, type: run, at: torch, rises: true, amount: 1, length: 1.6, size: 0.4 }]", &place, &SurfaceOptions::default());
        for face in [0, 1, 3] {
            assert_eq!(mean(&only_face(&s, face, Look::Layer(0))), 0.0);
        }
        let at = |along: f32, up: f32| s.face_at(2, along, up).unwrap().amount("a");
        assert!(at(2.0, 1.9) > 0.5 && at(2.0, 1.2) == 0.0 && at(2.0, 3.3) == 0.0 && at(3.2, 2.0) == 0.0);
    }
}
