#[cfg(test)]
mod tests {
    use crate::checks::{pile, triangles};
    use piles_core::{Built, ModelMesh, ModelVertex, Picture, PileOptions, STARTING_POINTS, build, build_alone};

    // six times the volume its triangles close in: above 0 when they face outward
    fn volume(built: &Built) -> f32 {
        triangles(built)
            .iter()
            .flatten()
            .map(|[a, b, c]| a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0]))
            .sum()
    }

    fn alone(piece: &str) -> Built {
        build_alone(&pile(&format!("scale: 1\npieces: [{piece}]\n")), 0, &PileOptions::seed(3))
    }

    #[test]
    fn a_shape_is_the_size_it_is_given_and_faces_outward() {
        for (piece, size) in [
            ("{ id: a, shape: stone, size: 0.8, tall: 0.5, wide: 0.75, rough: 0.9, cuts: 5 }", [0.8, 0.4, 0.6]),
            ("{ id: a, shape: block, size: 0.8, tall: 0.5, wide: 0.75 }", [0.8, 0.4, 0.6]),
            ("{ id: a, shape: rod, size: 0.8, tall: 0.2, wide: 0.3, flat: 0.5 }", [0.8, 0.08, 0.24]),
            ("{ id: a, shape: disc, size: 0.8, thick: 0.25, wide: 0.5 }", [0.8, 0.2, 0.4]),
        ] {
            let built = alone(piece);
            for i in 0..3 {
                assert!((built.high[i] - built.low[i] - size[i]).abs() < 0.05, "{piece}: {:?} {:?}", built.low, built.high);
            }
            let full = size[0] * size[1] * size[2] * 6.0;
            assert!(volume(&built) > full * 0.2 && volume(&built) < full * 1.01, "{piece}: {} of {full}", volume(&built));
        }
    }

    #[test]
    fn rods_bend_and_swell_and_discs_are_dished() {
        let straight = alone("{ id: a, shape: rod, size: 1 }");
        let bent = alone("{ id: a, shape: rod, size: 1, bend: 150 }");
        let knobbed = alone("{ id: a, shape: rod, size: 1, ends: 1 }");
        assert!(bent.height() > straight.height() * 2.0 && volume(&bent) > 0.0);
        assert!(knobbed.height() > straight.height() * 1.5 && volume(&knobbed) > volume(&straight));
        let dish = alone("{ id: a, shape: disc, size: 1, dish: 0.3 }");
        assert!(dish.height() > 0.35, "{}", dish.height());
        assert!(volume(&dish) > 0.0 && volume(&dish) < 0.12 * 6.0, "{}", volume(&dish));
    }

    #[test]
    fn a_part_can_be_mirrored_and_repeated() {
        let text = |more: &str| format!("{{ id: a, shape: parts, size: 1, parts: [{{ id: p, shape: block, wear: 0, at: [0, 0, 0.4], size: 0.2{more} }}] }}");
        let one = alone(&text(""));
        let many = alone(&text(", mirror: across, repeat: 3, repeat_step: [0.3, 0, 0]"));
        assert_eq!(many.levels[0].mesh.triangles(), one.levels[0].mesh.triangles() * 6);
        assert!((volume(&many) / volume(&one) - 6.0).abs() < 0.01, "a mirrored part is inside out");
        assert!(many.high[2] - many.low[2] > 0.8 && many.high[0] - many.low[0] > 0.7);
        assert!(many.levels[0].mesh.vertices.iter().all(|v| v.part == 0));
    }

    #[test]
    fn a_skull_and_a_rib_cage_are_made_of_parts() {
        let bones = pile(STARTING_POINTS[3].1);
        let skull = bones.pieces.iter().position(|x| x.id == "skulls").unwrap();
        let built = build_alone(&bones, skull, &PileOptions::default());
        let parts: std::collections::BTreeSet<u16> = built.levels[0]
            .mesh
            .vertices
            .iter()
            .map(|v| v.part)
            .collect();
        assert_eq!(parts.len(), 5);
        assert!(built.levels[0].mesh.triangles() < 600);
        let body = pile(STARTING_POINTS[4].1);
        let ribs = &body.pieces[0].parts;
        assert!(
            ribs.iter()
                .any(|x| x.id == "ribs" && x.number("repeat") == 6.0 && x.text("mirror") == "across")
        );
    }

    fn model() -> ModelMesh {
        // a wedge 2 long, off its own origin
        let points = [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0]];
        let mut picture = Picture::new(1, 1);
        picture.set(0, 0, [200, 40, 40, 255]);
        ModelMesh {
            vertices: points
                .map(|position| ModelVertex { position, uv: [0.5; 2] })
                .to_vec(),
            triangles: [[0, 2, 3], [0, 3, 1], [0, 1, 2], [1, 3, 2]]
                .map(|x| (x, 0))
                .to_vec(),
            pictures: vec![picture],
        }
    }

    #[test]
    fn an_artists_model_is_a_piece() {
        let pile = pile("scale: 1\nunder_dark: 0\nvary: 0\npieces: [{ id: a, shape: model, count: 5, size: 0.5, sink: 0, overlap: 0, models: { wedge.glb: 2, gone.glb: 1 } }]\n");
        let options = PileOptions {
            seed: 2,
            models: vec![("wedge.glb".to_string(), model())],
            ..Default::default()
        };
        let built = build(&pile, &options);
        assert_eq!(built.placed.len(), 5);
        assert!(built.fixes.iter().any(|x| x.what.contains("gone.glb")));
        // a game can put the .glb itself where the piece is
        let mesh = &built.levels[0].mesh;
        for (i, x) in built.placed.iter().enumerate() {
            assert_eq!(x.model.as_deref(), Some("wedge.glb"));
            for v in mesh.vertices.iter().filter(|v| v.piece == i as u32) {
                let near = model()
                    .vertices
                    .iter()
                    .map(|m| {
                        let p = [0, 1, 2].map(|k| x.position[k] + (0..3).map(|a| x.axes[a][k] * m.position[a]).sum::<f32>());
                        (0..3).map(|k| (p[k] - v.position[k]).abs()).sum::<f32>()
                    })
                    .fold(f32::MAX, f32::min);
                assert!(near < 1e-3, "{near}");
            }
        }
        let [r, g, ..] = built.picture.sample(mesh.vertices[0].uv);
        assert!(r > 180 && g < 60, "{r} {g}");
        // with none of them there, blocks stand in and it says so
        let without = build(&pile, &PileOptions::seed(2));
        assert!(without.placed.len() == 5 && without.fixes.len() == 2);
    }
}
