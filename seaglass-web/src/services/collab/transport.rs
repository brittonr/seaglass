//! Browser `fetch` JSON transport for daemon charts, share tickets, and P2P collaboration routes.

pub(super) struct JsonHttpRequest<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub json_body: Option<&'a str>,
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn send_json_request(
    req: JsonHttpRequest<'_>,
) -> Result<String, super::api::ClientError> {
    use wasm_bindgen::JsCast;

    debug_assert_ne!(req.method, "");
    debug_assert_ne!(req.url, "");
    let window = web_sys::window().ok_or_else(|| super::api::ClientError::Transport {
        reason: "browser window unavailable".to_string(),
    })?;
    let opts = web_sys::RequestInit::new();
    opts.set_method(req.method);
    opts.set_mode(web_sys::RequestMode::Cors);
    let headers = web_sys::Headers::new().map_err(|err| super::api::ClientError::Transport {
        reason: format!("failed to allocate HTTP headers: {err:?}"),
    })?;
    headers.set("Accept", "application/json").map_err(|err| {
        super::api::ClientError::Transport {
            reason: format!("failed to set Accept header: {err:?}"),
        }
    })?;
    if let Some(body) = req.json_body {
        headers
            .set("Content-Type", "application/json")
            .map_err(|err| super::api::ClientError::Transport {
                reason: format!("failed to set Content-Type header: {err:?}"),
            })?;
        opts.set_body(&wasm_bindgen::JsValue::from_str(body));
    }
    opts.set_headers(&headers);

    let request = web_sys::Request::new_with_str_and_init(req.url, &opts).map_err(|err| {
        super::api::ClientError::Transport {
            reason: format!("failed to build HTTP request: {err:?}"),
        }
    })?;
    let response_value = wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|err| super::api::ClientError::Transport {
            reason: format!("daemon collab fetch failed: {err:?}"),
        })?;
    let response: web_sys::Response =
        response_value
            .dyn_into()
            .map_err(|err| super::api::ClientError::Transport {
                reason: format!("unexpected fetch response type: {err:?}"),
            })?;
    let text_promise = response
        .text()
        .map_err(|err| super::api::ClientError::Transport {
            reason: format!("failed to read response body: {err:?}"),
        })?;
    let text_value = wasm_bindgen_futures::JsFuture::from(text_promise)
        .await
        .map_err(|err| super::api::ClientError::Transport {
            reason: format!("failed awaiting response body: {err:?}"),
        })?;
    let text = text_value.as_string().unwrap_or_default();
    if !response.ok() {
        return Err(super::api::ClientError::HttpStatus {
            status: response.status(),
            body: text,
        });
    }
    Ok(text)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn send_json_request(
    req: JsonHttpRequest<'_>,
) -> Result<String, super::api::ClientError> {
    let _ = (req.method, req.url, req.json_body);
    Err(super::api::ClientError::Transport {
        reason: "browser fetch transport is only available on wasm32 targets".to_string(),
    })
}
