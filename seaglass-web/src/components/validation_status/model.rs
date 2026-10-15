//! Compatibility imports for validation-status display decisions.
//!
//! Canonical pure request/result logic lives in
//! `seaglass-validation-viewmodel::validation_status_model`; this web module
//! keeps the component tree free to own Dioxus rendering and browser lifetimes.

pub(super) use seaglass_validation_viewmodel::validation_status_model::{
    badge, groups, keyed_row_errors, should_render_node, should_render_pipeline, total_counts,
    Counts, ErrorRecord, Node, Report,
};
