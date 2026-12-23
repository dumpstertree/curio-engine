use curio_core::FieldState;

pub trait FieldOverride {
    fn apply(&mut self, field: &str, val: &str);
    fn get_state(&self) -> Vec<FieldState>;
    /// The values `apply` takes for a field that is one of a few named choices; empty for any other.
    fn options(&self, _field: &str) -> &'static [&'static str] {
        &[]
    }
}
