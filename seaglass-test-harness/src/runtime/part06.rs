impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Wait until page text no longer contains `needle`, polling every 250ms.
    ///
    /// Returns `HarnessError::Timeout` if `timeout` elapses while `needle`
    /// is still present in the page text.
    pub async fn wait_for_text_absent(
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
                        .map(|text| !text.contains(&needle))
                        .unwrap_or(false)
                })
            })
            .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_text_absent",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Wait until no elements match the CSS selector, polling every 250ms.
    ///
    /// Returns `HarnessError::Timeout` if `timeout` elapses while the
    /// selector still matches at least one element.
    pub async fn wait_for_selector_absent(
        &self,
        selector: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script = crate::dom_queries::selector_absent_script(selector);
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
            "wait_for_selector_absent",
            Some(selector.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Wait until page text does NOT contain any panic indicators.
    ///
    /// Returns `HarnessError::Timeout` if `timeout` elapses while panics
    /// are still present (or text can't be read).
    pub async fn wait_for_no_panic(&self, timeout: std::time::Duration) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = self
            .poll_until(timeout, || {
                Box::pin(async move {
                    self.driver
                        .text(&self.tab, None)
                        .await
                        .map(|text| crate::assertions::find_panic_indicator(&text).is_none())
                        .unwrap_or(false)
                })
            })
            .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_no_panic",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    // ── Deterministic waiting primitives ─────────────────────────

    /// Wait until an element with `data-testid` exists in the DOM.
    pub async fn wait_for_test_id(
        &self,
        test_id: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script = crate::dom_queries::test_id_exists_script(test_id);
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
            "wait_for_test_id",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Wait until the text content of an element with `data-testid` contains `needle`.
    pub async fn wait_for_text_in_test_id(
        &self,
        test_id: &str,
        needle: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script =
            crate::dom_queries::test_id_text_contains_script(crate::dom_queries::TestIdText { test_id, needle });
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
            "wait_for_text_in_test_id",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Wait until a specific attribute on a test-id element has the expected value.
    pub async fn wait_for_attribute(
        &self,
        test_id: &str,
        attr: &str,
        expected: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script =
            crate::dom_queries::test_id_attribute_equals_script(crate::dom_queries::TestIdAttributeExpectation {
                test_id,
                attr,
                expected,
            });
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
            "wait_for_attribute",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    }
