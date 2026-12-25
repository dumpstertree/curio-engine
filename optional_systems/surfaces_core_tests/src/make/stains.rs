#[cfg(test)]
mod tests {
    use crate::checks::{room, surface};
    use surfaces_core::{Colour, Picture, Place, Stain, StainSheet, SurfaceOptions};

    const BARE: &str = "base: { colours: ['808080'], grit: 0 }\nlayers: []";

    fn stained(stain: Stain) -> Place {
        Place { stains: vec![stain], ..room(8.0, 3.0) }
    }

    fn red(at: [f32; 3]) -> Stain {
        Stain {
            at,
            colour: Colour::new(1.0, 0.0, 0.0),
            reach: 1.0,
            strength: 1.0,
        }
    }

    #[test]
    fn what_stands_on_it_stains_it_round_its_foot() {
        let s = surface(BARE, &stained(red([4.0, 0.0, 0.5])), &SurfaceOptions::default());
        let red = |c: [u8; 3]| c[0] as i32 - c[1] as i32;
        assert!(red(s.floor_at([4.0, 0.5]).colour.bytes()) > 200);
        assert!(red(s.floor_at([4.5, 0.5]).colour.bytes()) > 20);
        assert_eq!(red(s.floor_at([5.6, 0.5]).colour.bytes()), 0);
        // the wall beside it too, near its foot
        assert!(red(s.face_at(0, 4.0, 0.1).unwrap().colour.bytes()) > 20);
        assert_eq!(red(s.face_at(0, 4.0, 1.5).unwrap().colour.bytes()), 0);
    }

    #[test]
    fn a_stain_is_over_what_is_gone_and_under_the_layers_above() {
        let text = "age: 1\nbase: { colours: ['808080'], grit: 0 }\npattern: { kind: tiles }\nlayers: [{ id: gone, type: missing, amount: 1 }, { id: top, type: growth, amount: 1, strength: 1, colours: ['00ff00'] }]";
        let place = stained(red([4.0, 0.0, 4.0]));
        let whole = surface(text, &place, &SurfaceOptions::default());
        assert!(whole.floor_at([4.0, 4.0]).colour.bytes()[1] > 150);
        let bare = surface(&text.replace("type: growth, amount: 1", "type: growth, amount: 0"), &place, &SurfaceOptions::default());
        assert!(bare.floor_at([4.0, 4.0]).colour.bytes()[0] > 200);
    }

    #[test]
    fn a_cover_s_own_stain_is_laid_over_the_floor() {
        let mut picture = Picture::new(4, 4);
        (0..16).for_each(|i| picture.set(i % 4, i / 4, [0, 0, 255, if i % 4 < 2 { 255 } else { 0 }]));
        let place = Place {
            stain_sheets: vec![StainSheet { picture, min: [2.0, 2.0], max: [6.0, 6.0] }],
            ..room(8.0, 3.0)
        };
        let s = surface(BARE, &place, &SurfaceOptions::default());
        assert_eq!(s.floor_at([3.0, 3.0]).colour.bytes(), [0, 0, 255]);
        for at in [[5.0, 3.0], [1.0, 3.0]] {
            assert!(s.floor_at(at).colour.bytes()[2] < 160);
        }
    }
}
