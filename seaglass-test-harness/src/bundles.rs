//! Failure artifact bundle writer.
//!
//! Imperative shell: writes files to disk when a test fails.
//! The bundle includes screenshot, console logs, page text, DOM snapshot,
//! current URL, localStorage snapshot, app-state/app-idle snapshots, step trace,
//! additive harness context, and redacted summary.

include!("bundles/part01.rs");
include!("bundles/part02.rs");
include!("bundles/part03.rs");
include!("bundles/part04.rs");
include!("bundles/part05.rs");
