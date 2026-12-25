#[cfg(test)]
mod tests {
    use crate::checks::file;
    use placement_core::{Shape, Space, sample_spaces};

    #[test]
    fn a_space_reads_back_exactly() {
        let mut spaces: Vec<Space> = sample_spaces().into_iter().map(|x| x.1).collect();
        let mut own = Space::new(7, 5, 0.3);
        own.origin = [-1.7, 1.0 / 3.0];
        own.open[3] = false;
        own.maps
            .insert("sun: noon".into(), (0..35).map(|i| i as f32 / 34.0).collect());
        own.tag_where("12", |at| at[0] > 0.0);
        own.add_shape(
            Shape::new("odd # name")
                .point(0.1, 0.2, 0.3)
                .line(&[[0.0, 1.1], [2.0, 0.7]])
                .area(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        );
        spaces.push(own);
        for space in spaces {
            let (again, fixes) = Space::read(&space.write());
            assert!(fixes.is_empty(), "{fixes:?}");
            assert_eq!(again, space);
        }
    }

    #[test]
    fn a_broken_space_falls_back_and_says_so() {
        for (text, says) in [
            ("width: [", "not YAML"),
            ("depth: 4", "width: is missing"),
            ("width: 1000000\ndepth: 1000000", "cut to"),
            ("width: 3\ndepth: 2\nsquare: -1", "made 1"),
            ("width: 3\ndepth: 2\nopen: ['##']", "not 2 rows of 3"),
            ("width: 3\ndepth: 2\nheight: ['1 2 x']", "left out"),
            ("width: 3\ndepth: 2\nheight: ['1 NaN 3', '1 2 3']", "made 0"),
            ("width: 3\ndepth: 2\nmaps: { m: ['0 5 0', '0 0 0'] }", "from 0 to 1"),
            ("width: 3\ndepth: 2\nshapes: { s: { points: [[1]], lines: [[[0, 0]]], areas: 4 } }", "could not be read"),
            ("width: 3\ndepth: 2\ncolour: red", "no such field"),
        ] {
            let (space, fixes) = Space::read(text);
            assert!(fixes.iter().any(|x| x.to_string().contains(says)), "{text}: {fixes:?}");
            assert!(space.checked().1.is_empty());
        }
    }

    #[test]
    fn a_space_the_game_made_wrong_is_put_right() {
        let file = file("maps: [ { id: m, type: game }, { id: n, type: near, shape: s, range: 4 }, { id: h, type: slope } ]\nrules: [ { id: a, things: { a: 1 }, likes: { m: 1, n: 1, h: 0 } } ]");
        let mut space = Space::new(10, 10, 1.0);
        space.open.truncate(50);
        space.height = Some(vec![f32::NAN; 3]);
        space.maps.insert("m".into(), vec![9.0]);
        space.tags.insert("t".into(), vec![]);
        space.add_shape(
            Shape::new("s")
                .point(f32::INFINITY, 0.0, 1.0)
                .line(&[])
                .area(&[[0.0, 0.0]]),
        );
        let placed = file.place(&space, 1);
        assert_eq!(placed.fixes.len(), 5, "{:?}", placed.fixes);
        assert!(placed.items.iter().all(|x| x.position[2] < 5.0));
        for (width, depth, square) in [(0, 0, 1.0), (0, 5, 1.0), (5, 5, f32::NAN), (5, 5, 0.0)] {
            let mut space = Space::new(5, 5, 1.0);
            (space.width, space.depth, space.square) = (width, depth, square);
            file.place(&space, 1);
        }
    }
}
