use impulse::curio_impulse;

/// The preview sends no impulses, but the gameplay plugin needs a type for them.
#[curio_impulse]
pub enum PreviewImpulse {}
