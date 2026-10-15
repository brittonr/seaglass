//! WASM download shell for the platform adapter.

use seaglass_platform_core::{download::payload::DownloadPayloadPlan, PlatformError};
use wasm_bindgen::JsCast;
use web_sys::{window, Blob, BlobPropertyBag, HtmlAnchorElement, Url};

/// Trigger a browser download for an already-planned payload.
pub fn download_payload(plan: &DownloadPayloadPlan) -> Result<(), PlatformError> {
    let window = window().ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
    let document = window
        .document()
        .ok_or_else(|| PlatformError::WebApi("No document object".to_string()))?;
    let body = document
        .body()
        .ok_or_else(|| PlatformError::WebApi("No body element".to_string()))?;

    let uint8_array = js_sys::Uint8Array::from(plan.bytes.as_slice());
    let array = js_sys::Array::new();
    array.push(&uint8_array);

    let blob_options = BlobPropertyBag::new();
    blob_options.set_type(&plan.mime_type);

    let blob = Blob::new_with_u8_array_sequence_and_options(&array, &blob_options)
        .map_err(|_| PlatformError::WebApi("Failed to create blob".to_string()))?;
    let url = Url::create_object_url_with_blob(&blob)
        .map_err(|_| PlatformError::WebApi("Failed to create object URL".to_string()))?;

    let interaction_result = (|| {
        let link = document
            .create_element("a")
            .map_err(|_| PlatformError::WebApi("Failed to create link element".to_string()))?
            .dyn_into::<HtmlAnchorElement>()
            .map_err(|_| PlatformError::WebApi("Failed to cast to anchor element".to_string()))?;

        link.set_href(&url);
        link.set_download(&plan.safe_filename);
        link.style()
            .set_property("display", "none")
            .map_err(|_| PlatformError::WebApi("Failed to set link style".to_string()))?;

        body.append_child(&link)
            .map_err(|_| PlatformError::WebApi("Failed to append link to body".to_string()))?;
        link.click();
        body.remove_child(&link)
            .map_err(|_| PlatformError::WebApi("Failed to remove link from body".to_string()))?;
        Ok(())
    })();

    let revoke_result = Url::revoke_object_url(&url)
        .map_err(|_| PlatformError::WebApi("Failed to revoke object URL".to_string()));
    crate::download::resolve_browser_cleanup(interaction_result, revoke_result)
}
