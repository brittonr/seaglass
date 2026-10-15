//! Iroh QUIC connection management with h3 multiplexing.
//!
//! Maintains a single QUIC connection to the target daemon and
//! multiplexes h3 streams over it. Reconnects when the connection drops.

use std::sync::Arc;
use std::time::Duration;

use h3::client::SendRequest;
use h3_iroh::OpenStreams;
use iroh::Endpoint;
use iroh::EndpointAddr;
use tokio::sync::oneshot;
use tokio::sync::Mutex;
use tracing::{debug, info};

/// ALPN used by h3-iroh's axum module.
const ALPN: &[u8] = b"iroh+h3";

/// A live h3 session: the send handle plus a driver shutdown signal.
struct H3Session {
    send_request: SendRequest<OpenStreams, bytes::Bytes>,
    driver_shutdown: oneshot::Sender<()>,
    driver_task: tokio::task::JoinHandle<()>,
}

impl Drop for H3Session {
    fn drop(&mut self) {
        self.driver_task.abort();
    }
}

/// Manages an h3 connection to a single iroh endpoint.
///
/// Each call to `get_sender()` returns a clone of the h3 `SendRequest`
/// handle, which opens a new stream on the existing QUIC connection.
/// If the connection is dead, it reconnects.
pub struct ConnectionPool {
    endpoint: Arc<Endpoint>,
    target: EndpointAddr,
    request_timeout: Duration,
    session: Mutex<Option<H3Session>>,
}

impl ConnectionPool {
    pub fn new(endpoint: Arc<Endpoint>, target: EndpointAddr, request_timeout: Duration) -> Self {
        Self {
            endpoint,
            target,
            request_timeout,
            session: Mutex::new(None),
        }
    }

    /// Get an h3 `SendRequest` handle, connecting if needed.
    pub async fn get_sender(
        &self,
    ) -> anyhow::Result<(SendRequest<OpenStreams, bytes::Bytes>, Duration)> {
        let mut guard = self.session.lock().await;

        // Try the existing session first
        if let Some(session) = guard.as_ref() {
            if !session.driver_shutdown.is_closed() {
                return Ok((session.send_request.clone(), self.request_timeout));
            }
            debug!("h3 connection dead, reconnecting");
        }

        let session = tokio::time::timeout(self.request_timeout, self.try_connect())
            .await
            .map_err(|_| anyhow::anyhow!("connection timed out"))??;

        let sender = session.send_request.clone();
        *guard = Some(session);

        Ok((sender, self.request_timeout))
    }

    /// Invalidate the current connection, forcing reconnect on next use.
    pub async fn invalidate(&self) {
        let mut guard = self.session.lock().await;
        *guard = None;
    }

    /// Close the current h3 session and the underlying iroh endpoint.
    pub async fn close(&self) {
        let mut guard = self.session.lock().await;
        *guard = None;
        self.endpoint.close().await;
    }

    /// Single connection attempt.
    async fn try_connect(&self) -> anyhow::Result<H3Session> {
        let conn = tokio::time::timeout(
            Duration::from_secs(10),
            self.endpoint.connect(self.target.clone(), ALPN),
        )
        .await
        .map_err(|_| anyhow::anyhow!("connection timeout"))??;

        info!(
            target_id = %self.target.id.fmt_short(),
            "connected to iroh endpoint"
        );

        let h3_conn = h3_iroh::Connection::new(conn);
        let (mut driver, send_request) = h3::client::new(h3_conn).await?;

        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let driver_task = tokio::spawn(async move {
            tokio::select! {
                biased;
                _ = shutdown_rx => {}
                err = std::future::poll_fn(|cx| driver.poll_close(cx)) => {
                    debug!(error = %err, "h3 driver closed");
                }
            }
        });

        Ok(H3Session {
            send_request,
            driver_shutdown: shutdown_tx,
            driver_task,
        })
    }
}
