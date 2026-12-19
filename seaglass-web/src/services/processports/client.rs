//! URL builder, JSON codecs, and browser `fetch` bridge for daemon process-port routes.

use super::dto::{
    DaemonAttachRequestDto, DaemonDetachResponseDto, DaemonDiscoverProcessPortsResponseDto,
    DaemonLivePreviewRequestDto, DaemonLivePreviewResponseDto, DaemonProviderCatalogDto,
    DaemonReloadProcessPortsResponseDto,
};

/// Default daemon origin used by Web Studio when no override is configured.
pub const DEFAULT_DAEMON_BASE_URL: &str = "http://127.0.0.1:8081";

/// Errors produced when communicating with the Seaglass daemon process-port routes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DaemonProcessPortClientError {
    #[error("invalid daemon base URL: {reason}")]
    InvalidUrl { reason: String },
    #[error("daemon transport unavailable: {reason}")]
    Transport { reason: String },
    #[error("daemon returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("failed to decode daemon JSON payload: {reason}")]
    Decode { reason: String },
}

/// Build a canonical daemon endpoint URL, rejecting empty or non-HTTP(S) base URLs.
pub fn build_endpoint_url(
    base_url: &str,
    route: &str,
) -> Result<String, DaemonProcessPortClientError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(DaemonProcessPortClientError::InvalidUrl {
            reason: "base URL must start with http:// or https://".to_string(),
        });
    }
    let normalized_route = if route.starts_with('/') {
        route.to_string()
    } else {
        format!("/{route}")
    };
    Ok(format!("{trimmed}{normalized_route}"))
}

/// Decode a `GET /process-ports` or `POST /process-ports/attach` JSON payload.
pub fn decode_catalog_response(
    json_text: &str,
) -> Result<DaemonProviderCatalogDto, DaemonProcessPortClientError> {
    serde_json::from_str(json_text).map_err(|error| DaemonProcessPortClientError::Decode {
        reason: error.to_string(),
    })
}

/// Decode a `DELETE /process-ports` JSON payload.
pub fn decode_detach_response(
    json_text: &str,
) -> Result<DaemonDetachResponseDto, DaemonProcessPortClientError> {
    serde_json::from_str(json_text).map_err(|error| DaemonProcessPortClientError::Decode {
        reason: error.to_string(),
    })
}

/// Decode a `POST /preview` JSON payload.
pub fn decode_preview_response(
    json_text: &str,
) -> Result<DaemonLivePreviewResponseDto, DaemonProcessPortClientError> {
    serde_json::from_str(json_text).map_err(|error| DaemonProcessPortClientError::Decode {
        reason: error.to_string(),
    })
}

/// Decode a `GET /process-ports/discover` JSON payload.
pub fn decode_discover_response(
    json_text: &str,
) -> Result<DaemonDiscoverProcessPortsResponseDto, DaemonProcessPortClientError> {
    serde_json::from_str(json_text).map_err(|error| DaemonProcessPortClientError::Decode {
        reason: error.to_string(),
    })
}

/// Decode a `POST /process-ports/reload` JSON payload.
pub fn decode_reload_response(
    json_text: &str,
) -> Result<DaemonReloadProcessPortsResponseDto, DaemonProcessPortClientError> {
    serde_json::from_str(json_text).map_err(|error| DaemonProcessPortClientError::Decode {
        reason: error.to_string(),
    })
}

/// Fetch attached process-port providers via `GET /process-ports`.
pub async fn fetch_process_ports(
    base_url: &str,
) -> Result<DaemonProviderCatalogDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/process-ports")?;
    let body = send_json_request("GET", &url, None).await?;
    decode_catalog_response(&body)
}

/// Attach host-authorized process-port config paths via `POST /process-ports/attach`.
pub async fn attach_process_ports(
    base_url: &str,
    request: &DaemonAttachRequestDto,
) -> Result<DaemonProviderCatalogDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/process-ports/attach")?;
    let payload =
        serde_json::to_string(request).map_err(|error| DaemonProcessPortClientError::Decode {
            reason: error.to_string(),
        })?;
    let body = send_json_request("POST", &url, Some(&payload)).await?;
    decode_catalog_response(&body)
}

