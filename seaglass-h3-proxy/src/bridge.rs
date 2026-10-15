//! Per-request bridge between hyper HTTP/1.1 and h3 streams.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::{Buf, Bytes};
use h3::client::RequestStream;
use h3_iroh::{BidiStream as H3BidiStream, OpenStreams};
use http::request::Parts;
use http_body::Frame;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, StatusCode};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::connection::ConnectionPool;
use crate::policy::{classify_proxy_failure, plan_proxy_uri, ProxyUriFacts};

const MEBIBYTE_BYTES: usize = 1_048_576;

/// Tiger Style: max response body bytes before killing the h3 stream.
const MAX_RESPONSE_BODY_BYTES: usize = 256_usize.saturating_mul(MEBIBYTE_BYTES);

/// Tiger Style: channel depth for streaming body chunks (backpressure).
const BODY_CHANNEL_DEPTH: usize = 32;

/// Tiger Style: max request body we'll collect before rejecting (16 MB).
const MAX_REQUEST_BODY_BYTES: usize = 16_usize.saturating_mul(MEBIBYTE_BYTES);

/// Body type returned to hyper.
pub type ProxyBody = http_body_util::Either<Full<Bytes>, StreamingBody>;
type ProxyRequestStream = RequestStream<H3BidiStream<Bytes>, Bytes>;

/// Streaming response body backed by an mpsc channel.
pub struct StreamingBody {
    rx: mpsc::Receiver<Result<Bytes, StreamingBodyError>>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Debug)]
pub struct StreamingBodyError(String);

impl std::fmt::Display for StreamingBodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StreamingBodyError {}

impl Drop for StreamingBody {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl http_body::Body for StreamingBody {
    type Data = Bytes;
    type Error = StreamingBodyError;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "HTTP Body trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.rx.poll_recv(cx) {
            Poll::Ready(Some(Ok(chunk))) => Poll::Ready(Some(Ok(Frame::data(chunk)))),
            Poll::Ready(Some(Err(e))) => Poll::Ready(Some(Err(e))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

/// Handle one HTTP/1.1 request by forwarding it over h3.
pub async fn handle_request(
    pool: Arc<ConnectionPool>,
    req: Request<hyper::body::Incoming>,
) -> Result<Response<ProxyBody>, Infallible> {
    match forward_request(&pool, req).await {
        Ok(resp) => Ok(resp),
        Err(e) => {
            let message = e.to_string();
            let failure = classify_proxy_failure(&message);
            warn!(error = %message, ?failure, "proxy request failed");
            Ok(bad_gateway(&message))
        }
    }
}

/// Forward a single request through the h3 connection.
async fn forward_request(
    pool: &ConnectionPool,
    req: Request<hyper::body::Incoming>,
) -> anyhow::Result<Response<ProxyBody>> {
    let (parts, body) = req.into_parts();
    let method = parts.method.clone();
    let uri = build_proxy_uri(&parts)?;
    let has_body = !matches!(method, hyper::Method::GET | hyper::Method::HEAD);

    debug_assert!(
        uri.starts_with("https://"),
        "proxy URI should stay absolute"
    );
    debug_assert!(!uri.is_empty(), "proxy URI should not be empty");
    debug!(%method, %uri, "forwarding request");

    let (mut sender, timeout) = pool
        .get_sender()
        .await
        .map_err(|err| anyhow::anyhow!("failed to get h3 connection: {err}"))?;
    let h3_req = build_h3_request(method, &uri, &parts.headers)?;
    let mut stream = send_h3_request(pool, &mut sender, timeout, h3_req).await?;

    if has_body {
        send_request_body(&mut stream, body).await?;
    }
    stream.finish().await?;

    let h3_resp = stream.recv_response().await?;
    debug_assert!(
        h3_resp.status().as_u16() >= 100,
        "response status should be valid"
    );
    debug_assert!(
        h3_resp.status().as_u16() < 600,
        "response status should be valid"
    );
    debug!(status = %h3_resp.status(), "received h3 response");

    let mut resp_builder = Response::builder().status(h3_resp.status());
    for (name, value) in h3_resp.headers() {
        resp_builder = resp_builder.header(name, value);
    }

    let body = spawn_response_body_stream(stream);
    Ok(resp_builder.body(http_body_util::Either::Right(body))?)
}

fn build_proxy_uri(parts: &Parts) -> anyhow::Result<String> {
    let path_and_query = parts
        .uri
        .path_and_query()
        .map(http::uri::PathAndQuery::as_str);
    let authority = parts
        .headers
        .get("host")
        .and_then(|value| value.to_str().ok());
    Ok(plan_proxy_uri(ProxyUriFacts {
        path_and_query,
        authority,
    })?)
}

fn build_h3_request(
    method: hyper::Method,
    uri: &str,
    headers: &http::HeaderMap,
) -> anyhow::Result<http::Request<()>> {
    let mut builder = http::Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        if crate::policy::should_forward_header(name.as_str()) {
            builder = builder.header(name, value);
        }
    }
    Ok(builder.body(())?)
}

async fn send_h3_request(
    pool: &ConnectionPool,
    sender: &mut h3::client::SendRequest<OpenStreams, Bytes>,
    timeout: std::time::Duration,
    request: http::Request<()>,
) -> anyhow::Result<ProxyRequestStream> {
    match tokio::time::timeout(timeout, sender.send_request(request)).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(err)) => {
            pool.invalidate().await;
            Err(anyhow::anyhow!("h3 send_request failed: {err}"))
        }
        Err(_) => {
            pool.invalidate().await;
            Err(anyhow::anyhow!("h3 send_request timed out"))
        }
    }
}

