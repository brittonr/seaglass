impl<D: crate::driver::BrowserDriver> SharedSessionInner<D> {
    /// Borrow the underlying driver.
    pub fn driver(&self) -> &D {
        &self.driver
    }

    /// Borrow the tab ID.
    pub fn tab(&self) -> &crate::driver::TabId {
        &self.tab
    }

    /// Borrow the config.
    pub fn config(&self) -> &crate::config::TestConfig {
        &self.config
    }

    /// WASM boot duration. Returns `None` for mock sessions that didn't boot.
    pub fn boot_duration(&self) -> Option<std::time::Duration> {
        self.boot_duration
    }

    /// Extract all visible text from the page.
    pub async fn page_text(&self) -> Result<String, crate::driver::DriverError> {
        self.driver.text(&self.tab, None).await
    }

    /// Extract visible text from elements matching a CSS selector.
    pub async fn scoped_text(&self, selector: &str) -> Result<String, crate::driver::DriverError> {
        self.driver.text(&self.tab, Some(selector)).await
    }

    /// Assert page text contains `needle`.
    pub async fn assert_text_contains(&self, needle: &str) -> Result<(), crate::harness::HarnessError> {
        let text = self.page_text().await?;
        if text.contains(needle) {
            Ok(())
        } else {
            Err(crate::harness::HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    /// Assert page text does not contain `needle`.
    pub async fn assert_text_absent(&self, needle: &str) -> Result<(), crate::harness::HarnessError> {
        let text = self.page_text().await?;
        if text.contains(needle) {
            Err(crate::harness::HarnessError::TextNotFound {
                expected: format!("absence of {needle:?}"),
            })
        } else {
            Ok(())
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Assert text within a CSS selector scope contains `needle`.
    pub async fn assert_scoped_text_contains(
        &self,
        selector: &str,
        needle: &str,
    ) -> Result<(), crate::harness::HarnessError> {
        let text = self.scoped_text(selector).await?;
        if text.contains(needle) {
            Ok(())
        } else {
            Err(crate::harness::HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    /// Assert the document title contains `needle`.
    pub async fn assert_page_title_contains(&self, needle: &str) -> Result<(), crate::harness::HarnessError> {
        let title = self.page_title().await?;
        if title.to_lowercase().contains(&needle.to_lowercase()) {
            Ok(())
        } else {
            Err(crate::harness::HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Assert the text content of a `data-testid` element contains `needle`.
    pub async fn assert_text_in_test_id_contains(
        &self,
        test_id: &str,
        needle: &str,
    ) -> Result<(), crate::harness::HarnessError> {
        let text = self.text_by_test_id(test_id).await?;
        if text.contains(needle) {
            Ok(())
        } else {
            Err(crate::harness::HarnessError::TextNotFound {
                expected: needle.to_owned(),
            })
        }
    }

    /// Assert that a `data-testid` element exists and is visible.
    pub async fn assert_test_id_visible(&self, test_id: &str) -> Result<(), crate::harness::HarnessError> {
        if self.is_visible(test_id).await? {
            Ok(())
        } else {
            Err(crate::harness::HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            })
        }
    }

    /// Assert no panic indicators in page text or console logs.
    ///
    /// Matches the behavior of `WebTestHarness::assert_no_panic()` — checks
    /// both page text AND console output for crash indicators.
    pub async fn assert_no_panic(&self) -> Result<(), crate::harness::HarnessError> {
        let text = self.page_text().await?;
        if let Some(indicator) = crate::assertions::find_panic_indicator(&text) {
            return Err(crate::harness::HarnessError::PanicDetected(indicator.to_owned()));
        }
        // Also check console logs for panic indicators
        if let Ok(logs) = self.driver.console_logs(&self.tab).await {
            for log in &logs {
                if let Some(indicator) = crate::assertions::find_panic_indicator(&log.text) {
                    return Err(crate::harness::HarnessError::PanicDetected(indicator.to_owned()));
                }
            }
        }
        Ok(())
    }

    /// Execute JavaScript and return the result.
    pub async fn exec_js(&self, script: &str) -> Result<String, crate::driver::DriverError> {
        self.driver.exec_js(&self.tab, script).await
    }

    // ── Read-only helpers ────────────────────────────────────────

    /// Get the document title.
    pub async fn page_title(&self) -> Result<String, crate::driver::DriverError> {
        self.driver
            .exec_js(&self.tab, crate::dom_queries::page_title_script())
            .await
    }

    /// Get the text content of an element by `data-testid`.
    ///
    /// Returns `HarnessError::ElementNotFound` if the element does not exist.
    /// Returns `Ok("")` if the element exists but has empty text.
    pub async fn text_by_test_id(&self, test_id: &str) -> Result<String, crate::harness::HarnessError> {
        let script = crate::dom_queries::text_by_test_id_script(test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        let parsed: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "text_by_test_id parse failed: {e}"
            )))
        })?;
        if parsed["found"].as_bool() != Some(true) {
            return Err(crate::harness::HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        Ok(parsed["text"].as_str().unwrap_or("").to_owned())
    }

    /// Check whether an element with `data-testid` exists and is visible.
    pub async fn is_visible(&self, test_id: &str) -> Result<bool, crate::harness::HarnessError> {
        let script = crate::dom_queries::visibility_by_test_id_script(test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        Ok(result == "true")
    }
}

#[cfg(test)]
mod tests;
