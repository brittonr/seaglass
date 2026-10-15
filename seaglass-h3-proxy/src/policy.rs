//! Pure proxy request and failure policy.
//!
//! Transport shells gather HTTP/H3 facts, then call these deterministic helpers
//! before touching sockets, streams, connection pools, or async runtimes.

use std::net::SocketAddr;

const DEFAULT_AUTHORITY: &str = "localhost";
const DEFAULT_PATH_AND_QUERY: &str = "/";
const HTTPS_SCHEME_PREFIX: &str = "https://";
const CONNECTION_HEADER: &str = "connection";
const HOST_HEADER: &str = "host";
const TRANSFER_ENCODING_HEADER: &str = "transfer-encoding";
const UPGRADE_HEADER: &str = "upgrade";
const POOL_EXHAUSTED_MARKER: &str = "pool exhausted";
const TIMEOUT_MARKER: &str = "timeout";
const TIMED_OUT_MARKER: &str = "timed out";

/// Valid TCP port number owned by the proxy policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpPort(u16);

impl TcpPort {
    /// Admit a TCP port number from the configuration shell.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }
}

impl std::fmt::Display for TcpPort {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Display trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Explicit facts used to plan the local proxy listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyListenFacts<'a> {
    /// TCP bind address text supplied by config or CLI shell.
    pub bind_addr: &'a str,
    /// TCP listen port number supplied by config or CLI shell.
    pub tcp_port: TcpPort,
}

/// Explicit facts used to construct the upstream proxy URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyUriFacts<'a> {
    /// Request path and optional query string.
    pub path_and_query: Option<&'a str>,
    /// Host/authority supplied by the HTTP shell.
    pub authority: Option<&'a str>,
}

/// Proxy policy failures from deterministic validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyPolicyError {
    /// The caller supplied an invalid listen address or port combination.
    InvalidListenAddress {
        /// Original bind address text.
        bind_addr: String,
        /// Original TCP port number.
        tcp_port: TcpPort,
        /// Parser diagnostic from `SocketAddr`.
        message: String,
    },
    /// The caller supplied an empty authority.
    EmptyAuthority,
}

impl std::fmt::Display for ProxyPolicyError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Display trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidListenAddress {
                bind_addr,
                tcp_port,
                message,
            } => write!(
                f,
                "invalid proxy listen address '{bind_addr}:{tcp_port}': {message}"
            ),
            Self::EmptyAuthority => f.write_str("proxy authority is empty"),
        }
    }
}

impl std::error::Error for ProxyPolicyError {}

/// Classified proxy failure category for logging and future response policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyFailureKind {
    /// Timeout while connecting, sending, or receiving.
    Timeout,
    /// Connection pool did not have capacity.
    PoolExhausted,
    /// Upstream or transport failure not covered by a narrower class.
    Upstream,
}

/// Plan the TCP listener address from explicit configuration facts.
pub fn plan_listen_socket_addr(
    facts: ProxyListenFacts<'_>,
) -> Result<SocketAddr, ProxyPolicyError> {
    let socket_text = format!("{}:{}", facts.bind_addr, facts.tcp_port);
    socket_text
        .parse::<SocketAddr>()
        .map_err(|error| ProxyPolicyError::InvalidListenAddress {
            bind_addr: facts.bind_addr.to_string(),
            tcp_port: facts.tcp_port,
            message: error.to_string(),
        })
}

/// Build an absolute HTTPS URI for the H3 upstream from explicit HTTP facts.
pub fn plan_proxy_uri(facts: ProxyUriFacts<'_>) -> Result<String, ProxyPolicyError> {
    let path = facts.path_and_query.unwrap_or(DEFAULT_PATH_AND_QUERY);
    let authority = facts.authority.unwrap_or(DEFAULT_AUTHORITY);
    if authority.trim().is_empty() {
        return Err(ProxyPolicyError::EmptyAuthority);
    }

    Ok(format!("{HTTPS_SCHEME_PREFIX}{authority}{path}"))
}

