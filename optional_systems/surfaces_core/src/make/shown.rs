/// The texels of a patch and of those round it, to ask whether anything of them shows.
pub struct Shown<'a> {
    pub size: [u32; 2],
    pub texels: &'a [u8],
}

impl Shown<'_> {
    /// Whether any texel from `lo` to `hi` shows, or one past them that filtering may reach.
    pub fn any(&self, lo: [f32; 2], hi: [f32; 2]) -> bool {
        let range = |i: usize| {
            let from = (lo[i].floor() - 1.0).max(0.0) as usize;
            let to = (hi[i].ceil() + 1.0).max(0.0) as usize;
            from..to.min(self.size[i] as usize)
        };
        range(1).any(|y| range(0).any(|x| self.texels[(y * self.size[0] as usize + x) * 4 + 3] > 0))
    }
}
