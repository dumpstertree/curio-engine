#[cfg(test)]
mod tests {
    use crate::checks::surface;
    use covers_core::{Cover, CoverFile, CoverOptions, Ground, GroundColour};
    use placement_core::Space;
    use std::sync::Arc;
    use surfaces_core::{Colour, Place, SurfaceOptions};

    #[test]
    fn a_cover_takes_the_colour_of_its_feet_from_the_surface_it_stands_on() {
        let space = Space::new(16, 16, 0.5);
        let s = Arc::new(surface(
            "age: 1\nbase: { colours: ['6a4020', 'a07040'] }\npattern: { kind: tiles, size: [1, 1], colours: ['405080', '90a0a0'] }\nlayers: [{ id: a, type: missing, amount: 0.5, size: 2 }]",
            &Place::of_space(space.clone(), 0.0),
            &SurfaceOptions::default(),
        ));
        let ask = s.clone();
        let ground = Ground {
            colour: Some(GroundColour::new(move |at| ask.floor_at(at).colour)),
            ..Ground::new(space)
        };
        for element in ["strand", "card"] {
            // no colour of the ground is in the cover's file
            let file = CoverFile::read(&format!("layers: [{{ id: a, element: {element}, density: 12, ground_blend: 0.5, under_dark: 0, vary: 0, colours: [['00ff00', '00ff00']] }}]")).0;
            let cover = Cover::new(&file, &ground, &CoverOptions::default());
            let (mut all, mut near, mut plain) = (0, 0, 0);
            for tile in cover.tiles() {
                let mesh = cover.mesh(&cover.grow(tile), [0.0; 3], 0);
                for feet in mesh.vertices.chunks(4) {
                    let feet: Vec<_> = feet.iter().filter(|v| v.sway[0] == 0.0).collect();
                    let Some(v) = feet.first() else { continue };
                    let own = s.floor_at([v.root[0], v.root[2]]).colour;
                    // a card's is a picture, whose foot is a row of texels
                    let at = if element == "card" { [(v.uv[0] + feet[1].uv[0]) * 0.5, v.uv[1] - 0.6 / cover.picture().height as f32] } else { v.uv };
                    let c = cover.picture().sample(at);
                    let c = Colour::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
                    let far = (0..3)
                        .map(|i| (c.rgb[i] - own.rgb[i]).abs())
                        .fold(0.0, f32::max);
                    all += 1;
                    near += (far < 0.09) as i32;
                    plain += (c.rgb[1] > 0.9) as i32;
                }
            }
            assert!(all > 500 && plain == 0, "{element}: {plain} of {all}");
            assert!(near * 100 > all * if element == "card" { 70 } else { 93 }, "{element}: {near} of {all}");
        }
    }
}
