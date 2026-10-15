#[async_trait::async_trait]
impl crate::driver::BrowserDriver for OmpDriver {
    fn requires_app_state_hook(&self) -> bool {
        true
    }

    async fn create_tab(
        &self,
        url: &str,
    ) -> Result<crate::driver::TabId, crate::driver::DriverError> {
        let response = self
            .client
            .post(format!("{}/tabs", self.base_url))
            .json(&serde_json::json!({ "url": url }))
            .send()
            .await?;
        if !response.status().is_success() {
            let status = response.status();
            let detail = response.text().await?;
            return Err(crate::driver::DriverError::Other(format!(
                "OMP browser tab creation failed ({status}): {detail}"
            )));
        }
        let resp: serde_json::Value = response.json().await?;

        let id = resp["id"]
            .as_str()
            .ok_or_else(|| {
                crate::driver::DriverError::Other("missing 'id' in create_tab response".into())
            })?
            .to_owned();

        Ok(crate::driver::TabId(id))
    }

    async fn navigate(
        &self,
        tab: &crate::driver::TabId,
        url: &str,
    ) -> Result<(), crate::driver::DriverError> {
        self.client
            .post(format!("{}/tabs/{}/navigate", self.base_url, tab.0))
            .json(&serde_json::json!({ "url": url }))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?;
        Ok(())
    }

    async fn click(
        &self,
        tab: &crate::driver::TabId,
        x: u32,
        y: u32,
    ) -> Result<(), crate::driver::DriverError> {
        self.client
            .post(format!("{}/tabs/{}/click", self.base_url, tab.0))
            .json(&serde_json::json!({ "x": x, "y": y }))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?;
        Ok(())
    }

    async fn type_text(
        &self,
        tab: &crate::driver::TabId,
        text: &str,
    ) -> Result<(), crate::driver::DriverError> {
        self.client
            .post(format!("{}/tabs/{}/type", self.base_url, tab.0))
            .json(&serde_json::json!({ "text": text }))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?;
        Ok(())
    }

    async fn fill_text_by_test_id(
        &self,
        tab: &crate::driver::TabId,
        test_id: &str,
        text: &str,
    ) -> Result<bool, crate::driver::DriverError> {
        let Some((x, y)) = self.fill_target_center(tab, test_id).await? else {
            return Ok(false);
        };
        self.click(tab, x, y).await?;
        self.batch_replace_focused_text(tab, text).await
    }

    async fn press_key(
        &self,
        tab: &crate::driver::TabId,
        key: &str,
    ) -> Result<(), crate::driver::DriverError> {
        self.client
            .post(format!("{}/tabs/{}/keyboard/press", self.base_url, tab.0))
            .json(&serde_json::json!({ "key": key }))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?;
        Ok(())
    }

    async fn scroll(
        &self,
        tab: &crate::driver::TabId,
        x: u32,
        y: u32,
        delta_y: i32,
    ) -> Result<(), crate::driver::DriverError> {
        let response = self
            .client
            .post(format!("{}/tabs/{}/scroll", self.base_url, tab.0))
            .json(&serde_json::json!({ "x": x, "y": y, "delta_y": delta_y }))
            .send()
            .await?;
        if response.status().is_success() {
            return Ok(());
        }
        if let Some(error) = crate::drivers::wire::unsupported_operation_response(
            crate::drivers::wire::SCROLL_OPERATION,
            response.status().as_u16(),
        ) {
            return Err(crate::driver::DriverError::Other(error.to_string()));
        }
        response.error_for_status().map_err(|error| {
            map_operation_http_error(error, &tab.0, crate::drivers::wire::SCROLL_OPERATION)
        })?;
        Ok(())
    }

    async fn screenshot(
        &self,
        tab: &crate::driver::TabId,
    ) -> Result<Vec<u8>, crate::driver::DriverError> {
        let response = self.screenshot_request(tab).await?;
        let png = crate::drivers::wire::required_screenshot_b64(&response)
            .map_err(protocol_response_error)?;
        base64_decode(&png)
    }

    async fn text(
        &self,
        tab: &crate::driver::TabId,
        selector: Option<&str>,
    ) -> Result<String, crate::driver::DriverError> {
        let body = match selector {
            Some(sel) => serde_json::json!({ "selector": sel }),
            None => serde_json::json!({}),
        };

        let resp: serde_json::Value = self
            .client
            .post(format!("{}/tabs/{}/text", self.base_url, tab.0))
            .json(&body)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?
            .json()
            .await?;

        crate::drivers::wire::parse_text_response_body(&resp).map_err(protocol_response_error)
    }

    async fn exec_js(
        &self,
        tab: &crate::driver::TabId,
        script: &str,
    ) -> Result<String, crate::driver::DriverError> {
        let resp: serde_json::Value = self
            .client
            .post(format!("{}/tabs/{}/execute", self.base_url, tab.0))
            .json(&serde_json::json!({ "script": script }))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?
            .json()
            .await?;

        // The OMP bridge returns the executed main-world value in this envelope.
        crate::drivers::wire::parse_js_result_body(&resp).map_err(js_response_error)
    }

    async fn close_tab(
        &self,
        tab: &crate::driver::TabId,
    ) -> Result<(), crate::driver::DriverError> {
        let resp = self
            .client
            .post(format!("{}/tabs/{}/close", self.base_url, tab.0))
            .json(&serde_json::json!({}))
            .send()
            .await?;

        // Idempotent: 404 on already-closed tab is fine
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(());
        }
        resp.error_for_status()?;
        Ok(())
    }

    async fn mouse_down(
        &self,
        tab: &crate::driver::TabId,
        x: u32,
        y: u32,
    ) -> Result<(), crate::driver::DriverError> {
        self.mouse_action(tab, "down", x, y).await
    }

    async fn mouse_move(
        &self,
        tab: &crate::driver::TabId,
        x: u32,
        y: u32,
    ) -> Result<(), crate::driver::DriverError> {
        self.mouse_action(tab, "move", x, y).await
    }

    async fn mouse_up(
        &self,
        tab: &crate::driver::TabId,
        x: u32,
        y: u32,
    ) -> Result<(), crate::driver::DriverError> {
        self.mouse_action(tab, "up", x, y).await
    }

    async fn console_logs(
        &self,
        tab: &crate::driver::TabId,
    ) -> Result<Vec<crate::driver::ConsoleEntry>, crate::driver::DriverError> {
        let response: serde_json::Value = self
            .client
            .post(format!("{}/tabs/{}/console", self.base_url, tab.0))
            .json(&serde_json::json!({}))
            .send()
            .await?
            .error_for_status()
            .map_err(|error| map_tab_error(error, &tab.0))?
            .json()
            .await?;
        let entries = response.get("entries").ok_or_else(|| {
            crate::driver::DriverError::Other("OMP console response missing entries".to_owned())
        })?;
        crate::drivers::wire::parse_console_log_entries(&entries.to_string())
            .map_err(protocol_response_error)
    }
}
