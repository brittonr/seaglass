impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Sleep for a duration.
    ///
    /// **Deprecated**: prefer `wait_for_text`, `wait_for_selector`, or
    /// `wait_for_no_panic` which poll for conditions instead of sleeping
    /// for a fixed duration.
    #[deprecated(note = "use wait_for_text, wait_for_selector, or wait_for_no_panic instead")]
    pub async fn settle(&self, duration: std::time::Duration) {
        tokio::time::sleep(duration).await;
    }

    /// Access the underlying driver for one-off operations.
    pub fn driver(&self) -> &D {
        &self.driver
    }

    /// Access the tab ID.
    pub fn tab(&self) -> &crate::driver::TabId {
        &self.tab
    }

    /// Replace the managed tab with a fresh tab at `url`.
    pub async fn replace_tab(&mut self, url: &str) -> Result<(), HarnessError> {
        let new_tab = self.driver.create_tab(url).await?;
        let old_tab = std::mem::replace(&mut self.tab, new_tab);
        self.driver.close_tab(&old_tab).await?;
        Ok(())
    }

    /// Access the config.
    pub fn config(&self) -> &crate::config::TestConfig {
        &self.config
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Parse JSON coordinates from a JS result and click at that position.
    async fn parse_coords_and_click(
        &self,
        result: &str,
        selector: &str,
        text: &str,
    ) -> Result<(), HarnessError> {
        let Some((x, y)) = parse_optional_click_target(result)? else {
            self.capture_failure_screenshot("element_not_found").await;
            return Err(HarnessError::ElementNotFound {
                selector: selector.to_owned(),
                text: text.to_owned(),
            });
        };

        self.driver.click(&self.tab, x, y).await?;
        Ok(())
    }
}



/// Run a named test function with retries. Creates a fresh harness per attempt.
///
/// Each retry gets a new tab and waits for app ready, avoiding state
/// pollution from the failed attempt. Only the final error is returned.
///
/// `retry_count` is clamped to 3 maximum.
pub async fn run_named_with_retry<D, F, Fut>(
    test_name: &str,
    driver_factory: impl Fn() -> D,
    config: &crate::config::TestConfig,
    test_fn: F,
) -> Result<(), HarnessError>
where
    D: crate::driver::BrowserDriver,
    F: Fn(WebTestHarness<D>) -> Fut,
    Fut: std::future::Future<Output = Result<(), HarnessError>>,
{
    debug_assert!(!test_name.trim().is_empty());
    debug_assert!(!config.app_url.trim().is_empty());
    debug_assert!(!config.ready_selector.trim().is_empty());

    let max_retries = config.retry_count.min(MAX_RETRY_COUNT);
    let total_attempts = max_retries.saturating_add(1);
    let mut retry_attempts = Vec::with_capacity(MAX_RETRY_ATTEMPT_COUNT);

    for attempt in 1..=total_attempts {
        let attempt_started = seaglass_test_time::merge_instant();
        let driver = driver_factory();
        let harness = match WebTestHarness::new(driver, config.clone()).await {
            Ok(harness) => harness,
            Err(error) => {
                retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                    attempt,
                    retry_failure_class_for_error(&error),
                    attempt_started.elapsed().as_millis(),
                ));
                emit_retry_evidence(test_name, total_attempts, &retry_attempts);
                return Err(error);
            }
        };
        if let Err(error) = harness.wait_for_ready().await {
            retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                attempt,
                retry_failure_class_for_error(&error),
                attempt_started.elapsed().as_millis(),
            ));
            emit_retry_evidence(test_name, total_attempts, &retry_attempts);
            return Err(error);
        }

        match test_fn(harness).await {
            Ok(()) => {
                retry_attempts.push(crate::retry::RetryAttemptFact::success(
                    attempt,
                    attempt_started.elapsed().as_millis(),
                ));
                emit_retry_evidence(test_name, total_attempts, &retry_attempts);
                return Ok(());
            }
            Err(error) if attempt < total_attempts => {
                retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                    attempt,
                    retry_failure_class_for_error(&error),
                    attempt_started.elapsed().as_millis(),
                ));
                tracing::warn!(
                    attempt,
                    max_attempts = total_attempts,
                    error = %error,
                    "test failed, retrying"
                );
            }
            Err(error) => {
                retry_attempts.push(crate::retry::RetryAttemptFact::failure(
                    attempt,
                    retry_failure_class_for_error(&error),
                    attempt_started.elapsed().as_millis(),
                ));
                emit_retry_evidence(test_name, total_attempts, &retry_attempts);
                return Err(error);
            }
        }
    }
    unreachable!()
}

/// Run a test function with retries. Creates a fresh harness per attempt.
///
/// Compatibility wrapper for legacy callers that do not pass a test name.
pub async fn run_with_retry<D, F, Fut>(
    driver_factory: impl Fn() -> D,
    config: &crate::config::TestConfig,
    test_fn: F,
) -> Result<(), HarnessError>
where
    D: crate::driver::BrowserDriver,
    F: Fn(WebTestHarness<D>) -> Fut,
    Fut: std::future::Future<Output = Result<(), HarnessError>>,
{
    run_named_with_retry(DEFAULT_RETRY_TEST_NAME, driver_factory, config, test_fn).await
}

impl<D: crate::driver::BrowserDriver> Drop for WebTestHarness<D> {
    fn drop(&mut self) {
        if !self.teardown_called {
            tracing::warn!(tab_id = %self.tab.0, "WebTestHarness dropped without teardown() — tab may leak");
        }
    }
}

#[cfg(test)]
mod tests;
