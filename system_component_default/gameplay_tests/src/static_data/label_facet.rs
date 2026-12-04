use curio_core::FieldState;
use gameplay::{
    form::Form,
    traits::{facet_common::FacetCommon, field_override::FieldOverride},
};

// A facet with one free-text field, to see exactly what a composition field line applies.
#[derive(Clone, Default)]
pub struct LabelFacet {
    pub text: String,
    owner: Option<Form>,
}
impl FieldOverride for LabelFacet {
    fn apply(&mut self, field: &str, val: &str) {
        if field == "text" {
            self.text = val.to_string();
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("text", self.text.clone())]
    }
}
impl FacetCommon for LabelFacet {
    fn set_ownership(&mut self, owner: Form) {
        self.owner = Some(owner);
    }
    fn form(&self) -> Form {
        self.owner.clone().expect("LabelFacet has no owner")
    }
}
