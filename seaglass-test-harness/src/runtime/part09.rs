#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::type_accumulation, reason = "the public harness shell is split into bounded physical capability fragments while retaining one compatibility type"))]
impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Wait for data-table readiness, then assert the visible table element exists.
    pub async fn wait_for_table_rendered_with_visible_backstop(
        &self,
        timeout: std::time::Duration,
    ) -> Result<AppReadinessSnapshot, HarnessError> {
        let snapshot = self
            .wait_for_readiness_milestone(AppReadinessMilestoneName::DataTableRender, timeout)
            .await?;
        self.wait_for_test_id(DATA_TABLE_TEST_ID, timeout).await?;
        Ok(snapshot)
    }

    // ── Element interaction ─────────────────────────────────────

    /// Extract all visible text from the page.
    pub async fn page_text(&self) -> Result<String, HarnessError> {
        Ok(self.driver.text(&self.tab, None).await?)
    }

    /// Probe localStorage/sessionStorage capability with a namespaced key.
    pub async fn probe_storage_capability(&self) -> Result<(), HarnessError> {
        let key_json = serde_json::to_string(PREFLIGHT_STORAGE_PROBE_KEY).map_err(|error| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "storage probe key encoding failed: {error}"
            )))
        })?;
        let value_json = serde_json::to_string(PREFLIGHT_STORAGE_PROBE_VALUE).map_err(|error| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "storage probe value encoding failed: {error}"
            )))
        })?;
        let script = format!(
            r#"(() => {{
                const key = {key_json};
                const value = {value_json};
                try {{
                    window.localStorage.setItem(key, value);
                    const observed = window.localStorage.getItem(key);
                    window.localStorage.removeItem(key);
                    window.sessionStorage.setItem(key, value);
                    window.sessionStorage.removeItem(key);
                    return observed === value ? 'ok' : 'mismatch';
                }} catch (error) {{
                    return 'storage_error';
                }}
            }})()"#
        );
        let result = self.driver.exec_js(&self.tab, &script).await?;
        if result == PREFLIGHT_STORAGE_PROBE_VALUE {
            return Ok(());
        }
        Err(HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "storage probe failed: {result}"
        ))))
    }

    /// Return viewport dimensions and device scale factor as bounded strings.
    pub async fn viewport_snapshot(&self) -> Result<ViewportSnapshot, HarnessError> {
        let script = r#"(() => JSON.stringify({
            width: window.innerWidth,
            height: window.innerHeight,
            deviceScaleFactor: String(window.devicePixelRatio || 1)
        }))()"#;
        let result = self.driver.exec_js(&self.tab, script).await?;
        serde_json::from_str(&result).map_err(|error| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "viewport snapshot parse failed: {error}"
            )))
        })
    }

    /// Extract visible text from elements matching a CSS selector.
    pub async fn scoped_text(&self, selector: &str) -> Result<String, HarnessError> {
        Ok(self.driver.text(&self.tab, Some(selector)).await?)
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Assert text within a CSS selector scope contains `needle`.
    pub async fn assert_scoped_text_contains(
        &self,
        selector: &str,
        needle: &str,
    ) -> Result<(), HarnessError> {
        let text = self.scoped_text(selector).await?;
        if text.contains(needle) {
            Ok(())
        } else {
            Err(HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Click the first element matching `selector` whose text content equals `text`.
    ///
    /// Uses JS to find the element center, then calls `driver.click()`.
    /// All strings are JSON-escaped for safe JS interpolation.
    pub async fn click_by_text(&self, selector: &str, text: &str) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let script = crate::dom_queries::click_target_by_text_script(crate::dom_queries::TextClickTarget {
                selector,
                text,
            });

            let result = self.driver.exec_js(&self.tab, &script).await?;
            self.parse_coords_and_click(&result, selector, text).await
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Action,
            "click_by_text",
            Some(selector.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Click the first visible element with `data-testid="id"`.
    ///
    /// More stable than `click_by_text` — survives label and i18n changes.
    pub async fn click_by_test_id(&self, test_id: &str) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let script = crate::dom_queries::center_by_test_id_script(test_id);

            let result = self.driver.exec_js(&self.tab, &script).await?;
            if result != "null" && !result.is_empty() {
                if let Ok(coords) = serde_json::from_str::<serde_json::Value>(&result) {
                    if let Ok((x, y)) = parse_json_point(&coords, JSON_POINT_XY) {
                        tracing::debug!(test_id, x, y, "clicked element by test ID");
                    }
                }
            }
            self.parse_coords_and_click(&result, "[data-testid]", test_id)
                .await
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Action,
            "click_by_test_id",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Wait for a visible `data-testid` element and click it as soon as it appears.
    ///
    /// This keeps product-visible driver clicks while avoiding the duplicated
    /// wait-for-element + re-query-for-click round trip in menu and palette helpers.
    pub async fn wait_and_click_by_test_id(
        &self,
        test_id: &str,
        timeout: std::time::Duration,
    ) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let script = crate::dom_queries::center_by_test_id_script(test_id);
            let start = seaglass_test_time::merge_instant();

            loop {
                if start.elapsed() >= timeout {
                    self.capture_failure_screenshot("element_not_found").await;
                    return Err(HarnessError::ElementNotFound {
                        selector: "[data-testid]".to_owned(),
                        text: test_id.to_owned(),
                    });
                }

                let result = self.driver.exec_js(&self.tab, &script).await?;
                if let Some((x, y)) = parse_optional_click_target(&result)? {
                    self.driver.click(&self.tab, x, y).await?;
                    return Ok(());
                }

                let remaining = timeout.saturating_sub(start.elapsed());
                let sleep_for = remaining.min(Self::POLL_INTERVAL);
                if sleep_for.is_zero() {
                    continue;
                }
                tokio::time::sleep(sleep_for).await;
            }
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Action,
            "wait_and_click_by_test_id",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    }
