//! Support for an axum server.

use anyhow::Result;
use axum::Router;
use bytes::{Buf, Bytes};
use h3::{quic::BidiStream, server::RequestStream};
use http::{Request, Response, StatusCode, Version};
use http_body_util::BodyExt;
use iroh::Endpoint;
use tokio::task::JoinSet;
use tower::Service;
use tracing::{debug, error, info_span, trace, warn, Instrument};

pub const ALPN: &[u8] = b"iroh+h3";

const MAX_CONCURRENT_CONNECTIONS: usize = 256;
const MAX_CONCURRENT_REQUESTS_PER_CONNECTION: usize = 128;
const MAX_REQUEST_BODY_BYTES: usize = 16_777_216;

/// Serves an axum router over iroh using the h3 protocol.
///
/// This implementation is not production ready.  E.g. it copies the entire requests and
/// responses in memory.  It serves more as an example.
pub async fn serve(endpoint: Endpoint, router: axum::Router) -> Result<()> {
    debug_assert!(MAX_CONCURRENT_CONNECTIONS > 0);
    debug_assert!(MAX_CONCURRENT_REQUESTS_PER_CONNECTION > 0);
    endpoint.set_alpns(vec![ALPN.to_vec()]);
    let mut connections = JoinSet::new();
    while let Some(incoming) = endpoint.accept().await {
        trace!("accepting connection");
        while connections.len() >= MAX_CONCURRENT_CONNECTIONS {
            if connections.join_next().await.is_none() {
                break;
            }
        }
        let router = router.clone();
        connections.spawn(
            async move {
                if let Err(err) = accept_connection(incoming, router).await {
                    warn!("error accepting connection: {err:#}");
                }
            }
            .instrument(info_span!("h3-connection")),
        );
    }
    endpoint.close().await;
    drain_join_set(connections).await;
    Ok(())
}

async fn accept_connection(incoming: iroh::endpoint::Incoming, router: Router) -> Result<()> {
    let conn = incoming.await?;
    handle_connection(conn, router).await
}

async fn drain_join_set(mut tasks: JoinSet<()>) {
    while tasks.join_next().await.is_some() {}
}

fn append_request_body_chunk(body: &mut Vec<u8>, chunk: &[u8], limit_bytes: usize) -> Result<()> {
    let new_len = body
        .len()
        .checked_add(chunk.len())
        .ok_or_else(|| anyhow::anyhow!("request body size overflow"))?;
    if new_len > limit_bytes {
        return Err(anyhow::anyhow!(
            "request body exceeds limit of {limit_bytes} bytes"
        ));
    }
    body.extend_from_slice(chunk);
    Ok(())
}

async fn send_payload_too_large_response<T>(mut stream: RequestStream<T, Bytes>) -> Result<()>
where
    T: BidiStream<Bytes>,
{
    let response = Response::builder()
        .status(StatusCode::PAYLOAD_TOO_LARGE)
        .version(Version::HTTP_3)
        .body(())?;
    stream.send_response(response).await?;
    Ok(stream.finish().await?)
}

/// Handles an established iroh connection as an HTTP/3 axum connection.
pub async fn handle_connection(conn: iroh::endpoint::Connection, router: Router) -> Result<()> {
    debug!("new connection established");
    let conn = crate::Connection::new(conn);
    let mut conn = h3::server::Connection::new(conn).await?;
    let mut requests = JoinSet::new();
    let mut should_continue = true;
    debug_assert!(should_continue, "connection loop should start active");

    while should_continue {
        while requests.len() >= MAX_CONCURRENT_REQUESTS_PER_CONNECTION {
            if requests.join_next().await.is_none() {
                break;
            }
        }
        match conn.accept().await {
            Ok(Some(req_resolver)) => match req_resolver.resolve_request().await {
                Ok((req, stream)) => {
                    let router = router.clone();
                    requests.spawn(
                        async move {
                            if let Err(err) = handle_request(req, stream, router.clone()).await {
                                warn!("handling request failed: {err}");
                            }
                        }
                        .instrument(info_span!("h3-request")),
                    );
                }
                Err(err) => {
                    error!("stream error: {err}");
                }
            },
            Ok(None) => {
                should_continue = false;
            }
            Err(err) => {
                error!("connection error: {err}");
                should_continue = false;
            }
        }
    }
    drain_join_set(requests).await;
    debug_assert!(
        !should_continue,
        "connection loop should exit only after end-of-stream or error"
    );
    Ok(())
}

