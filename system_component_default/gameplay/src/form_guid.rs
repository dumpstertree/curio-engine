use curio_core::Random;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::fmt;

/// A form's identity: 128 random bits, so two live forms never share one in practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
// Text formats get the 32 hex digit string: serde_json::Value cannot hold a number above u64::MAX.
impl Serialize for FormGuid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() { serializer.collect_str(self) } else { serializer.serialize_u128(self.0) }
    }
}
impl<'de> Deserialize<'de> for FormGuid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if deserializer.is_human_readable() {
            let text = String::deserialize(deserializer)?;
            u128::from_str_radix(&text, 16)
                .map(FormGuid)
                .map_err(|_| de::Error::custom(format!("invalid form guid '{}': expected 32 hex digits", text)))
        } else {
            u128::deserialize(deserializer).map(FormGuid)
        }
    }
}
