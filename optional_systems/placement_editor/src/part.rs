/// One point, line or area of a space's shape, and the corner of it that is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Point(usize),
    Line(usize, usize),
    Area(usize, usize),
}
