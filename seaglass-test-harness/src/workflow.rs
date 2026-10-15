//! Shared test setup utilities for E2E tests.
//!
//! Eliminates the duplicated `setup()` function across test files.
//! Each interaction/visual test file was copy-pasting the same 12 lines.
//!
//! Also provides Seaglass-specific interaction helpers (SearchableSelect,
//! menu items, flow view switching) that live above the generic harness layer.
//!
//! r[impl testing.e2e-workflow-helpers]
//! r[verify testing.e2e-workflow-helpers.scenario.shared-workflow-helpers]
//! r[verify testing.e2e-workflow-helpers.scenario.mockdriver-negative-coverage]
//! r[verify testing.e2e-workflow-helpers.scenario.tests-use-helpers]

#![allow(unknown_lints)]

include!("workflow/part01.rs");
include!("workflow/part02.rs");
include!("workflow/part03.rs");
include!("workflow/part04.rs");
include!("workflow/part05.rs");
