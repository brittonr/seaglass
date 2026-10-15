#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "the orchestration shell keeps ordered cleanup and evidence steps visible while focused tests cover each failure handoff"))]
/// Plan failure-bundle artifacts without touching the browser or filesystem.
pub fn plan_failure_bundle_artifacts(
    bundle: &FailureBundle,
) -> Result<FailureArtifactManifest, FailureArtifactManifestError> {
    let mut artifacts = Vec::new();

    if let Some(png) = &bundle.screenshot_png {
        push_bytes_artifact(&mut artifacts, SCREENSHOT_ARTIFACT_NAME, png.clone())?;
    }

    if !bundle.console_logs.is_empty() {
        let entries: Vec<serde_json::Value> = bundle
            .console_logs
            .iter()
            .map(|entry| {
                serde_json::json!({
                    "level": format!("{:?}", entry.level),
                    "text": redact_sensitive_text(&entry.text),
                })
            })
            .collect();
        let json = serde_json::to_vec_pretty(&entries).map_err(|error| {
            FailureArtifactManifestError::SerializationFailed {
                artifact: CONSOLE_ARTIFACT_NAME.to_owned(),
                message: error.to_string(),
            }
        })?;
        push_bytes_artifact(&mut artifacts, CONSOLE_ARTIFACT_NAME, json)?;
    }

    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: PAGE_TEXT_ARTIFACT_NAME,
            max_bytes: MAX_PAGE_TEXT_SIZE,
        },
        bundle.page_text.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: DOM_ARTIFACT_NAME,
            max_bytes: MAX_DOM_SIZE,
        },
        bundle.dom_html.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: URL_ARTIFACT_NAME,
            max_bytes: MAX_PAGE_TEXT_SIZE,
        },
        bundle.url.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: LOCAL_STORAGE_ARTIFACT_NAME,
            max_bytes: MAX_STORAGE_SIZE,
        },
        bundle.local_storage_json.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: APP_STATE_ARTIFACT_NAME,
            max_bytes: MAX_STORAGE_SIZE,
        },
        bundle.app_state_json.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: APP_IDLE_ARTIFACT_NAME,
            max_bytes: MAX_ENRICHMENT_SIZE,
        },
        bundle.app_idle_json.as_deref(),
    )?;
    push_optional_text_artifact(
        &mut artifacts,
        TextArtifactPolicy {
            file_name: APP_READINESS_ARTIFACT_NAME,
            max_bytes: MAX_ENRICHMENT_SIZE,
        },
        bundle.app_readiness_json.as_deref(),
    )?;
    push_enrichment_artifacts(&mut artifacts, bundle)?;

    let steps_output = serde_json::json!({
        "error": redact_sensitive_text(&bundle.error_message),
        "steps": bundle.steps,
        "capture_errors": bundle.capture_errors.iter().map(|error| redact_sensitive_text(error)).collect::<Vec<_>>(),
    });
    let steps_json = serde_json::to_vec_pretty(&steps_output).map_err(|error| {
        FailureArtifactManifestError::SerializationFailed {
            artifact: STEPS_ARTIFACT_NAME.to_owned(),
            message: error.to_string(),
        }
    })?;
    push_bytes_artifact(&mut artifacts, STEPS_ARTIFACT_NAME, steps_json)?;

    let summary_artifact = {
        let artifact_file_names = artifacts
            .iter()
            .map(|artifact| artifact.file_name.as_str())
            .collect();
        plan_failure_summary_artifact(failure_summary_facts(bundle, artifact_file_names))?
    };
    artifacts.push(summary_artifact);

    Ok(FailureArtifactManifest { artifacts })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn push_enrichment_artifacts(
    artifacts: &mut Vec<PlannedFailureArtifact>,
    bundle: &FailureBundle,
) -> Result<(), FailureArtifactManifestError> {
    if !bundle.summary_context.timing_records.is_empty() {
        push_redacted_json_artifact(
            artifacts,
            TIMING_ARTIFACT_NAME,
            &bundle.summary_context.timing_records,
        )?;
    }
    if let Some(retry_context) = &bundle.summary_context.retry_context {
        push_redacted_json_artifact(artifacts, RETRY_ARTIFACT_NAME, retry_context)?;
    }
    if !bundle.summary_context.selector_contexts.is_empty() {
        push_redacted_json_artifact(
            artifacts,
            SELECTOR_CONTEXT_ARTIFACT_NAME,
            &bundle.summary_context.selector_contexts,
        )?;
    }
    if let Some(storage_context) = &bundle.summary_context.storage_context {
        let storage_diff =
            storage_diff_payload(storage_context, bundle.local_storage_json.as_deref());
        push_redacted_json_artifact(artifacts, STORAGE_DIFF_ARTIFACT_NAME, &storage_diff)?;
    }
    if let Some(preflight_context) = &bundle.summary_context.preflight_context {
        push_redacted_json_artifact(
            artifacts,
            PREFLIGHT_CONTEXT_ARTIFACT_NAME,
            preflight_context,
        )?;
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn push_redacted_json_artifact<T: serde::Serialize>(
    artifacts: &mut Vec<PlannedFailureArtifact>,
    file_name: &'static str,
    value: &T,
) -> Result<(), FailureArtifactManifestError> {
    let json_value = serde_json::to_value(value).map_err(|error| {
        FailureArtifactManifestError::SerializationFailed {
            artifact: file_name.to_owned(),
            message: error.to_string(),
        }
    })?;
    let redacted = redact_json_value(json_value);
    let json = serde_json::to_string_pretty(&redacted).map_err(|error| {
        FailureArtifactManifestError::SerializationFailed {
            artifact: file_name.to_owned(),
            message: error.to_string(),
        }
    })?;
    push_bytes_artifact(
        artifacts,
        file_name,
        truncate_string(&json, MAX_ENRICHMENT_SIZE).into_bytes(),
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn redact_json_value(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(redact_sensitive_text(&text)),
        serde_json::Value::Array(values) => {
            serde_json::Value::Array(values.into_iter().map(redact_json_value).collect())
        }
        serde_json::Value::Object(values) => serde_json::Value::Object(
            values
                .into_iter()
                .map(|(key, value)| (redact_sensitive_text(&key), redact_json_value(value)))
                .collect(),
        ),
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct StorageDiffPayload {
    isolation_mode: String,
    seeded_keys: Vec<String>,
    current_keys: Vec<String>,
    missing_seeded_keys: Vec<String>,
    unexpected_current_keys: Vec<String>,
    capture_errors: Vec<String>,
}

fn storage_diff_payload(
    context: &FailureStorageContext,
    current_storage_json: Option<&str>,
) -> StorageDiffPayload {
    let seeded_keys = redacted_sorted_values(context.seeded_keys.iter().map(String::as_str));
    let (current_keys, capture_errors) = current_storage_keys(current_storage_json);
    StorageDiffPayload {
        isolation_mode: redact_sensitive_text(&context.isolation_mode),
        missing_seeded_keys: sorted_difference(&seeded_keys, &current_keys),
        unexpected_current_keys: sorted_difference(&current_keys, &seeded_keys),
        seeded_keys,
        current_keys,
        capture_errors,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn current_storage_keys(current_storage_json: Option<&str>) -> (Vec<String>, Vec<String>) {
    let Some(text) = current_storage_json else {
        return (
            Vec::new(),
            vec!["current localStorage artifact unavailable".to_owned()],
        );
    };
    if text.trim().is_empty() {
        return (
            Vec::new(),
            vec!["current localStorage artifact empty".to_owned()],
        );
    }

    let value = match serde_json::from_str::<serde_json::Value>(text) {
        Ok(value) => value,
        Err(error) => {
            return (
                Vec::new(),
                vec![format!("current localStorage JSON malformed: {error}")],
            );
        }
    };
    match value.as_object() {
        Some(object) => (
            redacted_sorted_values(object.keys().map(String::as_str)),
            Vec::new(),
        ),
        None => (
            Vec::new(),
            vec!["current localStorage JSON was not an object".to_owned()],
        ),
    }
}
