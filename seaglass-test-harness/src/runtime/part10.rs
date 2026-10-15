impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Click + select-all + type into an input identified by `data-testid`.
    pub async fn fill_input(&self, test_id: &str, value: &str) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            if self
                .driver
                .fill_text_by_test_id(&self.tab, test_id, value)
                .await
                .unwrap_or(false)
            {
                return Ok(());
            }
            self.click_by_test_id(test_id).await?;
            self.driver.press_key(&self.tab, "ctrl+a").await?;
            self.driver.type_text(&self.tab, value).await?;
            Ok(())
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Action,
            "fill_input",
            Some(test_id.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Get the text content of an element by `data-testid`.
    ///
    /// Returns `HarnessError::ElementNotFound` if the element does not exist.
    /// Returns `Ok("")` if the element exists but has empty text.
    pub async fn text_by_test_id(&self, test_id: &str) -> Result<String, HarnessError> {
        let script = crate::dom_queries::text_by_test_id_script(test_id);

        let result = self.driver.exec_js(&self.tab, &script).await?;
        let parsed: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "text_by_test_id parse failed: {e}"
            )))
        })?;
        if parsed["found"].as_bool() != Some(true) {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        Ok(parsed["text"].as_str().unwrap_or("").to_owned())
    }

    /// Check whether an element with `data-testid` exists and is visible.
    pub async fn is_visible(&self, test_id: &str) -> Result<bool, HarnessError> {
        let script = crate::dom_queries::visibility_by_test_id_script(test_id);

        let result = self.driver.exec_js(&self.tab, &script).await?;
        Ok(result == "true")
    }

    // ── Drag helpers ──────────────────────────────────────────

    /// Number of interpolated steps in a drag operation.
    const DRAG_STEPS: u32 = 5;

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Drag from an element's center by (dx, dy) pixels.
    ///
    /// Finds the element by `data-testid`, then performs:
    /// mouse_down at center → interpolated mouse_move steps → mouse_up at target.
    pub async fn drag(&self, from_test_id: &str, dx: i32, dy: i32) -> Result<(), HarnessError> {
        let script = crate::dom_queries::center_by_test_id_script(from_test_id);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        if result == "null" || result.is_empty() {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: from_test_id.to_owned(),
            });
        }
        let coords: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!("drag coord parse failed: {e}")))
        })?;
        let (from_x, from_y) = parse_json_point(&coords, JSON_POINT_XY)?;
        let to_x = (from_x as i32 + dx).max(0) as u32;
        let to_y = (from_y as i32 + dy).max(0) as u32;
        self.drag_coords(from_x, from_y, to_x, to_y).await
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Drag from (from_x, from_y) to (to_x, to_y) with interpolated steps.
    pub async fn drag_coords(
        &self,
        from_x: u32,
        from_y: u32,
        to_x: u32,
        to_y: u32,
    ) -> Result<(), HarnessError> {
        self.driver.mouse_down(&self.tab, from_x, from_y).await?;
        for i in 1..=Self::DRAG_STEPS {
            let t = i as f64 / Self::DRAG_STEPS as f64;
            let x = (from_x as f64 + (to_x as f64 - from_x as f64) * t).round() as u32;
            let y = (from_y as f64 + (to_y as f64 - from_y as f64) * t).round() as u32;
            self.driver.mouse_move(&self.tab, x, y).await?;
        }
        self.driver.mouse_up(&self.tab, to_x, to_y).await?;
        Ok(())
    }

    // ── Element queries ───────────────────────────────────────

    /// Count elements matching a CSS selector.
    /// Returns 0 if no elements match (not an error).
    pub async fn element_count(&self, selector: &str) -> Result<u32, HarnessError> {
        let script = crate::dom_queries::element_count_script(selector);
        let result = self.driver.exec_js(&self.tab, &script).await?;
        let count: u32 = result.parse().unwrap_or(0);
        Ok(count)
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Get an attribute value from the first element with `data-testid`.
    /// Returns `None` if the element exists but the attribute is absent.
    /// Returns `ElementNotFound` if no element matches the test ID.
    pub async fn element_attribute(
        &self,
        test_id: &str,
        attr: &str,
    ) -> Result<Option<String>, HarnessError> {
        let script = crate::dom_queries::attribute_by_test_id_script(crate::dom_queries::TestIdAttribute {
            test_id,
            attr,
        });
        let result = self.driver.exec_js(&self.tab, &script).await?;
        let parsed: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!(
                "element_attribute parse failed: {e}"
            )))
        })?;
        if parsed["found"].as_bool() != Some(true) {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        match &parsed["value"] {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(s) => Ok(Some(s.clone())),
            other => Ok(Some(other.to_string())),
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    /// Check whether the first element with `data-testid` has a specific CSS class.
    pub async fn has_class(&self, test_id: &str, class: &str) -> Result<bool, HarnessError> {
        let script = crate::dom_queries::has_class_script(crate::dom_queries::TestIdClass { test_id, class });
        let result = self.driver.exec_js(&self.tab, &script).await?;
        let parsed: serde_json::Value = serde_json::from_str(&result).map_err(|e| {
            HarnessError::Driver(crate::driver::DriverError::Other(format!("has_class parse failed: {e}")))
        })?;
        if parsed["found"].as_bool() != Some(true) {
            return Err(HarnessError::ElementNotFound {
                selector: "[data-testid]".to_owned(),
                text: test_id.to_owned(),
            });
        }
        Ok(parsed["has"].as_bool().unwrap_or(false))
    }

    // ── Page-level queries ────────────────────────────────────

    /// Get the document title.
    pub async fn page_title(&self) -> Result<String, HarnessError> {
        let result = self
            .driver
            .exec_js(&self.tab, crate::dom_queries::page_title_script())
            .await?;
        Ok(result)
    }

    /// Get the tag name of the currently focused element.
    ///
    /// Returns the uppercase tag name (e.g. "INPUT", "BUTTON", "BODY")
    /// or "null" if no element has focus.
    pub async fn active_element_tag(&self) -> Result<String, HarnessError> {
        let result = self
            .driver
            .exec_js(&self.tab, crate::dom_queries::active_element_tag_script())
            .await?;
        Ok(result)
    }

    }
