fn preflight_context_for_harness<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> crate::artifact_owner::FailurePreflightContext {
    crate::artifact_owner::FailurePreflightContext {
        app_url: harness.app_url().to_owned(),
        driver_url: harness.driver_url().to_owned(),
        ready_selector: harness.ready_selector().to_owned(),
        prerequisite_only: true,
    }
}

fn app_idle_pending_labels(error: &crate::harness::HarnessError) -> Vec<String> {
    match error {
        crate::harness::HarnessError::AppIdleTimeout { pending_labels, .. }
        | crate::harness::HarnessError::AppStateTimeout { pending_labels, .. } => pending_labels.clone(),
        _ => Vec::new(),
    }
}

fn retry_context_for_error(error: &crate::harness::HarnessError, metadata: AttemptMetadata) -> crate::artifact_owner::FailureRetryContext {
    crate::artifact_owner::FailureRetryContext {
        attempt: metadata.attempt,
        max_attempts: metadata.max_attempts,
        failure_class: format!("{:?}", crate::harness::retry_failure_class_for_error(error)),
        elapsed_ms: metadata.started.elapsed().as_millis(),
    }
}

fn selector_contexts_for_error(error: &crate::harness::HarnessError) -> Vec<crate::artifact_owner::FailureSelectorContext> {
    match error {
        crate::harness::HarnessError::ElementNotFound { selector, text } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "element_lookup".to_owned(),
            label: selector.clone(),
            expected: selector_expected_text(text),
            last_observed: None,
        }],
        crate::harness::HarnessError::TextNotFound { expected } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "page_text".to_owned(),
            label: "document".to_owned(),
            expected: format!("contains {expected}"),
            last_observed: None,
        }],
        crate::harness::HarnessError::AppIdleTimeout {
            pending_total,
            pending_labels,
            ..
        } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "app_idle".to_owned(),
            label: "idleState".to_owned(),
            expected: "is_idle=true".to_owned(),
            last_observed: Some(format!(
                "pending_total={pending_total}, pending_labels={pending_labels:?}"
            )),
        }],
        crate::harness::HarnessError::AppStateTimeout {
            condition,
            node_count,
            selected_node_id,
            pending_labels,
            ..
        } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "app_state".to_owned(),
            label: condition.clone(),
            expected: "condition true".to_owned(),
            last_observed: Some(format!(
                "node_count={node_count:?}, selected_node_id={selected_node_id:?}, pending_labels={pending_labels:?}"
            )),
        }],
        crate::harness::HarnessError::AppReadinessTimeout {
            milestone,
            last_state,
            errors,
            ..
        } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "app_readiness".to_owned(),
            label: milestone.clone(),
            expected: "state=ready".to_owned(),
            last_observed: Some(format!("last_state={last_state:?}, errors={errors:?}")),
        }],
        crate::harness::HarnessError::AppReadinessError {
            milestone,
            detail,
            errors,
        } => vec![crate::artifact_owner::FailureSelectorContext {
            source: "app_readiness".to_owned(),
            label: milestone.clone(),
            expected: "non-error readiness state".to_owned(),
            last_observed: Some(format!("detail={detail}, errors={errors:?}")),
        }],
        crate::harness::HarnessError::Timeout(timeout) => vec![crate::artifact_owner::FailureSelectorContext {
            source: "generic_wait".to_owned(),
            label: "timeout".to_owned(),
            expected: format!("completed before {timeout:?}"),
            last_observed: None,
        }],
        _ => Vec::new(),
    }
}

fn selector_expected_text(text: &str) -> String {
    if text.is_empty() {
        "selector present".to_owned()
    } else {
        format!("text={text}")
    }
}

fn storage_context_for_isolation(mode: &TestIsolationMode) -> Option<crate::artifact_owner::FailureStorageContext> {
    match mode {
        TestIsolationMode::FreshStorage => Some(crate::artifact_owner::FailureStorageContext {
            isolation_mode: "fresh_storage".to_owned(),
            seeded_keys: Vec::new(),
        }),
        TestIsolationMode::SeededStorage { entries } => Some(crate::artifact_owner::FailureStorageContext {
            isolation_mode: "seeded_storage".to_owned(),
            seeded_keys: entries.iter().map(|(key, _value)| key.clone()).collect(),
        }),
        TestIsolationMode::FreshTab | TestIsolationMode::ResetAppState => None,
    }
}

