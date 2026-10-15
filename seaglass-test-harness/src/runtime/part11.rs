impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Read the `value` of the first `<input>` inside an element with `data-testid`.
    ///
    /// Useful for reading back SearchableSelect selections where the display
    /// value lives in a nested input element.
    pub async fn input_value_by_test_id(&self, test_id: &str) -> Result<String, HarnessError> {
        let script = crate::dom_queries::input_value_by_test_id_script(test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        let parsed: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "input_value_by_test_id parse failed: {e}"
            )))
        })?;
        if parsed["found"].as_bool() != Some(true) {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        match &parsed["value"] {
            serde_json::Value::Null => Ok(String::new()),
            serde_json::Value::String(s) => Ok(s.clone()),
            other => Ok(other.to_string()),
        }
    }

    /// Scroll an element with `data-testid` into view.
    ///
    /// Uses `scrollIntoView({ block: 'center' })` so the element lands
    /// roughly in the center of the viewport.
    pub async fn scroll_into_view_by_test_id(&self, test_id: &str) -> Result<(), HarnessError> {
        let script = crate::dom_queries::scroll_into_view_by_test_id_script(test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        if result == "missing" {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        Ok(())
    }

    /// Click the first element matching a CSS selector.
    ///
    /// Convenience wrapper around `element_center_by_first_matching` +
    /// `driver.click`. Useful for prefix selectors like
    /// `[data-testid^="table-header-"]`.
    pub async fn click_by_first_matching(&self, selector: &str) -> Result<(), HarnessError> {
        let (x, y) = self.element_center_by_first_matching(selector).await?;
        self.driver.click(&self.tab, x, y).await?;
        Ok(())
    }

    /// Check whether a stylesheet whose `href` contains `name` is loaded.
    ///
    /// Returns `true` if any `document.styleSheets` entry has a matching href.
    pub async fn has_stylesheet(&self, name: &str) -> Result<bool, HarnessError> {
        let name_json = crate::dom_queries::js_escape(name);
        let script = format!(
            r#"(() => {{
                const target = {name_json};
                const sheets = document.styleSheets;
                for (let i = 0; i < sheets.length; i++) {{
                    try {{
                        if (sheets[i].href && sheets[i].href.includes(target)) return true;
                    }} catch(e) {{}}
                }}
                return false;
            }})()"#
        );
        let result = self.driver.exec_js(&self.tab, &script).await?;
        Ok(result == "true")
    }

    // ── Failure screenshots ──────────────────────────────────────

    /// Return recent browser console messages.
    pub async fn console_logs(&self) -> Result<Vec<crate::driver::ConsoleEntry>, HarnessError> {
        Ok(self.driver.console_logs(&self.tab).await?)
    }

    /// Best-effort screenshot capture on failure. Returns the path if
    /// successful, or `None` if the driver or I/O call fails.
    async fn capture_failure_screenshot(&self, label: &str) -> Option<std::path::PathBuf> {
        let png_bytes = self.driver.screenshot(&self.tab).await.ok()?;
        let dir = std::path::Path::new(&self.config.captures_dir);
        std::fs::create_dir_all(dir).ok()?;

        let failure_capture_id = next_failure_capture_id();
        let path = dir.join(format!("failure_{label}_{failure_capture_id}.png"));
        std::fs::write(&path, &png_bytes).ok()?;

        tracing::info!(path = %path.display(), "failure screenshot saved");

        // Also dump console logs alongside the screenshot
        if let Ok(logs) = self.driver.console_logs(&self.tab).await {
            let error_logs: Vec<_> = logs
                .iter()
                .filter(|l| l.level == crate::driver::ConsoleLevel::Error || l.level == crate::driver::ConsoleLevel::Warn)
                .collect();
            if !error_logs.is_empty() {
                tracing::info!(
                    count = error_logs.len(),
                    "console errors/warnings at failure"
                );
                for log in &error_logs {
                    tracing::debug!(level = ?log.level, text = %log.text, "console log");
                }
            }
        }
        Some(path)
    }

    // ── Screenshots + assertions ────────────────────────────────

    /// Capture a screenshot and save it to `config.captures_dir/{name}.png`.
    pub async fn capture_screenshot(&self, name: &str) -> Result<std::path::PathBuf, HarnessError> {
        let png_bytes = self.driver.screenshot(&self.tab).await?;
        let dir = std::path::Path::new(&self.config.captures_dir);
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{name}.png"));
        std::fs::write(&path, &png_bytes)?;
        Ok(path)
    }

    fn visual_config_summary(&self) -> String {
        format!(
            "app_url={} driver_url={} baselines_dir={} captures_dir={} diffs_dir={}",
            self.config.app_url,
            self.config.driver_url,
            self.config.baselines_dir,
            self.config.captures_dir,
            self.config.diffs_dir
        )
    }

    fn write_visual_diff_report(
        &self,
        report_path: &std::path::Path,
        metadata: crate::assertions::VisualComparisonMetadata<'_>,
        diff_result: &crate::assertions::PixelDiffResult,
    ) -> Result<(), HarnessError> {
        let report = crate::assertions::render_visual_diff_report(&crate::assertions::VisualDiffReport {
            metadata,
            differing_pixels: diff_result.differing_pixels,
            total_pixels: diff_result.total_pixels,
        })
        .map_err(|diagnostics| HarnessError::VisualMetadata {
            name: metadata.target_name.to_owned(),
            diagnostics: crate::assertions::render_visual_metadata_diagnostics(&diagnostics),
        })?;
        std::fs::write(report_path, report)?;
        Ok(())
    }

    /// Assert that page text contains `needle`.
    pub async fn assert_text_contains(&self, needle: &str) -> Result<(), HarnessError> {
        let text = self.page_text().await?;
        if text.contains(needle) {
            Ok(())
        } else {
            self.capture_failure_screenshot("assert_text_contains")
                .await;
            Err(HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    /// Assert that page text does NOT contain any panic indicators.
    pub async fn assert_no_panic(&self) -> Result<(), HarnessError> {
        let text = self.page_text().await?;
        if let Some(indicator) = crate::assertions::find_panic_indicator(&text) {
            self.capture_failure_screenshot("assert_no_panic").await;
            return Err(HarnessError::PanicDetected(indicator.to_owned()));
        }
        // Also check console logs for panic indicators
        if let Ok(logs) = self.driver.console_logs(&self.tab).await {
            for log in &logs {
                if let Some(indicator) = crate::assertions::find_panic_indicator(&log.text) {
                    self.capture_failure_screenshot("assert_no_panic_console")
                        .await;
                    return Err(HarnessError::PanicDetected(indicator.to_owned()));
                }
            }
        }
        Ok(())
    }

    /// Capture a screenshot and diff against `config.baselines_dir/{name}.png`.
    ///
    /// Fails if pixel difference exceeds `config.pixel_threshold`.
    /// Saves the diff image to `config.diffs_dir/{name}_diff.png`.
    pub async fn assert_visual_match(&self, name: &str) -> Result<(), HarnessError> {
        self.assert_visual_match_with_threshold(name, self.config.pixel_threshold)
            .await
    }

    }
