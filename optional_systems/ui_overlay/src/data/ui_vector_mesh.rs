use curio_core::Vector2;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::HashMap;

/// Filled polygons as triangles, plus the outline edges the pass feathers for anti-aliasing.
///
/// Every polygon edge is a constraint of one Delaunay triangulation (crossings split), so no
/// triangle straddles an edge and each one is kept or dropped by the winding at its centre.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct UiVectorMesh {
    pub points: Vec<Vector2>,
    /// indices into `points`, three per kept triangle
    pub triangles: Vec<[u32; 3]>,
    /// outline edges `[from, to, inside corner]`: the kept triangle's third corner marks the inside,
    /// and every edge runs the same way round the filled area, so they chain into loops
    pub edges: Vec<[u32; 3]>,
}

impl UiVectorMesh {
    /// The area of `polygons` under the nonzero rule, or the even-odd rule when `even_odd`.
    pub fn fill(polygons: &[Vec<Vector2>], even_odd: bool) -> UiVectorMesh {
        UiVectorMesh::combine(&[(polygons, even_odd)], |inside| inside[0])
    }

    /// Several shapes (each polygons and its fill rule) merged: `keep` gets one inside flag per
    /// shape for every triangle, so a union is `any`, an intersection `all`, and so on.
    pub fn combine(shapes: &[(&[Vec<Vector2>], bool)], keep: impl Fn(&[bool]) -> bool) -> UiVectorMesh {
        let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
        for (polygons, _) in shapes {
            for polygon in polygons.iter() {
                let handles: Vec<_> = polygon
                    .iter()
                    .filter(|p| p.x.is_finite() && p.y.is_finite())
                    .filter_map(|p| cdt.insert(Point2::new(p.x as f64, p.y as f64)).ok())
                    .collect();
                for (i, &from) in handles.iter().enumerate() {
                    let to = handles[(i + 1) % handles.len()];
                    if from != to {
                        cdt.add_constraint_and_split(from, to, |p| p);
                    }
                }
            }
        }

        let mut mesh = UiVectorMesh::default();
        let mut index_of: HashMap<usize, u32> = HashMap::new();
        let mut kept: HashMap<usize, bool> = HashMap::new();
        let mut inside = vec![false; shapes.len()];
        for face in cdt.inner_faces() {
            let center = face.center();
            for (slot, (polygons, even_odd)) in shapes.iter().enumerate() {
                let winding = winding(polygons, center.x, center.y);
                inside[slot] = if *even_odd { winding % 2 != 0 } else { winding != 0 };
            }
            let keep_face = keep(&inside);
            kept.insert(face.fix().index(), keep_face);
            if keep_face {
                let corners = face
                    .vertices()
                    .map(|v| mesh.point_index(&mut index_of, v.fix().index(), v.position()));
                mesh.triangles.push(corners);
            }
        }
        for face in cdt.inner_faces() {
            if !kept[&face.fix().index()] {
                continue;
            }
            for edge in face.adjacent_edges() {
                let outside = match edge.rev().face().as_inner() {
                    Some(other) => !kept[&other.fix().index()],
                    None => true,
                };
                if outside {
                    let [from, to] = edge.vertices();
                    let corner = edge
                        .opposite_vertex()
                        .expect("an inner face's edge has a third corner");
                    let edge = [from, to, corner].map(|v| mesh.point_index(&mut index_of, v.fix().index(), v.position()));
                    mesh.edges.push(edge);
                }
            }
        }
        mesh
    }

    /// The filled area's outline as closed polygons; filled even-odd they cover the same area.
    pub fn outlines(&self) -> Vec<Vec<Vector2>> {
        let mut next: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, edge) in self.edges.iter().enumerate() {
            next.entry(edge[0]).or_default().push(i);
        }
        let mut used = vec![false; self.edges.len()];
        let mut loops = Vec::new();
        for first in 0..self.edges.len() {
            if used[first] {
                continue;
            }
            let mut polygon = Vec::new();
            let mut at = first;
            loop {
                used[at] = true;
                polygon.push(self.points[self.edges[at][0] as usize]);
                let end = self.edges[at][1];
                match next
                    .get(&end)
                    .and_then(|list| list.iter().copied().find(|&i| !used[i]))
                {
                    Some(following) => at = following,
                    None => break,
                }
            }
            if polygon.len() >= 3 {
                loops.push(polygon);
            }
        }
        loops
    }

    fn point_index(&mut self, index_of: &mut HashMap<usize, u32>, vertex: usize, position: Point2<f64>) -> u32 {
        *index_of.entry(vertex).or_insert_with(|| {
            self.points
                .push(Vector2::new(position.x as f32, position.y as f32));
            (self.points.len() - 1) as u32
        })
    }
}

// nonzero winding number of (x, y) against every polygon, each closed by its last edge
fn winding(polygons: &[Vec<Vector2>], x: f64, y: f64) -> i32 {
    let mut total = 0;
    for polygon in polygons {
        for (i, a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            let (ax, ay, bx, by) = (a.x as f64, a.y as f64, b.x as f64, b.y as f64);
            let side = (bx - ax) * (y - ay) - (x - ax) * (by - ay);
            if ay <= y {
                if by > y && side > 0.0 {
                    total += 1;
                }
            } else if by <= y && side < 0.0 {
                total -= 1;
            }
        }
    }
    total
}
