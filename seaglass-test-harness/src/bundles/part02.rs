#[derive(Debug, Clone, Copy)]
struct TextArtifactPolicy {
    file_name: &'static str,
    max_bytes: usize,
}

struct TextArtifactParts<'a> {
    file_name: &'a str,
    text: &'a str,
    max_bytes: usize,
}

impl FailureBundle {
    /// Collect all available artifacts from the running harness.
    ///
    /// Best-effort: each capture that fails is recorded in `capture_errors`
    /// so the failure bundle notes what couldn't be collected. Remaining
    /// artifacts are still preserved.
    pub async fn collect<D: crate::driver::BrowserDriver>(
        harness: &crate::harness::WebTestHarness<D>,
        steps: &[StepRecord],
        error_message: &str,
    ) -> Self {
        Self::collect_with_summary_context(
            harness,
            steps,
            error_message,
            FailureSummaryContext::default(),
        )
        .await
    }

    /// Collect all available artifacts with shell-owned summary context.
    pub async fn collect_with_summary_context<D: crate::driver::BrowserDriver>(
        harness: &crate::harness::WebTestHarness<D>,
        steps: &[StepRecord],
        error_message: &str,
        summary_context: FailureSummaryContext,
    ) -> Self {
        let mut bundle = Self {
            steps: steps.to_vec(),
            error_message: error_message.to_owned(),
            summary_context,
            ..Default::default()
        };

        // Screenshot
        match harness.driver().screenshot(harness.tab()).await {
            Ok(png) => bundle.screenshot_png = Some(png),
            Err(e) => bundle.capture_errors.push(format!("screenshot: {e}")),
        }

        // Console logs
        match harness.driver().console_logs(harness.tab()).await {
            Ok(logs) => bundle.console_logs = redact_console_logs(&logs),
            Err(e) => bundle.capture_errors.push(format!("console_logs: {e}")),
        }

        // Page text (truncated)
        match harness.driver().text(harness.tab(), None).await {
            Ok(text) => bundle.page_text = Some(redact_and_truncate(&text, MAX_PAGE_TEXT_SIZE)),
            Err(e) => bundle.capture_errors.push(format!("page_text: {e}")),
        }

        // DOM HTML snapshot (truncated)
        let dom_script = "document.documentElement.outerHTML";
        match harness.driver().exec_js(harness.tab(), dom_script).await {
            Ok(html) => bundle.dom_html = Some(redact_and_truncate(&html, MAX_DOM_SIZE)),
            Err(e) => bundle.capture_errors.push(format!("dom_html: {e}")),
        }

        // Current URL
        let url_script = "window.location.href";
        match harness.driver().exec_js(harness.tab(), url_script).await {
            Ok(url) => bundle.url = Some(redact_sensitive_text(&url)),
            Err(e) => bundle.capture_errors.push(format!("url: {e}")),
        }

        // localStorage snapshot (truncated)
        match harness
            .driver()
            .exec_js(harness.tab(), local_storage_snapshot_script())
            .await
        {
            Ok(json) => {
                bundle.local_storage_json = Some(redact_and_truncate(&json, MAX_STORAGE_SIZE));
            }
            Err(e) => bundle.capture_errors.push(format!("local_storage: {e}")),
        }

        // Read-only app-state hook response (truncated)
        match harness
            .driver()
            .exec_js(harness.tab(), crate::dom_queries::app_state_snapshot_script())
            .await
        {
            Ok(json) => {
                bundle.app_state_json = Some(redact_and_truncate(&json, MAX_STORAGE_SIZE));
            }
            Err(e) => bundle.capture_errors.push(format!("app_state: {e}")),
        }

        // Read-only app-idle hook response (truncated, optional when the hook is absent)
        match harness
            .driver()
            .exec_js(harness.tab(), crate::dom_queries::app_idle_state_script())
            .await
        {
            Ok(json) if !json.trim().is_empty() => {
                bundle.app_idle_json = Some(redact_and_truncate(&json, MAX_ENRICHMENT_SIZE));
            }
            Ok(_) => {}
            Err(e) => bundle.capture_errors.push(format!("app_idle: {e}")),
        }

        // Read-only app-readiness hook response (truncated, optional when the hook is absent)
        match harness
            .driver()
            .exec_js(harness.tab(), crate::dom_queries::app_readiness_snapshot_script())
            .await
        {
            Ok(json) if !json.trim().is_empty() => {
                bundle.app_readiness_json = Some(redact_and_truncate(&json, MAX_ENRICHMENT_SIZE));
            }
            Ok(_) => {}
            Err(e) => bundle.capture_errors.push(format!("app_readiness: {e}")),
        }

        bundle
    }

    /// Write the bundle to disk under `base_dir/<test_name>/<timestamp>/`.
    ///
    /// Returns the directory path, or an error if creating the directory fails.
    pub fn write_to_disk(
        &self,
        base_dir: &std::path::Path,
        test_name: &str,
    ) -> Result<std::path::PathBuf, std::io::Error> {
        let bundle_id = next_bundle_id();
        let dir = base_dir.join(test_name).join(bundle_id.to_string());
        std::fs::create_dir_all(&dir)?;

        let manifest = plan_failure_bundle_artifacts(self).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
        })?;
        for artifact in manifest.artifacts {
            write_best_effort(
                &dir.join(&artifact.file_name),
                artifact.contents,
                &artifact.file_name,
            );
        }

        tracing::info!(
            path = %dir.display(),
            test_name,
            bundle_id,
            "failure bundle written"
        );
        Ok(dir)
    }
}

fn next_bundle_id() -> u64 {
    NEXT_BUNDLE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn local_storage_snapshot_script() -> &'static str {
    r#"JSON.stringify(Object.fromEntries(
        Object.keys(localStorage)
            .sort()
            .map(key => [key, localStorage.getItem(key)])
    ))"#
}
