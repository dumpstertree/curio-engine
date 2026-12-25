/// Which floors, faces and columns of a `Place` to make, by their places in its lists.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parts {
    pub floors: Vec<usize>,
    pub faces: Vec<usize>,
    pub columns: Vec<usize>,
}
