//! What the tests measure on a surface, from its pictures and meshes alone.
use surfaces_core::{End, Face, Floor, Look, Made, Parts, Picture, Place, STARTING_POINTS, Surface, SurfaceFile, SurfaceOptions};

pub fn file(text: &str) -> SurfaceFile {
    let (file, fixes) = SurfaceFile::read(text);
    assert!(fixes.is_empty(), "{fixes:?}");
    file
}

pub fn starter(name: &str) -> SurfaceFile {
    file(STARTING_POINTS.iter().find(|x| x.0 == name).unwrap().1)
}

pub fn surface(text: &str, place: &Place, options: &SurfaceOptions) -> Surface {
    let surface = Surface::new(&file(text), place, options);
    assert!(surface.fixes.is_empty(), "{:?}", surface.fixes);
    surface
}

/// A square of floor from the origin.
pub fn floor(side: f32) -> Place {
    Place {
        floors: vec![Floor::new([0.0; 2], [side; 2], 0.0)],
        ..Default::default()
    }
}

/// The four walls round a square room, seen from inside, each in turn from the one along the top.
pub fn room(side: f32, height: f32) -> Place {
    let wall = |foot: [f32; 2], along: [f32; 2]| Face {
        ends: [End::Corner; 2],
        ..Face::new([foot[0], 0.0, foot[1]], along, side, height)
    };
    Place {
        floors: vec![Floor::new([0.0; 2], [side; 2], 0.0)],
        faces: vec![wall([0.0, 0.0], [1.0, 0.0]), wall([side, 0.0], [0.0, 1.0]), wall([side, side], [-1.0, 0.0]), wall([0.0, side], [0.0, -1.0])],
        ..Default::default()
    }
}

pub fn only_floor(surface: &Surface, look: Look) -> Picture {
    picture(surface.make_as(&Parts { floors: vec![0], ..Default::default() }, look))
}

pub fn only_face(surface: &Surface, face: usize, look: Look) -> Picture {
    picture(surface.make_as(&Parts { faces: vec![face], ..Default::default() }, look))
}

/// The one picture of `made`, without the texels round it.
pub fn picture(mut made: Made) -> Picture {
    assert_eq!(made.sheets.len(), 1);
    let whole = made.sheets.remove(0).picture;
    let mut out = Picture::new(whole.width - 2, whole.height - 2);
    for y in 0..out.height {
        for x in 0..out.width {
            out.set(x, y, whole.get(x + 1, y + 1));
        }
    }
    out
}

/// The mean of the first channel, from 0 to 1.
pub fn mean(picture: &Picture) -> f32 {
    let sum: u64 = picture.rgba.chunks(4).map(|x| x[0] as u64).sum();
    sum as f32 / (picture.rgba.len() / 4) as f32 / 255.0
}

/// How far apart two colours are at most in any channel.
pub fn apart(a: [u8; 4], b: [u8; 4]) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
}

/// Every triangle's corners, where it is and into its picture.
pub fn triangles(made: &Made) -> Vec<(usize, [([f32; 3], [f32; 3], [f32; 2]); 3])> {
    made.sheets
        .iter()
        .enumerate()
        .flat_map(|(i, sheet)| {
            sheet.indices.chunks(3).map(move |t| {
                (
                    i,
                    [0, 1, 2].map(|k| {
                        let v = sheet.vertices[t[k] as usize];
                        (v.position, v.normal, v.uv)
                    }),
                )
            })
        })
        .collect()
}

/// That each triangle faces the way its normals point.
pub fn faces_its_normals(made: &Made) {
    for (_, t) in triangles(made) {
        let d = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| b[i] - a[i]);
        let (u, v) = (d(t[0].0, t[1].0), d(t[0].0, t[2].0));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        for corner in t {
            let dot: f32 = (0..3).map(|i| n[i] * corner.1[i]).sum();
            assert!(dot > -1e-5, "{t:?}");
        }
    }
}
