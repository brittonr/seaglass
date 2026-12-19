//! Automerge document persistence service.
//!
//! Imperative shell: saves and loads pipeline state as Automerge binary
//! via `seaglass_platform::document_storage`. Includes migration from
//! the old JSON-based `global_radio_data` key.

use seaglass_pipeline_io::binary::AutomergePipelineDocumentCodec;
use seaglass_pipeline_io::interchange::{PipelineDocumentCodec, PipelineDocumentCodecLimits};
use seaglass_platform::document_storage::{
    remove_document, retrieve_document, store_document, PROJECT_DOCUMENT_KEY,
};
use seaglass_types::pipeline::pipeline::Pipeline;

/// The old localStorage key used by JSON-based persistence.
const LEGACY_JSON_KEY: &str = "global_radio_data";

/// Browser-local preference gate for retaining full project documents.
///
/// Browser project documents can contain imported data and transformation state.
/// Defaulting this key to false keeps origin storage private until a UI shell or
/// explicit caller opts into document persistence.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY: &str = "seaglass_project_autosave_enabled";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PipelineDocumentPersistenceStatus {
    Enabled,
    Disabled,
}

impl PipelineDocumentPersistenceStatus {
    fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

fn policy_from_preference(
    is_browser: bool,
    explicit_preference: Option<bool>,
) -> PipelineDocumentPersistenceStatus {
    if !is_browser {
        return PipelineDocumentPersistenceStatus::Enabled;
    }

    if explicit_preference.unwrap_or(false) {
        PipelineDocumentPersistenceStatus::Enabled
    } else {
        PipelineDocumentPersistenceStatus::Disabled
    }
}

/// Report whether full project document persistence is currently enabled.
///
/// Native shells keep the historic explicit filesystem persistence behavior.
/// Browser/WASM shells default to disabled until the preference key is set to
/// true, preventing implicit retention of Automerge project bytes in origin
/// localStorage.
pub fn pipeline_document_persistence_status() -> PipelineDocumentPersistenceStatus {
    #[cfg(target_arch = "wasm32")]
    {
        let preference =
            crate::services::storage::get::<bool>(BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY);
        policy_from_preference(true, preference)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        policy_from_preference(false, None)
    }
}

/// Explicitly enable or disable browser project autosave.
///
/// Disabling also clears already-retained project bytes so the disabled state is
/// private by construction. Native callers keep filesystem behavior and ignore
/// this browser-only preference.
#[allow(dead_code)]
pub fn set_browser_project_autosave_enabled(_enabled: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        let enabled = _enabled;
        if let Err(error) =
            crate::services::storage::storage::set(BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY, &enabled)
        {
            tracing::warn!("Failed to update browser autosave preference: {error}");
        }

        if !enabled {
            clear_pipeline_document_persistence();
        }
    }
}

/// Clear retained project document content and legacy project persistence keys.
#[allow(dead_code)]
pub fn clear_pipeline_document_persistence() {
    remove_pipeline_document();
    if let Err(e) = crate::services::storage::remove(LEGACY_JSON_KEY) {
        tracing::warn!("Failed to remove legacy key '{LEGACY_JSON_KEY}': {e}");
    }
}

/// Save the current pipeline state as an Automerge document.
///
/// Encodes the pipeline through the project document codec and stores the
/// resulting bytes via platform document_storage.
///
/// Returns true only when a validated document was stored.
pub fn save_pipeline_document(pipeline: &Pipeline) -> bool {
    debug_assert!(!PROJECT_DOCUMENT_KEY.is_empty());
    debug_assert!(!LEGACY_JSON_KEY.is_empty());

    if !pipeline_document_persistence_status().is_enabled() {
        tracing::debug!(
            "Skipping pipeline document save because project autosave persistence is disabled"
        );
        return false;
    }

    let bytes = match AutomergePipelineDocumentCodec.encode(pipeline) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!("Failed to create pipeline document: {e}");
            return false;
        }
    };

    if let Err(e) = store_document(PROJECT_DOCUMENT_KEY, &bytes) {
        tracing::error!("Failed to save pipeline document: {e}");
        false
    } else {
        tracing::debug!(
            "Pipeline saved as Automerge document ({} bytes)",
            bytes.len()
        );
        true
    }
}

