//! Imperative shell: decode user-edited Nickel source into a Pipeline.
//!
//! The shared pipeline codec owns strict Nickel evaluation and endpoint
//! credential validation; this adapter formats errors for the web editor.

use seaglass_types::pipeline::Pipeline;
use thiserror::Error;

pub use crate::services::nickelsync::{
    apply_nickel_sync_patches, compute_minimal_line_diff, compute_nickel_source_digest,
    compute_patch_digest, format_unified_diff, map_nickel_patches_to_studio, NickelPatchProjection,
    NickelSyncError, NickelSyncPatch, PatchLineSpan,
};

/// Result of synchronizing an external `.ncl` edit into Studio pipeline state.
#[derive(Debug, Clone)]
pub struct ExternalNickelSyncOutcome {
    pub pipeline: Pipeline,
    pub patches: Vec<NickelSyncPatch>,
    pub source_digest_b3: String,
}

/// Error from applying user-edited Nickel source.
#[derive(Debug, Error)]
pub enum NickelEditError {
    /// Nickel evaluation, contract, or credential failure.
    #[error("{message}")]
    Evaluation { message: String },
}

/// Evaluate a user-edited Nickel pipeline string into a Pipeline.
///
/// Returns the deserialized Pipeline on success, or a formatted error message.
pub fn apply_nickel_source(source: &str) -> Result<Pipeline, NickelEditError> {
    seaglass_pipeline_io::interchange::nickel_to_pipeline(source).map_err(|error| {
        NickelEditError::Evaluation {
            message: error.to_string(),
        }
    })
}

/// Preview minimal line diffs for a visual pipeline edit against the current `.ncl` source.
pub fn preview_visual_edit_diff(
    current_source: &str,
    edited_pipeline: &Pipeline,
) -> Result<(String, Vec<NickelSyncPatch>), NickelEditError> {
    let next_source = seaglass_pipeline_io::pipeline_format::pipeline_to_nickel_styled(
        edited_pipeline,
    )
    .map_err(|error| NickelEditError::Evaluation {
        message: error.to_string(),
    })?;
    let patches = compute_minimal_line_diff(current_source, &next_source);
    Ok((next_source, patches))
}

