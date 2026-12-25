/// What one layer, or all, costs to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    pub elements: usize,
    pub triangles: usize,
}

impl std::ops::AddAssign for Cost {
    fn add_assign(&mut self, other: Cost) {
        self.elements += other.elements;
        self.triangles += other.triangles;
    }
}
