//! Browser `fetch` transport and response header extraction for daemon offload routes.

pub(super) struct PostJsonRequest<'a> {
    pub url: &'a str,
    pub json_body: &'a str,
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn send_post_json(
    req: PostJsonRequest<'_>,
) -> Result<(String, super::bridge::OffloadResponseHeaders), super::bridge::OffloadClientError> {
    use wasm_bindgen::JsCast;

    debug_assert_ne!(req.url, "");
    debug_assert_ne!(req.json_body, "");
    let window = web_sys::window().ok_or_else(|| super::bridge::OffloadClientError::Transport {
        reason: "browser window unavailable".to_string(),
    })?;
    let opts = web_sys::RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(web_sys::RequestMode::Cors);
    let headers =
        web_sys::Headers::new().map_err(|err| super::bridge::OffloadClientError::Transport {
            reason: format!("failed to allocate HTTP headers: {err:?}"),
        })?;
    headers.set("Accept", "application/json").map_err(|err| {
        super::bridge::OffloadClientError::Transport {
            reason: format!("failed to set Accept header: {err:?}"),
        }
    })?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|err| super::bridge::OffloadClientError::Transport {
            reason: format!("failed to set Content-Type header: {err:?}"),
        })?;
    opts.set_headers(&headers);
    opts.set_body(&wasm_bindgen::JsValue::from_str(req.json_body));

    let request = web_sys::Request::new_with_str_and_init(req.url, &opts).map_err(|err| {
        super::bridge::OffloadClientError::Transport {
            reason: format!("failed to build HTTP request: {err:?}"),
        }
    })?;
    let response_value = wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|err| super::bridge::OffloadClientError::Transport {
            reason: format!("daemon offload fetch failed: {err:?}"),
        })?;
    let response: web_sys::Response =
        response_value
            .dyn_into()
            .map_err(|err| super::bridge::OffloadClientError::Transport {
                reason: format!("unexpected fetch response type: {err:?}"),
            })?;
    let extracted = extract_response_headers(&response);
    let text_promise =
        response
            .text()
            .map_err(|err| super::bridge::OffloadClientError::Transport {
                reason: format!("failed to read response body: {err:?}"),
            })?;
    let text_value = wasm_bindgen_futures::JsFuture::from(text_promise)
        .await
        .map_err(|err| super::bridge::OffloadClientError::Transport {
            reason: format!("failed awaiting response body: {err:?}"),
        })?;
    let text = text_value.as_string().unwrap_or_default();
    if !response.ok() {
        return Err(super::bridge::OffloadClientError::HttpStatus {
            status: response.status(),
            body: text,
        });
    }
    Ok((text, extracted))
}

#[cfg(target_arch = "wasm32")]
fn extract_response_headers(response: &web_sys::Response) -> super::bridge::OffloadResponseHeaders {
    let hdrs = response.headers();
    let receipt_digest_b3 = hdrs
        .get("X-Seaglass-Receipt-Digest")
        .ok()
        .flatten()
        .filter(|value| !value.is_empty());
    let rows_out = hdrs
        .get("X-Seaglass-Rows-Out")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u64>().ok());
    let out_of_core_active = hdrs
        .get("X-Seaglass-Out-Of-Core-Active")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<bool>().ok());
    let chunks_processed = hdrs
        .get("X-Seaglass-Chunks-Processed")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u64>().ok());
    super::bridge::OffloadResponseHeaders {
        receipt_digest_b3,
        rows_out,
        out_of_core_active,
        chunks_processed,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn send_post_json(
    req: PostJsonRequest<'_>,
) -> Result<(String, super::bridge::OffloadResponseHeaders), super::bridge::OffloadClientError> {
    let _ = (req.url, req.json_body);
    Err(super::bridge::OffloadClientError::Transport {
        reason: "browser fetch transport is only available on wasm32 targets".to_string(),
    })
}
