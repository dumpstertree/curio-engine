use curio_core::Random;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A form's identity: 128 random bits, so two live forms never share one in practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FormGuid(u128);

impl FormGuid {
    pub fn new() -> FormGuid {
        FormGuid(Random::random_u128())
    }
    /// A fixed guid, for tests and data that names a form by value.
    pub const fn from_u128(value: u128) -> FormGuid {
        FormGuid(value)
    }
    pub const fn as_u128(&self) -> u128 {
        self.0
    }
}
impl Default for FormGuid {
    fn default() -> Self {
        FormGuid::new()
    }
}
impl fmt::Display for FormGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}