/// Validate an externally edited `.ncl` document and compute minimal patches from `current_source`.
pub fn sync_external_nickel_edit(
    current_source: &str,
    external_source: &str,
) -> Result<ExternalNickelSyncOutcome, NickelEditError> {
    let pipeline = apply_nickel_source(external_source)?;
    let patches = compute_minimal_line_diff(current_source, external_source);
    let source_digest_b3 = compute_nickel_source_digest(external_source);
    Ok(ExternalNickelSyncOutcome {
        pipeline,
        patches,
        source_digest_b3,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MALFORMED_NICKEL: &str = "let x = in";
    const MISSING_IMPORT_NICKEL: &str = r#"import "missing.ncl""#;
    const VALID_PIPELINE_NICKEL: &str = r#"{
  version = "0.1.0",
  metadata = { name = "Studio Sample Pipeline", version = "0.1.0" },
  pipeline = [{ id = "node-1", name = "Select Columns" }],
}"#;
    const EXPECTED_EXAMPLE_NODE_COUNT: usize = 1;
    const EXPECTED_EXAMPLE_VERSION: &str = "0.1.0";

    #[test]
    fn apply_nickel_source_accepts_valid_pipeline_source() {
        let restored =
            apply_nickel_source(VALID_PIPELINE_NICKEL).expect("evaluate valid pipeline source");

        assert_eq!(restored.pipeline.len(), EXPECTED_EXAMPLE_NODE_COUNT);
        assert_eq!(restored.version.to_string(), EXPECTED_EXAMPLE_VERSION);
    }

    #[test]
    fn apply_nickel_source_rejects_inline_endpoint_credentials_without_exposing_them() {
        use seaglass_kernel::pipeline::config::{InputEndpoint, ProviderEndpointSpec};

        let secret = "postgres://user:password@host/db";
        let opaque_ref = "cred://warehouse/source";
        let mut pipeline = Pipeline::new();
        pipeline.io.input = InputEndpoint::Provider(
            ProviderEndpointSpec::new(seaglass_kernel::pipeline::ProviderEndpointRequest {
                provider: "plugin:warehouse".to_string(),
                endpoint: "incoming".to_string(),
                params: std::collections::BTreeMap::from([(
                    "dsn_ref".to_string(),
                    opaque_ref.to_string(),
                )]),
            })
            .expect("opaque endpoint reference"),
        );
        let safe = seaglass_pipeline_io::interchange::pipeline_to_nickel(&pipeline)
            .expect("opaque endpoint reference must export");
        let restored = apply_nickel_source(&safe).expect("opaque endpoint reference must import");
        assert_eq!(restored.io.input, pipeline.io.input);

        let hostile = safe.replace(opaque_ref, secret);
        assert_ne!(hostile, safe, "fixture must contain the opaque reference");
        let error = apply_nickel_source(&hostile)
            .expect_err("editor must reject inline endpoint credentials");
        assert!(!error.to_string().contains(secret));
    }

    #[test]
    fn apply_nickel_source_rejects_unmodeled_node_field() {
        let error = apply_nickel_source(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", legacy_field = 42 }] }"#,
        )
        .expect_err("web edit must not discard an authored field");
        assert!(error.to_string().contains("legacy_field"), "{error}");
    }

    #[test]
    fn browser_nickel_file_codec_preserves_authored_metadata_and_rejects_ignored_fields() {
        let valid = r#"{
          version = "0.1.0",
          metadata = { name = "Browser import", version = "9.8.7" },
          pipeline = [{ id = "node-a", name = "A" }],
        }"#;
        let format = seaglass_pipeline_io::pipeline_format::PipelineFormat::Nickel;
        let imported =
            seaglass_pipeline_io::pipeline_format::deserialize_pipeline(valid.as_bytes(), format)
                .expect("browser byte import should deserialize strict Nickel");
        assert_eq!(imported.metadata.name, "Browser import");
        assert_eq!(imported.metadata.version, "9.8.7");

        let bad = valid.replace("name = \"A\"", "name = \"A\", legacy_field = 1");
        let text_error =
            apply_nickel_source(&bad).expect_err("editor text must reject unknown fields");
        let bytes_error =
            seaglass_pipeline_io::pipeline_format::deserialize_pipeline(bad.as_bytes(), format)
                .expect_err("browser file bytes must reject unknown fields");
        assert!(
            text_error.to_string().contains("legacy_field"),
            "{text_error}"
        );
        assert!(
            bytes_error.to_string().contains("legacy_field"),
            "{bytes_error}"
        );
    }

    #[test]
    fn apply_nickel_source_reports_malformed_source() {
        let error =
            apply_nickel_source(MALFORMED_NICKEL).expect_err("malformed Nickel should fail");

        match error {
            NickelEditError::Evaluation { message } => {
                assert_ne!(message.len(), 0);
            }
        }
    }

    #[test]
    fn apply_nickel_source_reports_missing_import() {
        let error =
            apply_nickel_source(MISSING_IMPORT_NICKEL).expect_err("missing import should fail");

        match error {
            NickelEditError::Evaluation { message } => {
                assert!(message.contains("missing.ncl"));
            }
        }
    }

    #[test]
    fn bidirectional_visual_preview_and_external_sync_roundtrip() {
        let initial = VALID_PIPELINE_NICKEL;
        let mut edited = apply_nickel_source(initial).expect("parse initial pipeline");
        edited.metadata.name = "Updated Studio Pipeline".to_string();

        let (next_source, patches) =
            preview_visual_edit_diff(initial, &edited).expect("preview visual diff");
        assert_ne!(patches.len(), 0);

        let synced = sync_external_nickel_edit(initial, &next_source)
            .expect("sync external .ncl back to Pipeline");
        assert_eq!(synced.pipeline.metadata.name, "Updated Studio Pipeline");
        assert_eq!(synced.patches, patches);
        assert_eq!(synced.source_digest_b3.len(), 64);

        let reconstructed =
            apply_nickel_sync_patches(initial, &synced.patches).expect("apply patches cleanly");
        let reparsed = apply_nickel_source(&reconstructed).expect("reparse patched .ncl");
        assert_eq!(reparsed.metadata.name, "Updated Studio Pipeline");
    }
}
