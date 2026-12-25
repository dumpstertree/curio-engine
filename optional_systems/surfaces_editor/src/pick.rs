//! Finding the place on a surface under the pointer, by where the view shows its triangles.
use crate::laid_sheet::LaidSheet;
use curio_editor_api::egui::Pos2;

type P3 = [f32; 3];

// halvings of a triangle: enough for a millimetre of a wall
const DEEP: usize = 14;

// where `at` is between three corners, as a share of each; none outside
fn within(p: [Pos2; 3], at: Pos2) -> Option<[f32; 3]> {
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let area = cross(p[0], p[1], p[2]);
    if area.abs() < 1e-6 {
        return None;
    }
    let w = [cross(p[1], p[2], at), cross(p[2], p[0], at), cross(p[0], p[1], at)].map(|x| x / area);
    w.iter().all(|x| *x >= -1e-3).then_some(w)
}

/// The place nearest `eye` that is shown at `at`.
pub fn pick(sheets: &[LaidSheet], eye: P3, at: Pos2, to_screen: &dyn Fn(P3) -> Option<Pos2>) -> Option<P3> {
    let mut best: Option<(f32, P3)> = None;
    let mix = |a: P3, b: P3| [0, 1, 2].map(|i| (a[i] + b[i]) * 0.5);
    for sheet in sheets {
        for t in sheet.mesh.indices.chunks_exact(3) {
            let mut corners = [0, 1, 2].map(|i| sheet.mesh.vertices[t[i] as usize].position);
            let normal = sheet.mesh.vertices[t[0] as usize].normal;
            let faces: f32 = (0..3).map(|i| normal[i] * (eye[i] - corners[0][i])).sum();
            if faces <= 0.0 {
                continue;
            }
            let screen = |c: &[P3; 3]| -> Option<[Pos2; 3]> { Some([to_screen(c[0])?, to_screen(c[1])?, to_screen(c[2])?]) };
            // one that goes behind the camera is told by its halves
            if screen(&corners).is_some_and(|x| within(x, at).is_none()) {
                continue;
            }
            // the way across a triangle is not even in depth, so it is halved until that no longer shows
            for _ in 0..DEEP {
                let [a, b, c] = corners;
                let (ab, bc, ca) = (mix(a, b), mix(b, c), mix(c, a));
                let next = [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
                    .into_iter()
                    .find(|x| screen(x).is_some_and(|x| within(x, at).is_some()));
                match next {
                    Some(x) => corners = x,
                    None => break,
                }
            }
            let Some(w) = screen(&corners).and_then(|x| within(x, at)) else { continue };
            let p = [0, 1, 2].map(|i| (0..3).map(|k| corners[k][i] * w[k]).sum::<f32>());
            let far = (0..3).map(|i| (p[i] - eye[i]).powi(2)).sum::<f32>();
            if best.is_none_or(|x| far < x.0) {
                best = Some((far, p));
            }
        }
    }
    best.map(|x| x.1)
}
