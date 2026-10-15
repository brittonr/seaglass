//! Browser file-input compatibility wrappers.
//!
//! Imperative shell: component-facing helpers keep their legacy names while
//! delegating selected-file reading to `browser_file_import`, the typed browser
//! import port. `trigger_file_input` remains a small DOM-click shell helper.

#![allow(dead_code)]

pub use crate::services::browser_file_import::{
    browser_import_size_error, is_within_browser_import_budget,
    DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES, DEFAULT_BROWSER_TEXT_IMPORT_MAX_BYTES,
};
#[cfg(target_arch = "wasm32")]
use crate::services::browser_file_import::{
    read_browser_file_input, BrowserFileInputRequest, BrowserFilePayload,
};
use dioxus::prelude::*;

/// Read the text content of the first file selected in an `<input>` element.
///
/// # Arguments
/// * `element_id` – the DOM `id` of the `<input type="file">` element.
/// * `on_file_name` – callback receiving the file name once available.
/// * `on_text` – callback receiving the file text once read.
/// * `on_error` – callback receiving an error description if anything fails.
///
/// This function must be called from within a `spawn` block because it sets up
/// an asynchronous browser `FileReader` load handler through the shared import
/// port.
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut, unused_variables))]
pub fn read_file_input_text(
    element_id: &str,
    on_file_name: Signal<Option<String>>,
    on_text: Signal<String>,
    on_error: Signal<Option<String>>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let mut success_file_name = on_file_name;
        let mut success_text = on_text;
        let mut success_error = on_error;
        let mut failure_file_name = on_file_name;
        let mut failure_error = on_error;

        read_browser_file_input(
            BrowserFileInputRequest::text(element_id),
            move |payload| match payload {
                BrowserFilePayload::TextFile { file_name, text } => {
                    success_file_name.set(Some(file_name));
                    success_text.set(text);
                    success_error.set(None);
                }
                BrowserFilePayload::PipelineText { .. }
                | BrowserFilePayload::PipelineBinary { .. } => {
                    success_error.set(Some("Unexpected browser import payload".to_string()));
                }
            },
            move |error| {
                if let Some(file_name) = error.file_name() {
                    failure_file_name.set(Some(file_name.to_string()));
                }
                failure_error.set(Some(error.to_string()));
            },
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut on_error = on_error;
        on_error.set(Some("File reading is only supported in WASM".to_string()));
    }
}

/// Read the text content of a file input, delivering the result via an EventHandler.
///
/// Similar to [`read_file_input_text`] but uses an `EventHandler<String>` callback
/// instead of signals. Useful when the parent component passes down a callback prop.
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
pub fn read_file_input_with_callback(element_id: &str, on_content: EventHandler<String>) {
    #[cfg(target_arch = "wasm32")]
    {
        read_browser_file_input(
            BrowserFileInputRequest::text(element_id),
            move |payload| match payload {
                BrowserFilePayload::TextFile { file_name, text } => {
                    tracing::info!("File loaded: {} ({} bytes)", file_name, text.len());
                    on_content.call(text);
                }
                BrowserFilePayload::PipelineText { .. }
                | BrowserFilePayload::PipelineBinary { .. } => {
                    tracing::error!("Unexpected browser import payload for text callback");
                }
            },
            move |error| {
                tracing::warn!("Failed to read browser text file: {error}");
            },
        );
    }
}

/// Programmatically click a hidden file input element by its DOM id.
pub fn trigger_file_input(element_id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use web_sys::HtmlInputElement;
        if let Some(window) = web_sys::window() {
            if let Some(document) = window.document() {
                if let Some(el) = document.get_element_by_id(element_id) {
                    if let Ok(input) = el.dyn_into::<HtmlInputElement>() {
                        input.click();
                    }
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = element_id;
    }
}