/// Handles a single request, buffering the entire request.
async fn handle_request<T>(
    req: Request<()>,
    mut stream: RequestStream<T, Bytes>,
    mut tower_service: Router,
) -> Result<()>
where
    T: BidiStream<Bytes>,
{
    debug!("new request: {:#?}", req);
    debug_assert_eq!(
        req.version(),
        Version::HTTP_3,
        "h3 requests should arrive with HTTP/3"
    );
    debug_assert!(
        !req.method().as_str().is_empty(),
        "request method should not be empty"
    );
    // TODO: This adapter still materializes bounded request bodies for axum.
    let mut body = vec![];
    while let Ok(Some(data)) = stream.recv_data().await {
        if append_request_body_chunk(&mut body, data.chunk(), MAX_REQUEST_BODY_BYTES).is_err() {
            return send_payload_too_large_response(stream).await;
        }
    }
    let body = http_body_util::Full::new(Bytes::from(body));

    let mut builder = axum::extract::Request::builder()
        .version(req.version())
        .uri(req.uri())
        .method(req.method());
    let request_headers = builder
        .headers_mut()
        .ok_or_else(|| anyhow::anyhow!("request builder headers unavailable"))?;
    *request_headers = req.headers().clone();
    let req = builder.body(body)?;

    // Call Service
    let res = tower_service.call(req).await?;

    let mut builder = Response::builder()
        .status(res.status())
        .version(Version::HTTP_3);
    let response_headers = builder
        .headers_mut()
        .ok_or_else(|| anyhow::anyhow!("response builder headers unavailable"))?;
    *response_headers = res.headers().clone();
    let response = builder.body(())?;
    debug_assert_eq!(
        response.version(),
        Version::HTTP_3,
        "h3 responses should be sent as HTTP/3"
    );

    stream.send_response(response).await?;

    // send response body and trailers
    let mut buf = res.into_body().into_data_stream();
    while let Some(chunk) = buf.frame().await {
        match chunk {
            Ok(frame) => {
                if frame.is_data() {
                    let data = frame.into_data().map_err(|_| {
                        anyhow::anyhow!("body frame flagged as data but had no data payload")
                    })?;
                    stream.send_data(data).await?;
                } else if frame.is_trailers() {
                    let trailers = frame.into_trailers().map_err(|_| {
                        anyhow::anyhow!(
                            "body frame flagged as trailers but had no trailers payload"
                        )
                    })?;
                    stream.send_trailers(trailers).await?;
                }
            }
            Err(err) => {
                warn!("Failed to read frame from response body stream: {err:#}");
            }
        }
    }
    trace!("done");
    Ok(stream.finish().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_body_append_allows_exact_limit() {
        let mut body = b"abc".to_vec();

        append_request_body_chunk(&mut body, b"def", 6).expect("chunk fits limit");

        assert_eq!(body, b"abcdef");
    }

    #[test]
    fn request_body_append_rejects_oversized_chunk_without_mutating_body() {
        let mut body = b"abc".to_vec();
        let error = append_request_body_chunk(&mut body, b"defg", 6)
            .expect_err("oversized chunk is rejected");

        assert!(error.to_string().contains("request body exceeds limit"));
        assert_eq!(body, b"abc");
    }

    #[test]
    fn lifecycle_limits_are_nonzero() {
        assert!(MAX_CONCURRENT_CONNECTIONS > 0);
        assert!(MAX_CONCURRENT_REQUESTS_PER_CONNECTION > 0);
        assert!(MAX_REQUEST_BODY_BYTES > 0);
    }
}
