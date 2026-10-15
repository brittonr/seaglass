//! Compatibility re-exports for transformation UI display decisions.
//!
//! Pure model logic lives in `seaglass-display-model`; the web module keeps
//! existing `super::model::*` call sites stable while rendering stays in web.

pub(crate) use seaglass_display_model::transformation_ui_model::{
    editor_kind, has_error, output_copy, EditorKind,
};
