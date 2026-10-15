//! `SharedSession` — reusable browser session for read-only E2E tests.
//!
//! Boots WASM once via `OnceCell`, then lets multiple tests share the same
//! tab. Only safe for tests that don't mutate app state (no clicks, no typing).

include!("collaboration/part01.rs");
include!("collaboration/part02.rs");
