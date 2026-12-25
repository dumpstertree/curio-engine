#[cfg(test)]
mod tests {
    use crate::checks::{faces_its_normals, triangles};
    use std::sync::Arc;
    use surfaces_core::{Face, Look, ModelMesh, ModelVertex, Parts, Place, Skin, Surface, SurfaceFile, SurfaceOptions};

    const AGEING: &str = "age: 1\nlayers: [{ id: moss, type: growth, amount: 0.4, size: 0.8, follows: FOLLOWS, spread: 0.05, ragged: 0 }]";

    // a rib 0.3 m proud down the middle of a wall 4 m wide
    fn ribbed() -> Skin {
        let quad = |x0: f32, x1: f32, out: f32| [[[x0, -1.0, out], [x1, -1.0, out], [x1, 9.0, out]], [[x0, -1.0, out], [x1, 9.0, out], [x0, 9.0, out]]];
        let mut skin = Skin::default();
        for (x0, x1, out) in [(0.0, 1.5, 0.0), (1.5, 2.5, 0.3), (2.5, 4.0, 0.0)] {
            skin.triangles.extend(quad(x0, x1, out));
        }
        // the rib's side, edge on, a ledge on its top half, and a broken corner
        skin.triangles
            .push([[1.5, 0.0, 0.0], [1.5, 0.0, 0.3], [1.5, 9.0, 0.3]]);
        skin.triangles
            .push([[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]);
        skin
    }

    fn wall(skin: Skin) -> Place {
        let face = Face {
            skin: Some(Arc::new(skin)),
            ..Face::new([0.0; 3], [1.0, 0.0], 4.0, 3.0)
        };
        Place { faces: vec![face], ..Default::default() }
    }

    fn over() -> SurfaceOptions {
        SurfaceOptions { over: true, lift: 0.02, ..Default::default() }
    }

    fn ageing(follows: &str) -> SurfaceFile {
        SurfaceFile::read(&AGEING.replace("FOLLOWS", follows)).0
    }

    #[test]
    fn layers_follow_the_wall_s_own_shape_and_nothing_is_drawn_where_they_are_empty() {
        let s = Surface::new(&ageing("none"), &wall(ribbed()), &over());
        let made = s.make_all();
        faces_its_normals(&made);
        let mut proud = 0;
        for (_, t) in triangles(&made) {
            for (p, ..) in t {
                assert!((-1e-4..=4.0001).contains(&p[0]) && (-1e-4..=3.0001).contains(&p[1]));
                let off = p[2] - 0.02;
                assert!(off.abs() < 1e-4 || (off - 0.3).abs() < 1e-4, "{p:?}");
                proud += (off > 0.1) as i32;
            }
        }
        assert!(proud > 0);
        // see-through where there is none of it, and solid where there is
        let picture = &made.sheets[0].picture;
        let shown = picture.rgba.chunks(4).filter(|x| x[3] > 0).count() as f32 / (picture.rgba.len() / 4) as f32;
        assert!((0.1..0.8).contains(&shown), "{shown}");
        assert!(picture.rgba.chunks(4).all(|x| x[3] == 0 || x[3] == 255));
        // newly built there is nothing at all
        let new = Surface::new(&ageing("none"), &wall(ribbed()), &SurfaceOptions { age: Some(0.0), ..over() });
        assert_eq!(new.make_all().sheets.len(), 0);
    }

    #[test]
    fn follows_goes_by_the_mesh_s_own_pieces_and_without_them_acts_as_none() {
        let mut skin = ribbed();
        assert_eq!(Surface::new(&ageing("joints"), &wall(skin.clone()), &over()).make_all(), Surface::new(&ageing("none"), &wall(skin.clone()), &over()).make_all());
        // four stones a metre wide with a joint of 0.1 between
        for k in 0..4 {
            let x = k as f32;
            skin.pieces
                .push(vec![[x + 0.05, 0.05], [x + 0.95, 0.05], [x + 0.95, 2.95], [x + 0.05, 2.95]]);
        }
        let s = Surface::new(&ageing("joints"), &wall(skin), &over());
        let (mut near, mut far) = (0, 0);
        for k in 0..4000 {
            let at = [(k % 100) as f32 * 0.04 + 0.02, (k / 100) as f32 * 0.07 + 0.1];
            let here = s.face_at(0, at[0], at[1]).unwrap();
            if here.amount("moss") > 0.0 {
                let edge = here.piece.unwrap().edge;
                if edge > 0.12 {
                    far += 1;
                } else {
                    near += 1;
                }
            }
        }
        assert!(near > 100 && far == 0, "{near} {far}");
    }

    #[test]
    fn a_ledge_faces_up() {
        // a slope half way up the wall
        let skin = Skin {
            triangles: vec![
                [[0.0, 0.0, 0.5], [4.0, 0.0, 0.5], [4.0, 1.0, 0.5]],
                [[0.0, 0.0, 0.5], [4.0, 1.0, 0.5], [0.0, 1.0, 0.5]],
                [[0.0, 1.0, 0.5], [4.0, 1.0, 0.5], [4.0, 1.3, 0.0]],
                [[0.0, 1.0, 0.5], [4.0, 1.3, 0.0], [0.0, 1.3, 0.0]],
            ],
            pieces: vec![],
        };
        let file = SurfaceFile::read("age: 1\nlayers: [{ id: dust, type: stain, amount: 1, needs: { faces_up: [0.5, 1] } }]").0;
        let s = Surface::new(&file, &wall(skin), &over());
        assert!(s.face_at(0, 2.0, 1.15).unwrap().amount("dust") > 0.5);
        assert_eq!(s.face_at(0, 2.0, 0.5).unwrap().amount("dust"), 0.0);
        let map = Surface::new(&file, s.place(), &SurfaceOptions { shown_map: "faces_up".to_string(), ..over() });
        let made = map.make_as(&Parts { faces: vec![0], ..Default::default() }, Look::Map);
        assert!(made.sheets[0].picture.rgba.chunks(4).any(|x| x[0] > 200));
    }

    #[test]
    fn a_model_is_laid_out_from_its_left_lowest_corner() {
        let v = |x: f32, y: f32, z: f32| ModelVertex { position: [x, y, z], uv: [0.0; 2] };
        let model = ModelMesh {
            vertices: vec![v(-2.0, 1.0, 0.1), v(2.0, 1.0, 0.1), v(2.0, 4.0, 0.2)],
            triangles: vec![([0, 1, 2], 0), ([0, 1, 9], 0)],
            pictures: vec![],
        };
        let skin = Skin::from_model(&model);
        assert_eq!((skin.triangles.len(), skin.size()), (1, [4.0, 3.0]));
        assert_eq!(skin.triangles[0][0], [0.0, 0.0, 0.1]);
    }
}