/// Load the pipeline state from Automerge binary storage.
///
/// Falls back to legacy JSON migration if no Automerge document exists.
/// Returns None if neither format is found.
pub fn load_pipeline_document() -> Option<Pipeline> {
    if !pipeline_document_persistence_status().is_enabled() {
        tracing::debug!(
            "Skipping pipeline document load because project autosave persistence is disabled"
        );
        return None;
    }

    debug_assert!(!PROJECT_DOCUMENT_KEY.is_empty());
    debug_assert_ne!(PROJECT_DOCUMENT_KEY, LEGACY_JSON_KEY);

    // Try Automerge binary first
    match retrieve_document(PROJECT_DOCUMENT_KEY) {
        Ok(Some(bytes)) => match AutomergePipelineDocumentCodec
            .decode(&bytes, PipelineDocumentCodecLimits::standard())
        {
            Ok(pipeline) => {
                tracing::debug!(
                    "Loaded pipeline from Automerge document ({} nodes)",
                    pipeline.pipeline.len()
                );
                return Some(pipeline);
            }
            Err(e) => {
                tracing::error!("Failed to load Automerge document: {e}");
                // Fall through to legacy migration
            }
        },
        Ok(None) => {
            tracing::debug!("No Automerge document found, checking for legacy JSON");
        }
        Err(e) => {
            tracing::error!("Failed to retrieve document: {e}");
        }
    }

    // Try legacy JSON migration
    migrate_legacy_json()
}

/// Migrate from old JSON-based persistence to Automerge binary.
///
/// Reads the pipeline from the legacy `global_radio_data` key, saves it
/// as an Automerge document, and removes the old key.
fn migrate_legacy_json() -> Option<Pipeline> {
    let pipeline: Pipeline = crate::services::storage::get(LEGACY_JSON_KEY)?;

    tracing::info!(
        "Migrating legacy JSON pipeline ({} nodes) to Automerge format",
        pipeline.pipeline.len()
    );

    // The guarded document codec rejects credentials and invalid graphs.
    // Do not return an unvalidated legacy pipeline or discard the original
    // key if encoding or storing the replacement failed.
    if !save_pipeline_document(&pipeline) {
        return None;
    }

    // Remove old JSON key
    if let Err(e) = crate::services::storage::remove(LEGACY_JSON_KEY) {
        tracing::warn!("Failed to remove legacy key '{LEGACY_JSON_KEY}': {e}");
    }

    Some(pipeline)
}

/// Remove the stored pipeline document (for reset/clear operations).
#[allow(dead_code)]
pub fn remove_pipeline_document() {
    if let Err(e) = remove_document(PROJECT_DOCUMENT_KEY) {
        tracing::error!("Failed to remove pipeline document: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{policy_from_preference, PipelineDocumentPersistenceStatus};

    #[test]
    fn browser_project_autosave_defaults_to_disabled() {
        assert_eq!(
            policy_from_preference(true, None),
            PipelineDocumentPersistenceStatus::Disabled
        );
    }

    #[test]
    fn browser_project_autosave_requires_explicit_enablement() {
        assert_eq!(
            policy_from_preference(true, Some(true)),
            PipelineDocumentPersistenceStatus::Enabled
        );
        assert_eq!(
            policy_from_preference(true, Some(false)),
            PipelineDocumentPersistenceStatus::Disabled
        );
    }

    #[test]
    fn native_document_persistence_stays_enabled() {
        assert_eq!(
            policy_from_preference(false, None),
            PipelineDocumentPersistenceStatus::Enabled
        );
        assert_eq!(
            policy_from_preference(false, Some(false)),
            PipelineDocumentPersistenceStatus::Enabled
        );
    }

    #[test]
    fn legacy_json_with_inline_endpoint_credentials_is_rejected_before_save() {
        let error = serde_json::from_str::<super::Pipeline>(
            r#"{"version":"0.1.0","io":{"source_endpoint":{"provider":"plugin:warehouse","endpoint":"incoming","params":{"dsn_ref":"postgres://user:password@host/db"}}},"pipeline":[]}"#,
        )
        .expect_err("inline endpoint credentials must be rejected before any save");

        assert!(
            error.to_string().contains("inline credential material"),
            "rejection should name the credential rule: {error}"
        );
    }

}
