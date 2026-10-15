//! HTTP/webhook live integration receipt validation.
//!
//! Functional core: validate redacted receipt JSON emitted by the
//! default-off HTTP/webhook live smoke command. Tests own process execution.

include!("endpoint/part01.rs");
include!("endpoint/part02.rs");
