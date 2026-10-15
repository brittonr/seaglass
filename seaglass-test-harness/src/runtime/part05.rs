impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Create a harness, open a tab to the app, and return it.
    ///
    /// Does **not** wait for WASM init — call `wait_for_ready()` after.
    pub async fn new(driver: D, config: crate::config::TestConfig) -> Result<Self, HarnessError> {
        let tab = driver.create_tab(&config.app_url).await?;
        Ok(Self {
            driver,
            tab,
            config,
            teardown_called: false,
            boot_duration: std::sync::OnceLock::new(),
            timing_test_name: None,
            timing_jsonl_path: crate::timing::default_timing_jsonl_path(),
            timing_records: std::cell::RefCell::new(Vec::new()),
        })
    }

    /// Enable JSONL timing telemetry for this harness instance.
    pub fn enable_timing(&mut self, test_name: &str) {
        debug_assert!(!test_name.trim().is_empty());
        self.timing_test_name = Some(test_name.to_owned());
    }

    fn emit_timing(
        &self,
        span_kind: crate::timing::TimingSpanKind,
        operation: &str,
        target: Option<String>,
        outcome: crate::timing::TimingOutcome,
        elapsed: std::time::Duration,
    ) {
        let Some(test_name) = &self.timing_test_name else {
            return;
        };
        let record = crate::timing::TimingRecord::from_facts(crate::timing::TimingRecordFacts {
            test_name: test_name.clone(),
            span_kind,
            operation: operation.to_owned(),
            target,
            outcome,
            elapsed_ms: elapsed.as_millis(),
        });
        self.timing_records.borrow_mut().push(record.clone());
        if let Err(error) = crate::timing::append_timing_record(&self.timing_jsonl_path, &record) {
            tracing::warn!(error = %error, "failed to append harness timing record");
        }
    }

    pub(crate) fn timing_records_snapshot(&self) -> Vec<crate::timing::TimingRecord> {
        self.timing_records.borrow().clone()
    }

    pub(crate) fn app_url(&self) -> &str {
        &self.config.app_url
    }

    pub(crate) fn driver_url(&self) -> &str {
        &self.config.driver_url
    }

    pub(crate) fn ready_selector(&self) -> &str {
        &self.config.ready_selector
    }

    // ── Polling / waiting ───────────────────────────────────────

    /// Poll interval for all `wait_*` methods.
    const POLL_INTERVAL: std::time::Duration = crate::polling::DEFAULT_POLL_INTERVAL;

    /// Poll `check` every POLL_INTERVAL until it returns `true` or `timeout` elapses.
    async fn poll_until<F, Fut>(
        &self,
        timeout: std::time::Duration,
        check: F,
    ) -> Result<(), HarnessError>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        tracing::debug!(
            timeout_ms = duration_millis_u64(timeout),
            "poll_until started"
        );
        if crate::polling::poll_until(timeout, Self::POLL_INTERVAL, check).await {
            tracing::debug!("poll_until succeeded");
            Ok(())
        } else {
            tracing::debug!(
                timeout_ms = duration_millis_u64(timeout),
                "poll_until timed out"
            );
            Err(HarnessError::Timeout(timeout))
        }
    }

    /// Poll until the visible app is ready, including the asynchronous WASM
    /// state hook when using a real browser adapter. Fake drivers model their
    /// own ready state and do not install browser-global hooks.
    pub async fn wait_for_ready(&self) -> Result<(), HarnessError> {
        let start = seaglass_test_time::merge_instant();
        self.wait_for_selector(&self.config.ready_selector, self.config.wasm_init_timeout())
            .await?;
        if self.driver.requires_app_state_hook() {
            self.poll_until(self.config.wasm_init_timeout(), || async {
                self.driver
                    .exec_js(
                        &self.tab,
                        "Boolean(window.__SEAGLASS_TEST__?.appState && window.__SEAGLASS_TEST__?.resetState)",
                    )
                    .await
                    .is_ok_and(|result| result == "true")
            })
            .await?;
        }
        let elapsed = start.elapsed();
        let boot_ms = duration_millis_u64(elapsed);
        if self.boot_duration.set(elapsed).is_err() {
            tracing::debug!(boot_ms, "boot duration already recorded");
        }
        tracing::info!(boot_ms, "app ready");
        Ok(())
    }

    /// WASM boot duration from the last `wait_for_ready` call.
    /// Returns `None` if `wait_for_ready` hasn't been called yet.
    pub fn boot_duration(&self) -> Option<std::time::Duration> {
        self.boot_duration.get().copied()
    }

    /// Assert that WASM boot time is below the configured ceiling.
    /// No-op if `boot_time_ceiling_secs` is 0.
    pub fn assert_boot_time(&self) -> Result<(), HarnessError> {
        let ceiling_secs = self.config.boot_time_ceiling_secs;
        if ceiling_secs == 0 {
            return Ok(());
        }
        let ceiling = std::time::Duration::from_secs(ceiling_secs);
        match self.boot_duration() {
            Some(actual) if actual > ceiling => {
                Err(HarnessError::BootTimeCeiling { actual, ceiling })
            }
            Some(_) | None => Ok(()),
        }
    }

    /// Wait until page text contains `needle`, polling every 250ms.
    ///
    /// Returns `HarnessError::Timeout` if `timeout` elapses without a match.
    pub async fn wait_for_text(
        &self,
        needle: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let needle = needle.to_owned();
        let result = self
            .poll_until(timeout, || {
                let needle = needle.clone();
                Box::pin(async move {
                    self.driver
                        .text(&self.tab, None)
                        .await
                        .map(|text| text.contains(&needle))
                        .unwrap_or(false)
                })
            })
            .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_text",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Wait until a CSS selector matches at least one element in the DOM.
    ///
    /// Returns `HarnessError::Timeout` if `timeout` elapses without a match.
    pub async fn wait_for_selector(
        &self,
        selector: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script = crate::dom_queries::selector_exists_script(selector);
        let result = self
            .poll_until(timeout, || {
                let script = script.clone();
                Box::pin(async move {
                    self.driver
                        .exec_js(&self.tab, &script)
                        .await
                        .map(|r| r == "true")
                        .unwrap_or(false)
                })
            })
            .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_selector",
            Some(selector.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }
}