async fn send_request_body(
    stream: &mut ProxyRequestStream,
    body: hyper::body::Incoming,
) -> anyhow::Result<()> {
    let collected = body
        .collect()
        .await
        .map_err(|err| anyhow::anyhow!("read request body: {err}"))?;
    let body_bytes = collected.to_bytes();
    if body_bytes.len() > MAX_REQUEST_BODY_BYTES {
        return Err(anyhow::anyhow!(
            "request body exceeds {MAX_REQUEST_BODY_BYTES} bytes"
        ));
    }
    if body_bytes.is_empty() {
        return Ok(());
    }

    stream
        .send_data(body_bytes)
        .await
        .map_err(|err| anyhow::anyhow!("send request body: {err}"))
}

fn spawn_response_body_stream(mut stream: ProxyRequestStream) -> StreamingBody {
    let (tx, rx) = mpsc::channel(BODY_CHANNEL_DEPTH);
    let task = tokio::spawn(async move {
        forward_response_body(&mut stream, tx).await;
    });
    StreamingBody { rx, task }
}

async fn forward_response_body(
    stream: &mut ProxyRequestStream,
    tx: mpsc::Sender<Result<Bytes, StreamingBodyError>>,
) {
    debug_assert!(
        MAX_RESPONSE_BODY_BYTES > 0,
        "response body limit should be positive"
    );
    debug_assert!(
        BODY_CHANNEL_DEPTH > 0,
        "response body channel depth should be positive"
    );

    let mut total_bytes: usize = 0;
    let mut recv_result = stream.recv_data().await;

    while let Ok(Some(chunk)) = recv_result {
        let data = Bytes::copy_from_slice(chunk.chunk());
        total_bytes = total_bytes.saturating_add(data.len());
        if total_bytes > MAX_RESPONSE_BODY_BYTES {
            send_stream_error(
                &tx,
                StreamingBodyError(format!(
                    "response body exceeds {MAX_RESPONSE_BODY_BYTES} bytes"
                )),
            )
            .await;
            stream.stop_sending(h3::error::Code::H3_EXCESSIVE_LOAD);
            return;
        }
        if tx.send(Ok(data)).await.is_err() {
            stream.stop_sending(h3::error::Code::H3_REQUEST_CANCELLED);
            return;
        }
        recv_result = stream.recv_data().await;
    }

    if let Err(err) = recv_result {
        send_stream_error(&tx, StreamingBodyError(format!("h3 recv_data: {err}"))).await;
    }
}

async fn send_stream_error(
    tx: &mpsc::Sender<Result<Bytes, StreamingBodyError>>,
    error: StreamingBodyError,
) {
    if tx.send(Err(error)).await.is_err() {
        warn!("stream body receiver dropped before proxy error reached caller");
    }
}

