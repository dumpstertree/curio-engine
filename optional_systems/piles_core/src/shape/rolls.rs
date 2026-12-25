use crate::PieceFile;
use design_core::rng::{Rng, hash};

/// The random choices of one piece in one pile. Each field has a stream of its own, so changing one leaves the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rolls {
    pub key: u64,
    /// Where it is, from the pile's middle (0) to its edge (1).
    pub out: f32,
    /// Every value as it is written, without chance or curve, to look at a design by itself.
    pub still: bool,
}

impl Rolls {
    pub fn rng(&self, what: &str) -> Rng {
        Rng::new(&[self.key, hash(what)])
    }

    /// The field `name` of `piece` here, within the field's range.
    pub fn value(&self, piece: &PieceFile, name: &str) -> f32 {
        let value = piece.value(name);
        if self.still {
            return value.value;
        }
        // a share of the value for angles too, so `vary: 1` is from none to twice as much
        let x = value.at(self.rng(name).signed(), false, self.out);
        piece
            .field(name)
            .map_or(x, |field| x.clamp(field.min, field.max))
    }

    pub fn chance(&self, piece: &PieceFile, name: &str) -> bool {
        !self.still && self.rng(&format!("{name}?")).unit() < self.value(piece, name)
    }

    /// The same place, for the part `id`.
    pub fn part(&self, id: &str) -> Rolls {
        Rolls { key: Rng::new(&[self.key, hash(id)]).next(), ..*self }
    }
}
