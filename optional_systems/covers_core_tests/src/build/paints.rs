#[cfg(test)]
mod tests {
    use crate::checks::{cover, file};
    use covers_core::{Colour, Cover, CoverOptions, Ground, MADE_PICTURES, Picture};

    #[test]
    fn a_strand_goes_from_its_root_to_its_tip_colour() {
        let text = "ground_colour: '0000ff'\nlayers: [{ id: a, element: strand, density: 30, colours: [['800000', '00c000']], vary: 0, under_dark: 0, glow_through: 0, ground_blend: BLEND }]";
        for (blend, foot) in [("0", [0x80, 0, 0]), ("0.5", [0, 0, 0xff])] {
            let grown = cover(&text.replace("BLEND", blend), &Ground::endless());
            for v in grown.tile([0, 0], 0).vertices {
                let [r, g, b, a] = grown.picture().sample(v.uv);
                match v.sway[0] {
                    0.0 => assert_eq!([r, g, b, a], [foot[0], foot[1], foot[2], 255]),
                    1.0 => assert_eq!([r, g, b, a], [0, 0xc0, 0, 255]),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn a_game_can_tint_all_of_it() {
        let file = file("layers: [{ id: a, element: strand }, { id: b, element: card }]");
        let blue = Colour::parse("0000ff").unwrap();
        let options = CoverOptions { tint: Some((blue, 1.0)), ..Default::default() };
        let grown = Cover::new(&file, &Ground::endless(), &options);
        for v in grown.tile([0, 0], 0).vertices {
            assert_eq!(grown.picture().sample(v.uv)[..3], [0, 0, 255]);
        }
    }

    #[test]
    fn every_picture_is_cut_out_and_one_of_the_artists_can_take_its_place() {
        let share = |grown: &Cover| {
            let list: Vec<bool> = grown
                .picture()
                .rgba
                .chunks(4)
                .take(256 * 34)
                .map(|x| x[3] == 255)
                .collect();
            list.iter().filter(|x| **x).count() as f32 / (7.0 * 34.0 * 34.0)
        };
        for name in MADE_PICTURES {
            let grown = cover(&format!("layers: [{{ id: a, element: card, picture: {name} }}]"), &Ground::endless());
            assert!((0.1..0.85).contains(&share(&grown)), "{name}: {}", share(&grown));
        }
        let mut own = Picture::new(8, 8);
        (0..8).for_each(|i| own.set(i, i, [255, 0, 0, 255]));
        let options = CoverOptions {
            pictures: vec![("own.png".to_string(), own)],
            ..Default::default()
        };
        let grown = Cover::new(&file("layers: [{ id: a, element: card, picture: own.png, vary: 0, glow_through: 0, under_dark: 0 }]"), &Ground::endless(), &options);
        assert!(grown.fixes.is_empty());
        assert!(
            grown
                .picture()
                .rgba
                .chunks(4)
                .any(|x| x == [255, 0, 0, 255])
        );
    }
}
