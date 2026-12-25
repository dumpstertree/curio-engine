#[cfg(test)]
mod tests {
    use crate::checks::{cover, file};
    use covers_core::{Cover, CoverOptions, Ground, ModelMesh, ModelVertex, Picture};

    const EACH: &str =
        "layers: [{ id: a, element: strand, density: 20, bend: 0.5, segments: 3, lit_as_ground: 0.3 }, { id: b, element: card, density: 20 }, { id: c, element: chip, density: 20, thick: 0.4, flat: 0.5 }, { id: d, element: chip, density: 20 }, { id: e, element: model, models: [m.glb], density: 5 }]";

    fn model() -> ModelMesh {
        let mut picture = Picture::new(1, 1);
        picture.set(0, 0, [200, 100, 50, 255]);
        ModelMesh {
            vertices: [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 2.0]]
                .map(|position| ModelVertex { position, uv: [0.5; 2] })
                .to_vec(),
            triangles: vec![([0, 2, 1], 0), ([0, 1, 3], 0), ([0, 3, 2], 0), ([1, 2, 3], 0)],
            pictures: vec![picture],
        }
    }

    fn with_model() -> Cover {
        let options = CoverOptions {
            models: vec![("m.glb".to_string(), model())],
            ..Default::default()
        };
        let cover = Cover::new(&file(EACH), &Ground::endless(), &options);
        assert!(cover.fixes.is_empty(), "{:?}", cover.fixes);
        cover
    }

    #[test]
    fn every_corner_is_a_number_and_every_triangle_has_its_corners() {
        let grown = with_model();
        for step in 0..grown.near_far.steps.len() {
            let mesh = grown.tile([-2, 3], step);
            assert!(!mesh.is_empty() || step + 3 > grown.near_far.steps.len());
            assert!(
                mesh.indices
                    .iter()
                    .all(|i| (*i as usize) < mesh.vertices.len())
            );
            for v in &mesh.vertices {
                assert!(
                    v.position
                        .iter()
                        .chain(&v.normal)
                        .chain(&v.root)
                        .all(|x| x.is_finite())
                );
                assert!((v.normal.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-3, "{:?}", v.normal);
                assert!(v.uv.iter().all(|x| (0.0..=1.0).contains(x)));
            }
            assert_eq!(mesh.cost().triangles, mesh.triangles());
        }
        assert!(
            grown
                .tile([-2, 3], 0)
                .layers
                .iter()
                .all(|x| x.elements > 0 && x.triangles > 0)
        );
    }

    #[test]
    fn a_root_on_any_surface_grows_the_same_thing_out_of_it() {
        let grown = with_model();
        let sprigs = grown.square([0, 0]);
        // the ground turned to stand as a wall: up is now +x
        let turn = |v: [f32; 3]| [v[1], -v[0], v[2]];
        let turned: Vec<_> = sprigs
            .iter()
            .map(|x| {
                let mut x = *x;
                x.root.place = turn(x.root.place);
                (x.root.up, x.root.normal, x.root.ahead) = (turn(x.root.up), turn(x.root.normal), turn(x.root.ahead));
                x
            })
            .collect();
        for step in [0, 5] {
            let (flat, wall) = (grown.mesh(&sprigs, [0.0; 3], step), grown.mesh(&turned, [0.0; 3], step));
            assert_eq!(flat.indices, wall.indices);
            for (a, b) in flat.vertices.iter().zip(&wall.vertices) {
                for (a, b) in [(a.position, b.position), (a.normal, b.normal), (a.root, b.root)] {
                    let a = turn(a);
                    assert!((0..3).all(|i| (a[i] - b[i]).abs() < 2e-3), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_strand_is_one_sheet_and_costs_what_its_fields_say() {
        for (segments, taper, wanted) in [(1, 1.0, 1), (2, 1.0, 3), (3, 1.0, 5), (2, 0.5, 4)] {
            for lit in [0.0, 1.0] {
                let grown = cover(&format!("layers: [{{ id: a, element: strand, density: 40, segments: {segments}, taper: {taper}, lit_as_ground: {lit} }}]"), &Ground::endless());
                let mesh = grown.tile([0, 0], 0);
                assert_eq!(mesh.triangles(), mesh.layers[0].elements * wanted);
                for t in mesh.indices.chunks(3) {
                    let p = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize].position);
                    let (a, b) = ([0, 1, 2].map(|i| p[1][i] - p[0][i]), [0, 1, 2].map(|i| p[2][i] - p[0][i]));
                    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                    let normal = mesh.vertices[t[0] as usize].normal;
                    assert!(lit > 0.0 || (0..3).map(|i| n[i] * normal[i]).sum::<f32>() > 0.0, "its front is lit from behind");
                }
                // lit as the ground is, it never goes black on one side
                assert!(lit == 0.0 || mesh.vertices.iter().all(|v| v.normal == [0.0, 1.0, 0.0]));
            }
        }
    }

    #[test]
    fn what_stands_leans_from_its_root_and_what_lies_is_still() {
        let mesh = with_model().tile([0, 0], 0);
        let of = |layer: u16| mesh.vertices.iter().filter(move |v| v.layer == layer);
        for v in of(0) {
            assert_eq!(v.lean, v.up);
            assert!((v.inner - (1.0 - v.up)).abs() < 1e-6);
            // nothing moves where it is rooted
            assert!(v.up > 0.0 || (v.lean, v.flutter) == (0.0, 0.0));
        }
        assert!(of(0).any(|v| v.lean == 1.0 && v.flutter > 0.0));
        assert!(of(2).chain(of(3)).all(|v| v.lean == 0.0));
    }

    #[test]
    fn each_layer_says_how_it_takes_light_and_wind() {
        let grown = cover(
            "layers: [{ id: a, element: strand, through: 0.8, wrap: 0.1, sheen: 0.3, inner_dark: 0.2, variation: 0.4, variation_size: 9, wind: 1.5, stiffness: 0.9, through_tint: \"ff0000\" }, { id: b, element: chip }]",
            &Ground::endless(),
        );
        let a = grown.foliage[0];
        assert_eq!([a.through, a.wrap, a.sheen, a.inner_dark, a.variation, a.variation_size, a.wind, a.stiffness, a.soft_normals], [0.8, 0.1, 0.3, 0.2, 0.4, 9.0, 1.5, 0.9, 1.0]);
        assert_eq!(a.through_tint.hex(), "ff0000");
        // stones are neither thin nor moved
        assert_eq!((grown.foliage[1].through, grown.foliage[1].wind), (0.0, 0.0));
        // far off the ground takes light as the layers do on the whole, and lies still
        let stain = grown.stain_foliage();
        assert_eq!((stain.wrap, stain.wind, stain.through), (0.05, 0.0, 0.0));
    }

    #[test]
    fn what_lies_on_the_ground_is_seen_from_above_and_not_sunk_in_it() {
        let grown = cover(
            "layers: [{ id: a, element: chip, density: 60, thick: 0.4, flat: 0.5 }, { id: b, element: chip, density: 60, tilt: 40 }, { id: c, element: card, density: 60, upright: 0 }]",
            &Ground::endless(),
        );
        let mesh = grown.tile([0, 0], 0);
        assert!(
            mesh.vertices.iter().all(|v| v.position[1] > -1e-4),
            "{:?}",
            mesh.vertices
                .iter()
                .map(|v| v.position[1])
                .fold(9.0, f32::min)
        );
        for t in mesh.indices.chunks(3) {
            let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
            if v[0].layer == 2 {
                let (a, b) = ([0, 1, 2].map(|i| v[1].position[i] - v[0].position[i]), [0, 1, 2].map(|i| v[2].position[i] - v[0].position[i]));
                assert!(a[2] * b[0] - a[0] * b[2] > 0.0, "a card lies face down");
            }
        }
    }
}
