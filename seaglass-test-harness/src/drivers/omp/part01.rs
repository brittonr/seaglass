use crate::interface::BrowserDriver;

const BATCH_ENDPOINT: &str = "batch";
const OMP_REQUEST_TIMEOUT_SECS: u64 = 60;

/// HTTP client for the browser session owned by `runOmpBrowserRail` in OMP Eval.
pub struct OmpDriver {
    client: reqwest::Client,
    base_url: String,
}

impl OmpDriver {
    /// Connect to the OMP Eval bridge; this does not launch a browser.
    pub fn new(base_url: &str) -> Result<Self, crate::driver::DriverError> {
        let mut headers = reqwest::header::HeaderMap::new();
        let owner = reqwest::header::HeaderValue::from_str(&std::process::id().to_string())
            .map_err(|error| crate::driver::DriverError::Other(error.to_string()))?;
        headers.insert("x-seaglass-owner-pid", owner);
        let client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(OMP_REQUEST_TIMEOUT_SECS))
            .build()
            .map_err(crate::driver::DriverError::Http)?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Check that the OMP Eval browser bridge is running.
    pub async fn health_check(&self) -> Result<(), crate::driver::DriverError> {
        let url = format!("{}/tabs", self.base_url);
        self.client.get(&url).send().await?.error_for_status()?;
        Ok(())
    }

    /// Request the full-resolution viewport PNG.
    async fn screenshot_request(
        &self,
        tab: &crate::driver::TabId,
    ) -> Result<serde_json::Value, crate::driver::DriverError> {
        let resp = self
            .client
            .post(format!("{}/tabs/{}/screenshot", self.base_url, tab.0))
            .json(&serde_json::json!({}))
            .send()
            .await?
            .error_for_status()
            .map_err(|e| map_tab_error(e, &tab.0))?;
        Ok(resp.json().await?)
    }

    async fn fill_target_center(
        &self,
        tab: &crate::driver::TabId,
        test_id: &str,
    ) -> Result<Option<(u32, u32)>, crate::driver::DriverError> {
        let script = crate::dom_queries::center_by_test_id_script(test_id);
        let result = self.exec_js(tab, &script).await?;
        crate::drivers::wire::parse_fill_target_center(&result)
            .map_err(|error| crate::driver::DriverError::Other(error.to_string()))
    }

    async fn batch_replace_focused_text(
        &self,
        tab: &crate::driver::TabId,
        text: &str,
    ) -> Result<bool, crate::driver::DriverError> {
        let response = self
            .client
            .post(format!(
                "{}/tabs/{}/{}",
                self.base_url, tab.0, BATCH_ENDPOINT
            ))
            .json(&serde_json::json!({ "text": text }))
            .send()
            .await?;
        if response.status().is_success() {
            return Ok(true);
        }
        if response.status() == reqwest::StatusCode::BAD_REQUEST
            || response.status() == reqwest::StatusCode::NOT_FOUND
        {
            return Ok(false);
        }
        response
            .error_for_status()
            .map_err(|error| map_tab_error(error, &tab.0))?;
        Ok(true)
    }
    async fn mouse_action(
        &self,
        tab: &crate::driver::TabId,
        action: &str,
        x: u32,
        y: u32,
    ) -> Result<(), crate::driver::DriverError> {
        self.client
            .post(format!("{}/tabs/{}/mouse/{}", self.base_url, tab.0, action))
            .json(&serde_json::json!({ "x": x, "y": y }))
            .send()
            .await?
            .error_for_status()
            .map_err(|error| map_tab_error(error, &tab.0))?;
        Ok(())
    }
}