/// Apply browser-storage isolation before the app readiness wait.
async fn apply_pre_ready_isolation<D: BrowserDriver>(
    harness: &mut crate::harness::WebTestHarness<D>,
    mode: &TestIsolationMode,
) -> Result<(), crate::harness::HarnessError> {
    match mode {
        TestIsolationMode::FreshTab | TestIsolationMode::ResetAppState => {
            // Nothing extra — harness already opened a tab.
            Ok(())
        }
        TestIsolationMode::FreshStorage => {
            wait_for_storage_origin_ready(harness).await?;
            clear_browser_storage(harness).await?;
            let app_url = harness.config().app_url.clone();
            replace_app_tab_after_storage_mutation(harness, &app_url).await
        }
        TestIsolationMode::SeededStorage { entries } => {
            let app_url = seeded_storage_app_url(&harness.config().app_url);
            harness.replace_tab(&app_url).await?;
            wait_for_storage_origin_ready(harness).await?;
            clear_browser_storage(harness).await?;
            seed_local_storage(harness, entries).await?;
            replace_app_tab_after_storage_mutation(harness, &app_url).await
        }
    }
}

async fn wait_for_storage_origin_ready<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    harness
        .wait_for_selector(
            &harness.config().ready_selector,
            harness.config().wasm_init_timeout(),
        )
        .await
}

fn seeded_storage_app_url(app_url: &str) -> String {
    let localhost_origin = format!("http://{LOCALHOST_HOST}");
    let seeded_origin = format!("http://{SEEDED_STORAGE_HOST}");
    match app_url.strip_prefix(&localhost_origin) {
        Some(rest) => format!("{seeded_origin}{rest}"),
        None => app_url.to_owned(),
    }
}

async fn replace_app_tab_after_storage_mutation<D: BrowserDriver>(
    harness: &mut crate::harness::WebTestHarness<D>,
    app_url: &str,
) -> Result<(), crate::harness::HarnessError> {
    harness.replace_tab(app_url).await
}

/// Apply app-level isolation after the WASM test hooks are available.
async fn apply_post_ready_isolation<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    mode: &TestIsolationMode,
) -> Result<(), crate::harness::HarnessError> {
    match mode {
        TestIsolationMode::ResetAppState => {
            harness.reset_app_state().await?;
            harness
                .wait_for_app_idle(harness.config().wasm_init_timeout())
                .await
        }
        TestIsolationMode::FreshTab
        | TestIsolationMode::FreshStorage
        | TestIsolationMode::SeededStorage { .. } => Ok(()),
    }
}

async fn normalize_data_table_view<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    harness
        .driver()
        .exec_js(
            harness.tab(),
            &crate::dom_queries::data_table_view_activation_script(),
        )
        .await?;
    Ok(())
}

/// Clear localStorage and sessionStorage in the browser tab.
pub async fn clear_browser_storage<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    harness
        .driver()
        .exec_js(harness.tab(), crate::dom_queries::clear_browser_storage_script())
        .await?;
    Ok(())
}

/// Seed localStorage with the given key-value entries.
pub async fn seed_local_storage<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    entries: &[(String, String)],
) -> Result<(), crate::harness::HarnessError> {
    for (key, value) in entries {
        let script =
            crate::dom_queries::local_storage_set_item_script(crate::dom_queries::StorageEntry { key, value });
        harness.driver().exec_js(harness.tab(), &script).await?;
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambient_env, reason = "the imperative shell captures optional process configuration and passes validated facts into deterministic helpers"))]
/// Resolve the artifact directory, using workspace root when possible.
fn resolve_artifact_dir() -> std::path::PathBuf {
    let current_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    for ancestor in current_dir.as_path().ancestors() {
        if is_workspace_root(ancestor) {
            return ancestor.join(ARTIFACT_DIR);
        }
    }
    std::path::PathBuf::from(ARTIFACT_DIR)
}

fn is_workspace_root(directory: &std::path::Path) -> bool {
    let cargo_toml = directory.join("Cargo.toml");
    if !cargo_toml.exists() {
        return false;
    }
    match std::fs::read_to_string(cargo_toml) {
        Ok(content) => content.contains("[workspace]"),
        Err(_) => false,
    }
}
