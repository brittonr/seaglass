//! Named timeout profiles for browser harness waits.
//!
//! These profiles make wait intent explicit at call sites. Tests should pair
//! them with observable condition helpers (`wait_for_text`, `wait_for_test_id`,
//! `wait_for_app_idle`, and related polling helpers) instead of constructing
//! ad-hoc durations inline.

/// Broad UI readiness budget for widgets that may render slowly under browser automation.
const UI_READY_SECS: u64 = 10;

/// Selector visibility budget for ordinary UI transitions.
const SELECTOR_VISIBLE_SECS: u64 = 5;

/// Short negative-or-stability check budget.
const SHORT_NEGATIVE_SECS: u64 = 2;

/// Visual capture idle budget after the page has already rendered.
const VISUAL_CAPTURE_IDLE_SECS: u64 = 3;

/// Minimal mock-only unit wait budget.
const UNIT_ASSERTION_MILLIS: u64 = 1;

/// Standard UI wait for components that can take multiple render frames.
pub const UI_READY: std::time::Duration = std::time::Duration::from_secs(UI_READY_SECS);

/// Standard selector visibility wait for ordinary browser interactions.
pub const SELECTOR_VISIBLE: std::time::Duration =
    std::time::Duration::from_secs(SELECTOR_VISIBLE_SECS);

/// File picker visibility wait.
pub const FILE_PICKER: std::time::Duration = SELECTOR_VISIBLE;

/// File import/apply wait after an upload changes pipeline state.
pub const FILE_IMPORT: std::time::Duration = UI_READY;

/// App-idle wait for selected UI flows.
pub const APP_IDLE: std::time::Duration = UI_READY;

/// Command palette open, item, and close wait.
pub const COMMAND_PALETTE: std::time::Duration = UI_READY;

/// Searchable select fast-path option lookup wait.
pub const FAST_SEARCHABLE_OPTION: std::time::Duration =
    std::time::Duration::from_secs(SHORT_NEGATIVE_SECS);

/// Flow node render wait after node creation.
pub const FLOW_NODE_CREATE: std::time::Duration = SELECTOR_VISIBLE;

/// Flow edge render wait after connecting nodes.
pub const FLOW_EDGE_CREATE: std::time::Duration = SELECTOR_VISIBLE;

/// Flow delete/no-op delete render wait.
pub const FLOW_DELETE: std::time::Duration = SELECTOR_VISIBLE;

/// Short no-panic or absence check after a condition-based action.
pub const SHORT_NEGATIVE: std::time::Duration = std::time::Duration::from_secs(SHORT_NEGATIVE_SECS);

/// Visual capture idle wait used by the harness screenshot shell.
pub const VISUAL_CAPTURE_IDLE: std::time::Duration =
    std::time::Duration::from_secs(VISUAL_CAPTURE_IDLE_SECS);

/// Minimal timeout for mock-backed unit tests that should not sleep in practice.
pub const UNIT_ASSERTION: std::time::Duration =
    std::time::Duration::from_millis(UNIT_ASSERTION_MILLIS);
