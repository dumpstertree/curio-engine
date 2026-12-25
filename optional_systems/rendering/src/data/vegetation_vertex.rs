use crate::data::mesh::Vertex;

// the limits of `sway` in `wind.wgsl`: the farthest a lean turns, and how far a branch and a leaf go at the most
const LEAN_MOST: f32 = 0.6;
const BRANCH_MOST: f32 = 0.08 * 1.25;
const FLUTTER_MOST: f32 = 0.25;

/// A corner of a mesh for the vegetation shader. This is the one layout it reads: `vertex` packs it into a `Vertex`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct VegetationVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Where the plant or blade it belongs to is rooted, in the mesh's own space. It leans about this.
    pub root: [f32; 3],
    /// How far it leans with the whole, from 0 to 1. For a blade that keeps its length: how far along it is from its root.
    pub lean: f32,
    /// How far its branch swings, from 0 to 1. What touches has to have the same, and the same `phase`, or a gap opens.
    pub branch: f32,
    /// How far it trembles: metres from its leaf's foot, up to 1, times how much it does.
    pub flutter: f32,
    /// From 0 to 1, for a branch or a blade to be out of step with the next.
    pub phase: f32,
    /// How deep inside a crown, or down among grass, it is, from 0 to 1.
    pub inner: f32,
    /// Which of the material's `VegetationSettings` it takes.
    pub layer: u8,
}

impl VegetationVertex {
    pub fn vertex(&self) -> Vertex {
        let whole = |x: f32, most: f32| (x.clamp(0.0, 1.0) * most).round();
        // whole numbers up to 24 bits are exact in an f32
        let motion = whole(self.branch, 4095.0) + whole(self.flutter, 4095.0) * 4096.0;
        let marks = whole(self.phase, 255.0) + whole(self.inner, 255.0) * 256.0 + self.layer as f32 * 65536.0;
        Vertex::new(self.position, self.normal, [self.lean.clamp(0.0, 1.0), motion, marks, self.root[1]], self.uv, [self.root[0], self.root[2]])
    }

    /// What `vertex` packed, to within its rounding.
    pub fn read(vertex: &Vertex) -> VegetationVertex {
        let [lean, motion, marks, root_y] = vertex.color;
        let (motion, marks) = (motion as u32, marks as u32);
        let share = |bits: u32, most: u32| (bits & most) as f32 / most as f32;
        VegetationVertex {
            position: vertex.position,
            normal: vertex.normal,
            uv: vertex.uv0,
            root: [vertex.uv1[0], root_y, vertex.uv1[1]],
            lean,
            branch: share(motion, 4095),
            flutter: share(motion >> 12, 4095),
            phase: share(marks, 255),
            inner: share(marks >> 8, 255),
            layer: (marks >> 16) as u8,
        }
    }

    /// The farthest any wind moves it, in the mesh's own space.
    pub fn sway_reach(&self) -> f32 {
        let from_root = (0..3)
            .map(|i| (self.position[i] - self.root[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        // a place that leans is also drawn in toward its root, or let out by as much
        from_root * (self.lean * LEAN_MOST * 1.5 + self.branch * BRANCH_MOST) + self.flutter * FLUTTER_MOST
    }
}
