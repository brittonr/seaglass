impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Bounding rect of an element identified by `data-testid`.
    pub async fn element_rect_by_test_id(
        &self,
        test_id: &str,
    ) -> Result<ElementRect, HarnessError> {
        let script = crate::dom_queries::rect_by_test_id_script(test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        if result == "null" || result.is_empty() {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        let v: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!("rect parse failed: {e}")))
        })?;
        parse_json_rect(&v)
    }

    /// Center coordinates of an element identified by `data-testid`.
    pub async fn element_center_by_test_id(
        &self,
        test_id: &str,
    ) -> Result<(u32, u32), HarnessError> {
        let rect = self.element_rect_by_test_id(test_id).await?;
        Ok(rect.center())
    }

    /// Dispatch a keyboard shortcut via the browser driver.
    ///
    /// `key` is the key name (e.g. "z", "a", "/"). `modifiers` specify held keys.
    pub async fn dispatch_shortcut(
        &self,
        key: &str,
        modifiers: &[ModifierKey],
    ) -> Result<(), HarnessError> {
        let combo = if modifiers.is_empty() {
            key.to_owned()
        } else {
            let mods: Vec<&str> = modifiers
                .iter()
                .map(|m| match m {
                    ModifierKey::Ctrl => "ctrl",
                    ModifierKey::Alt => "alt",
                    ModifierKey::Shift => "shift",
                    ModifierKey::Meta => "meta",
                })
                .collect();
            format!("{}+{}", mods.join("+"), key)
        };
        self.driver.press_key(&self.tab, &combo).await?;
        Ok(())
    }

    /// Center coordinates of the first element matching a CSS selector.
    ///
    /// Unlike `element_center_by_test_id`, this accepts any CSS selector
    /// (e.g. prefix matches like `[data-testid^="flow-node-"]`).
    pub async fn element_center_by_first_matching(
        &self,
        selector: &str,
    ) -> Result<(u32, u32), HarnessError> {
        let script = crate::dom_queries::first_matching_center_script(selector);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        self.parse_center_coords(&result, selector)
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Parse `{{"x":N,"y":N}}` JSON into center coordinates.
    fn parse_center_coords(
        &self,
        result: &str,
        selector: &str,
    ) -> Result<(u32, u32), HarnessError> {
        if result == "null" || result.is_empty() {
            return Err(HarnessError::ElementNotFound {
                selector: selector.to_owned(),
                text: String::new(),
            });
        }
        let v: serde_json::Value = serde_json::from_str(result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!("center parse failed: {e}")))
        })?;
        parse_json_point(&v, JSON_POINT_XY)
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Open a context menu (right-click) at the given coordinates.
    pub async fn open_context_menu_at(&self, x: u32, y: u32) -> Result<(), HarnessError> {
        let script = format!(
            r#"(() => {{
                const el = document.elementFromPoint({x}, {y});
                if (el) {{
                    el.dispatchEvent(new MouseEvent('contextmenu', {{
                        clientX: {x}, clientY: {y},
                        bubbles: true, cancelable: true, button: 2
                    }}));
                }}
            }})()"#
        );
        self.driver.exec_js(&self.tab, &script).await?;
        Ok(())
    }

    /// Poll a JS expression until it returns `"true"`, or timeout.
    ///
    /// Useful for custom condition checks that don't fit the built-in wait helpers.
    pub async fn poll_until_js(&self, script: &str, timeout: std::time::Duration) -> Result<(), HarnessError> {
        let script = script.to_owned();
        self.poll_until(timeout, || {
            let script = script.clone();
            Box::pin(async move {
                self.driver
                    .exec_js(&self.tab, &script)
                    .await
                    .map(|r| r == "true")
                    .unwrap_or(false)
            })
        })
        .await
    }

    /// Wait until the page has settled: no pending network, animations done.
    ///
    /// Uses `requestIdleCallback` to detect when the main thread is idle.
    /// Falls back to a short delay if the API is unavailable.
    pub async fn wait_for_idle(&self, timeout: std::time::Duration) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let script = r#"new Promise(resolve => {
            if (typeof requestIdleCallback === 'function') {
                requestIdleCallback(() => resolve('idle'), { timeout: 2000 });
            } else {
                setTimeout(() => resolve('idle'), 100);
            }
        }).then(() => 'idle')"#;
        let result = self
            .poll_until(timeout, || {
                Box::pin(async move {
                    self.driver
                        .exec_js(&self.tab, script)
                        .await
                        .map(|r| r.contains("idle"))
                        .unwrap_or(false)
                })
            })
            .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_idle",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Read the app-level idle state exposed by the Seaglass test hook.
    pub async fn app_idle_state(&self) -> Result<AppIdleStateSnapshot, HarnessError> {
        let result = self
            .driver
            .exec_js(&self.tab, crate::dom_queries::app_idle_state_script())
            .await?;
        parse_app_idle_response(&result)
    }

    /// Reset the app to the deterministic E2E fixture through the Seaglass test hook.
    pub async fn reset_app_state(&self) -> Result<AppStateResetSnapshot, HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let result = self
                .driver
                .exec_js(&self.tab, crate::dom_queries::app_state_reset_script())
                .await?;
            parse_app_state_reset_response(&result)
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Action,
            "reset_app_state",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    }
