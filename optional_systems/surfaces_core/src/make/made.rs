use crate::Sheet;

/// A surface as plain data, sharing as few pictures as it fits in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Made {
    pub sheets: Vec<Sheet>,
}

impl Made {
    /// How many texels its pictures have.
    pub fn texels(&self) -> usize {
        self.sheets.iter().map(|x| x.picture.rgba.len() / 4).sum()
    }

    pub fn triangles(&self) -> usize {
        self.sheets.iter().map(|x| x.indices.len() / 3).sum()
    }
}
