//! Materialized read-only snapshot of a ProjectDocument.

/// Combined materialized snapshot of pipeline + editor graph.
///
/// Produced by `ProjectDocument::materialize()`. Both fields are
/// consistent — they were materialized from the same Automerge document
/// at the same heads.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub struct ProjectSnapshot {
    pub pipeline: seaglass_types::pipeline::pipeline::Pipeline,
    pub editor_graph: seaglass_types::pipeline::editor_graph::EditorGraph,
}
