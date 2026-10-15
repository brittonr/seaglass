use super::*;

impl ValidationRuleExportService {
    // File operation helpers

    /// Imperative shell: write content to file on disk
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn write_file(
        &self,
        content: &str,
        file_path: &str,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        std::fs::write(file_path, content).map_err(|e| {
            crate::rule_export::ValidationRuleExportError::FileOperation(e.to_string())
        })
    }

    /// Imperative shell: trigger browser download of exported content
    #[cfg(target_arch = "wasm32")]
    pub(super) fn download_file(
        &self,
        content: &str,
        filename: &str,
        format: crate::rule_export::ExportFormat,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        let window = self.get_window()?;
        let document = self.get_document(&window)?;
        let blob = self.create_blob(content, format)?;
        let url = self.create_object_url(&blob)?;

        self.trigger_download(&document, &url, filename)?;
        self.cleanup_url(&url)?;

        Ok(())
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

    /// Imperative shell: get browser document object
    #[cfg(target_arch = "wasm32")]
    pub(super) fn get_document(
        &self,
        window: &web_sys::Window,
    ) -> Result<web_sys::Document, crate::rule_export::ValidationRuleExportError> {
        window.document().ok_or_else(|| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "No document object".to_string(),
            )
        })
    }

    /// Imperative shell: create a browser Blob from content
    #[cfg(target_arch = "wasm32")]
    pub(super) fn create_blob(
        &self,
        content: &str,
        format: crate::rule_export::ExportFormat,
    ) -> Result<web_sys::Blob, crate::rule_export::ValidationRuleExportError> {
        let array = js_sys::Uint8Array::new_with_length(content.len() as u32);
        array.copy_from(content.as_bytes());

        let blob_parts = js_sys::Array::new();
        blob_parts.push(&array);

        let blob_options = web_sys::BlobPropertyBag::new();
        blob_options.set_type(format.content_type());

        web_sys::Blob::new_with_u8_array_sequence_and_options(&blob_parts, &blob_options).map_err(
            |_| {
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "Failed to create blob".to_string(),
                )
            },
        )
    }

    /// Imperative shell: create a browser object URL from a Blob
    #[cfg(target_arch = "wasm32")]
    pub(super) fn create_object_url(
        &self,
        blob: &web_sys::Blob,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        web_sys::Url::create_object_url_with_blob(blob).map_err(|_| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Failed to create object URL".to_string(),
            )
        })
    }

    /// Imperative shell: trigger a download via anchor element click
    #[cfg(target_arch = "wasm32")]
    pub(super) fn trigger_download(
        &self,
        document: &web_sys::Document,
        url: &str,
        filename: &str,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        let anchor = document
            .create_element("a")
            .map_err(|_| {
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "Failed to create anchor".to_string(),
                )
            })?
            .dyn_into::<web_sys::HtmlAnchorElement>()
            .map_err(|_| {
                crate::rule_export::ValidationRuleExportError::FileOperation(
                    "Failed to cast to anchor".to_string(),
                )
            })?;

        anchor.set_href(url);
        anchor.set_download(filename);
        anchor.click();

        Ok(())
    }

    /// Imperative shell: revoke browser object URL to free memory
    #[cfg(target_arch = "wasm32")]
    pub(super) fn cleanup_url(
        &self,
        url: &str,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        web_sys::Url::revoke_object_url(url).map_err(|_| {
            crate::rule_export::ValidationRuleExportError::FileOperation(
                "Failed to revoke URL".to_string(),
            )
        })
    }

    // Utility methods

    /// Functional core: generate file path for a collection export
    pub(super) fn generate_collection_path(
        &self,
        base_path: &str,
        collection_name: &str,
        options: &crate::rule_export::ExportOptions,
    ) -> String {
        format!(
            "{}_{}.{}",
            base_path,
            collection_name.replace(' ', "_").to_lowercase(),
            options.format.to_extension()
        )
    }

    /// Functional core: create export options for a named collection
    pub(super) fn create_collection_options(
        &self,
        options: &crate::rule_export::ExportOptions,
        collection_name: &str,
    ) -> crate::rule_export::ExportOptions {
        let mut collection_options = options.clone();
        collection_options.description = Some(format!("Rules for {collection_name}"));
        collection_options.tags.push(collection_name.to_string());
        collection_options
    }
}
