/// One attachment's triangles for one baked frame, in skeleton space (y up).
/// z steps back per slot in draw order, so drawing meshes in order paints them correctly.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpineMesh {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl SpineMesh {
    pub fn new(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> SpineMesh {
        SpineMesh { positions, uvs, indices }
    }
}