/// Detach active process ports via `DELETE /process-ports`.
pub async fn detach_process_ports(
    base_url: &str,
) -> Result<DaemonDetachResponseDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/process-ports")?;
    let body = send_json_request("DELETE", &url, None).await?;
    decode_detach_response(&body)
}

/// Run a live preview via `POST /preview`.
pub async fn evaluate_live_preview(
    base_url: &str,
    request: &DaemonLivePreviewRequestDto,
) -> Result<DaemonLivePreviewResponseDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/preview")?;
    let payload =
        serde_json::to_string(request).map_err(|error| DaemonProcessPortClientError::Decode {
            reason: error.to_string(),
        })?;
    let body = send_json_request("POST", &url, Some(&payload)).await?;
    decode_preview_response(&body)
}

/// Discover host-authorized process-port descriptors and live attestation via `GET /process-ports/discover`.
pub async fn discover_process_ports(
    base_url: &str,
) -> Result<DaemonDiscoverProcessPortsResponseDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/process-ports/discover")?;
    let body = send_json_request("GET", &url, None).await?;
    decode_discover_response(&body)
}

/// Atomically hot-reload host-authorized process ports via `POST /process-ports/reload`.
pub async fn reload_process_ports(
    base_url: &str,
) -> Result<DaemonReloadProcessPortsResponseDto, DaemonProcessPortClientError> {
    let url = build_endpoint_url(base_url, "/process-ports/reload")?;
    let body = send_json_request("POST", &url, None).await?;
    decode_reload_response(&body)
}

#[cfg(target_arch = "wasm32")]
async fn send_json_request(
    method: &str,
    url: &str,
    body: Option<&str>,
) -> Result<String, DaemonProcessPortClientError> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().ok_or_else(|| DaemonProcessPortClientError::Transport {
        reason: "browser window unavailable".to_string(),
    })?;
    let opts = web_sys::RequestInit::new();
    opts.set_method(method);
    opts.set_mode(web_sys::RequestMode::Cors);
    let headers =
        web_sys::Headers::new().map_err(|err| DaemonProcessPortClientError::Transport {
            reason: format!("failed to allocate HTTP headers: {err:?}"),
        })?;
    headers.set("Accept", "application/json").map_err(|err| {
        DaemonProcessPortClientError::Transport {
            reason: format!("failed to set Accept header: {err:?}"),
        }
    })?;
    if let Some(json_body) = body {
        headers
            .set("Content-Type", "application/json")
            .map_err(|err| DaemonProcessPortClientError::Transport {
                reason: format!("failed to set Content-Type header: {err:?}"),
            })?;
        opts.set_body(&wasm_bindgen::JsValue::from_str(json_body));
    }
    opts.set_headers(&headers);
    let request = web_sys::Request::new_with_str_and_init(url, &opts).map_err(|err| {
        DaemonProcessPortClientError::Transport {
            reason: format!("failed to build HTTP request: {err:?}"),
        }
    })?;
    let response_value = wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|err| DaemonProcessPortClientError::Transport {
            reason: format!("daemon fetch failed: {err:?}"),
        })?;
    let response: web_sys::Response =
        response_value
            .dyn_into()
            .map_err(|err| DaemonProcessPortClientError::Transport {
                reason: format!("unexpected fetch response type: {err:?}"),
            })?;
    let text_promise = response
        .text()
        .map_err(|err| DaemonProcessPortClientError::Transport {
            reason: format!("failed to read response body: {err:?}"),
        })?;
    let text_value = wasm_bindgen_futures::JsFuture::from(text_promise)
        .await
        .map_err(|err| DaemonProcessPortClientError::Transport {
            reason: format!("failed awaiting response body: {err:?}"),
        })?;
    let text = text_value.as_string().unwrap_or_default();
    if !response.ok() {
        return Err(DaemonProcessPortClientError::HttpStatus {
            status: response.status(),
            body: text,
        });
    }
    Ok(text)
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_json_request(
    _method: &str,
    _url: &str,
    _body: Option<&str>,
) -> Result<String, DaemonProcessPortClientError> {
    Err(DaemonProcessPortClientError::Transport {
        reason: "browser fetch transport is only available on wasm32 targets".to_string(),
    })
}
