use super::*;

impl ValidationRuleImportService {
    // File operations and format detection

    /// Imperative shell: read file from disk
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn read_file(
        &self,
        file_path: &str,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        std::fs::read_to_string(file_path).map_err(|e| {
            crate::rule_export::ValidationRuleExportError::FileOperation(e.to_string())
        })
    }

    /// Functional core: detect export format from file extension
    pub(super) fn detect_format_from_path(
        &self,
        path: &str,
    ) -> Result<crate::rule_export::ExportFormat, crate::rule_export::ValidationRuleExportError>
    {
        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(|| {
                crate::rule_export::ValidationRuleExportError::UnsupportedFormat(
                    "No file extension found".to_string(),
                )
            })?;

        crate::rule_export::ExportFormat::from_extension(extension)
    }

    /// Functional core: detect export format from URL extension
    pub(super) fn detect_format_from_url(
        &self,
        url: &str,
    ) -> Result<crate::rule_export::ExportFormat, crate::rule_export::ValidationRuleExportError>
    {
        if url.ends_with(".ncl") {
            Ok(crate::rule_export::ExportFormat::Nickel)
        } else if url.ends_with(".json") {
            Ok(crate::rule_export::ExportFormat::Json)
        } else if url.ends_with(".yaml") || url.ends_with(".yml") {
            Ok(crate::rule_export::ExportFormat::Yaml)
        } else {
            // Default to JSON for URLs without clear extension
            Ok(crate::rule_export::ExportFormat::Json)
        }
    }

    /// Imperative shell: fetch content from a URL
    pub(super) async fn fetch_url_content(
        &self,
        _url: &str,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        #[cfg(target_arch = "wasm32")]
        {
            self.fetch_url_wasm(_url).await
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Err(
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "URL import not implemented for native platforms".to_string(),
                ),
            )
        }
    }

    /// Imperative shell: fetch URL content via browser fetch API
    #[cfg(target_arch = "wasm32")]
    pub(super) async fn fetch_url_wasm(
        &self,
        url: &str,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        let window = self.get_window()?;
        let response = self.fetch_response(&window, url).await?;
        let text = self.extract_text_from_response(response).await?;

        Ok(text)
    }

    /// Imperative shell: get browser window object
    #[cfg(target_arch = "wasm32")]
    pub(super) fn get_window(
        &self,
    ) -> Result<web_sys::Window, crate::rule_export::ValidationRuleExportError> {
        web_sys::window().ok_or_else(|| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "No window object".to_string(),
            )
        })
    }

    /// Imperative shell: fetch HTTP response from browser
    #[cfg(target_arch = "wasm32")]
    pub(super) async fn fetch_response(
        &self,
        window: &web_sys::Window,
        url: &str,
    ) -> Result<web_sys::Response, crate::rule_export::ValidationRuleExportError> {
        use wasm_bindgen_futures::JsFuture;

        let resp_value = JsFuture::from(window.fetch_with_str(url))
            .await
            .map_err(|_| {
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "Fetch failed".to_string(),
                )
            })?;

        resp_value.dyn_into().map_err(|_| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Invalid response".to_string(),
            )
        })
    }

    /// Imperative shell: extract text content from browser response
    #[cfg(target_arch = "wasm32")]
    pub(super) async fn extract_text_from_response(
        &self,
        resp: web_sys::Response,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        use wasm_bindgen_futures::JsFuture;

        let text_promise = resp.text().map_err(|_| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Failed to get text".to_string(),
            )
        })?;

        let text_value = JsFuture::from(text_promise).await.map_err(|_| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Failed to read text".to_string(),
            )
        })?;

        text_value.as_string().ok_or_else(|| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Invalid text content".to_string(),
            )
        })
    }

    // Utility methods

    /// Functional core: find index of a rule by ID
    pub(super) fn find_rule_index(
        &self,
        rules: &[crate::advanced::AdvancedValidationRule],
        id: &str,
    ) -> Option<usize> {
        rules.iter().position(|r| r.id == id)
    }
}
