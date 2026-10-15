//! Shared browser-query script builders for the E2E harness.
//!
//! Functional core: builds JS snippets and selector fragments used by
//! `WebTestHarness`, `SharedSession`, and wrapper isolation helpers.

include!("selectors/part01.rs");
include!("selectors/part02.rs");