/// Return a 502 Bad Gateway response.
fn bad_gateway(msg: &str) -> Response<ProxyBody> {
    let body = Full::new(Bytes::from(msg.to_string()));
    Response::builder()
        .status(StatusCode::BAD_GATEWAY)
        .header("content-type", "text/plain")
        .body(http_body_util::Either::Left(body))
        .unwrap_or_else(|_| {
            Response::new(http_body_util::Either::Left(Full::new(Bytes::from(
                "bad gateway",
            ))))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::ProxyFailureKind;
    use http::HeaderValue;
    use http_body_util::BodyExt;

    const HOST_HEADER: &str = "host";
    const CONNECTION_HEADER: &str = "connection";
    const TRANSFER_ENCODING_HEADER: &str = "transfer-encoding";
    const CUSTOM_HEADER: &str = "x-seaglass-trace";
    const CONTENT_TYPE_HEADER: &str = "content-type";
    const HOST_VALUE: &str = "proxy.example.test";
    const CUSTOM_VALUE: &str = "trace-123";
    const CONNECTION_VALUE: &str = "keep-alive";
    const CHUNKED_VALUE: &str = "chunked";
    const PATH_WITH_QUERY: &str = "/run?mode=smoke";
    const EXPECTED_PROXY_URI: &str = "https://proxy.example.test/run?mode=smoke";
    const EXPECTED_LOCALHOST_URI: &str = "https://localhost/run?mode=smoke";
    const INVALID_URI: &str = "not a valid uri";
    const BAD_GATEWAY_MESSAGE: &str = "upstream timed out";
    const TEXT_PLAIN: &str = "text/plain";
    const SEND_TIMEOUT_MESSAGE: &str = "h3 send_request timed out";
    const CONNECT_TIMEOUT_MESSAGE: &str = "failed to get h3 connection: connection timed out";
    const POOL_EXHAUSTED_MESSAGE: &str = "failed to get h3 connection: pool exhausted";
    const UPSTREAM_RESET_MESSAGE: &str = "h3 send_request failed: reset by peer";

    type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    #[test]
    fn build_proxy_uri_preserves_host_path_and_query() -> TestResult {
        let parts = request_parts_with_host(PATH_WITH_QUERY, Some(HOST_VALUE))?;
        let uri = build_proxy_uri(&parts)?;
        assert_eq!(uri, EXPECTED_PROXY_URI);
        Ok(())
    }

    #[test]
    fn build_proxy_uri_falls_back_to_localhost_without_host() -> TestResult {
        let parts = request_parts_with_host(PATH_WITH_QUERY, None)?;
        let uri = build_proxy_uri(&parts)?;
        assert_eq!(uri, EXPECTED_LOCALHOST_URI);
        Ok(())
    }

    #[test]
    fn build_h3_request_filters_hop_by_hop_headers() -> TestResult {
        let mut headers = http::HeaderMap::new();
        headers.insert(HOST_HEADER, HeaderValue::from_static(HOST_VALUE));
        headers.insert(
            CONNECTION_HEADER,
            HeaderValue::from_static(CONNECTION_VALUE),
        );
        headers.insert(
            TRANSFER_ENCODING_HEADER,
            HeaderValue::from_static(CHUNKED_VALUE),
        );
        headers.insert(CUSTOM_HEADER, HeaderValue::from_static(CUSTOM_VALUE));

        let request = build_h3_request(hyper::Method::POST, EXPECTED_PROXY_URI, &headers)?;
        assert_eq!(request.method(), hyper::Method::POST);
        assert_eq!(request.uri().to_string(), EXPECTED_PROXY_URI);
        assert!(request.headers().get(HOST_HEADER).is_none());
        assert!(request.headers().get(CONNECTION_HEADER).is_none());
        assert!(request.headers().get(TRANSFER_ENCODING_HEADER).is_none());
        assert_eq!(
            request.headers().get(CUSTOM_HEADER),
            Some(&HeaderValue::from_static(CUSTOM_VALUE))
        );
        Ok(())
    }

    #[test]
    fn build_h3_request_rejects_invalid_uri() {
        let headers = http::HeaderMap::new();
        let result = build_h3_request(hyper::Method::GET, INVALID_URI, &headers);
        assert!(result.is_err());
    }

    #[test]
    fn proxy_failure_classification_covers_timeout_pool_and_upstream() {
        assert_eq!(
            classify_proxy_failure(SEND_TIMEOUT_MESSAGE),
            ProxyFailureKind::Timeout
        );
        assert_eq!(
            classify_proxy_failure(CONNECT_TIMEOUT_MESSAGE),
            ProxyFailureKind::Timeout
        );
        assert_eq!(
            classify_proxy_failure(POOL_EXHAUSTED_MESSAGE),
            ProxyFailureKind::PoolExhausted
        );
        assert_eq!(
            classify_proxy_failure(UPSTREAM_RESET_MESSAGE),
            ProxyFailureKind::Upstream
        );
    }

    #[tokio::test]
    async fn bad_gateway_response_has_status_content_type_and_message() -> TestResult {
        let response = bad_gateway(BAD_GATEWAY_MESSAGE);
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(
            response.headers().get(CONTENT_TYPE_HEADER),
            Some(&HeaderValue::from_static(TEXT_PLAIN))
        );
        let body = response.into_body().collect().await?.to_bytes();
        assert_eq!(body, Bytes::from_static(BAD_GATEWAY_MESSAGE.as_bytes()));
        Ok(())
    }

    fn request_parts_with_host(
        uri: &str,
        host: Option<&str>,
    ) -> Result<Parts, Box<dyn std::error::Error + Send + Sync>> {
        let mut builder = http::Request::builder().uri(uri);
        if let Some(host) = host {
            builder = builder.header(HOST_HEADER, host);
        }
        let (parts, ()) = builder.body(())?.into_parts();
        Ok(parts)
    }
}