/// Return whether an HTTP header should be forwarded to the H3 upstream.
pub fn should_forward_header(name: &str) -> bool {
    !matches!(
        name,
        HOST_HEADER | CONNECTION_HEADER | TRANSFER_ENCODING_HEADER | UPGRADE_HEADER
    )
}

/// Classify a transport/proxy error string into a stable category.
pub fn classify_proxy_failure(message: &str) -> ProxyFailureKind {
    if message.contains(TIMED_OUT_MARKER) || message.contains(TIMEOUT_MARKER) {
        return ProxyFailureKind::Timeout;
    }
    if message.contains(POOL_EXHAUSTED_MARKER) {
        return ProxyFailureKind::PoolExhausted;
    }
    ProxyFailureKind::Upstream
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONNECTION_HEADER_VALUE: &str = "connection";
    const CUSTOM_HEADER_VALUE: &str = "x-seaglass-trace";
    const EMPTY_AUTHORITY: &str = "";
    const EXPECTED_LISTEN_ADDR: &str = "127.0.0.1:8080";
    const INVALID_BIND_ADDR: &str = "not a socket address";
    const LISTEN_BIND_ADDR: &str = "127.0.0.1";
    const LISTEN_PORT: u16 = 8080;
    const EXPECTED_PROXY_URI: &str = "https://proxy.example.test/run?mode=smoke";
    const HOST_AUTHORITY: &str = "proxy.example.test";
    const PATH_WITH_QUERY: &str = "/run?mode=smoke";
    const POOL_EXHAUSTED_MESSAGE: &str = "failed to get h3 connection: pool exhausted";
    const TIMEOUT_MESSAGE: &str = "h3 send_request timed out";
    const UPSTREAM_MESSAGE: &str = "h3 send_request failed: reset by peer";

    #[test]
    fn listen_policy_plans_socket_address() {
        let addr = plan_listen_socket_addr(ProxyListenFacts {
            bind_addr: LISTEN_BIND_ADDR,
            tcp_port: TcpPort::new(LISTEN_PORT),
        })
        .expect("valid listen facts should plan a socket address");

        assert_eq!(addr.to_string(), EXPECTED_LISTEN_ADDR);
    }

    #[test]
    fn listen_policy_rejects_invalid_socket_address() {
        let error = plan_listen_socket_addr(ProxyListenFacts {
            bind_addr: INVALID_BIND_ADDR,
            tcp_port: TcpPort::new(LISTEN_PORT),
        })
        .expect_err("invalid listen facts must fail closed");

        assert!(matches!(
            error,
            ProxyPolicyError::InvalidListenAddress { .. }
        ));
        assert!(error.to_string().contains(INVALID_BIND_ADDR));
    }

    #[test]
    fn proxy_uri_policy_preserves_authority_path_and_query() {
        let uri = plan_proxy_uri(ProxyUriFacts {
            path_and_query: Some(PATH_WITH_QUERY),
            authority: Some(HOST_AUTHORITY),
        })
        .expect("valid proxy facts should plan a URI");

        assert_eq!(uri, EXPECTED_PROXY_URI);
    }

    #[test]
    fn proxy_uri_policy_rejects_empty_authority() {
        let error = plan_proxy_uri(ProxyUriFacts {
            path_and_query: Some(PATH_WITH_QUERY),
            authority: Some(EMPTY_AUTHORITY),
        })
        .expect_err("empty authorities must fail closed");

        assert_eq!(error, ProxyPolicyError::EmptyAuthority);
    }

    #[test]
    fn header_policy_drops_hop_by_hop_headers() {
        assert!(!should_forward_header(CONNECTION_HEADER_VALUE));
        assert!(should_forward_header(CUSTOM_HEADER_VALUE));
    }

    #[test]
    fn failure_policy_classifies_timeout_pool_and_upstream() {
        assert_eq!(
            classify_proxy_failure(TIMEOUT_MESSAGE),
            ProxyFailureKind::Timeout
        );
        assert_eq!(
            classify_proxy_failure(POOL_EXHAUSTED_MESSAGE),
            ProxyFailureKind::PoolExhausted
        );
        assert_eq!(
            classify_proxy_failure(UPSTREAM_MESSAGE),
            ProxyFailureKind::Upstream
        );
    }
}
