//! Pipeline import/export between Automerge and Rust structs.
//!
//! Functional core: pure conversion functions. No I/O — callers handle
//! reading/writing files.

/// Import a Pipeline struct into an Automerge document.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub fn import_pipeline(
    pipeline: seaglass_types::pipeline::pipeline::Pipeline,
) -> Result<super::document::PipelineDocument, crate::common::error::DocumentError> {
    super::document::PipelineDocument::try_from_pipeline(&pipeline)
}

/// Export the pipeline from an Automerge document as a Pipeline struct.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub fn export_pipeline(
    doc: &mut super::document::PipelineDocument,
) -> Result<seaglass_types::pipeline::pipeline::Pipeline, crate::common::error::DocumentError> {
    doc.materialize_fresh()
}
