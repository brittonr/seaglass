//! `run_browser_test` — lifecycle wrapper for interaction and visual E2E tests.
//!
//! Imperative shell: owns setup, teardown, step recording, and failure artifacts.
//! Tests run inside this wrapper instead of hand-wiring setup + teardown + debug output.
//!
//! Read-only smoke tests use `SharedSession` directly — they share a single
//! tab and don't need teardown or isolation.
//!
//! r[verify testing.e2e-workflow-helpers.scenario.storage-isolation-ready]
//! r[verify testing.e2e-workflow-helpers.scenario.persistence-root-cause-evidence]

include!("runner/part01.rs");
include!("runner/part02.rs");
include!("runner/part03.rs");
include!("runner/part04.rs");
