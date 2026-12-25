/// A rectangle of texels of one sheet, that has a place of its own in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patch {
    pub chart: usize,
    /// Its first texel along and down the sheet, and the one past its last.
    pub from: [i32; 2],
    pub to: [i32; 2],
}

impl Patch {
    pub fn size(&self) -> [u32; 2] {
        [0, 1].map(|i| (self.to[i] - self.from[i]).max(0) as u32)
    }
}
