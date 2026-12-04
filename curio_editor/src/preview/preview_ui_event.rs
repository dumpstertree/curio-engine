use impulse::curio_ui_event;

/// The preview opens no ui panels, but the gameplay plugin needs a type for them.
#[curio_ui_event]
pub enum PreviewUiEvent {}
