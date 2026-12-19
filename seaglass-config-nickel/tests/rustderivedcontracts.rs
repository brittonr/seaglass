#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const AGENT_SESSION_CONTRACT: &str = include_str!("../src/contracts/generated/agent-session.ncl");
const MCP_CONTRACT: &str = include_str!("../src/contracts/generated/mcp.ncl");
const RECEIPT_CONTRACT: &str = include_str!("../src/contracts/generated/receipt.ncl");
const REGISTRY_MANIFEST: &str = include_str!("../src/contracts/generated/registry.ncl");
const AGENT_OBSERVATION_JSON: &str =
    include_str!("fixtures/rust-derived-contracts/agent-session-observation.json");
const AGENT_EVENT_JSON: &str = include_str!("fixtures/rust-derived-contracts/agent-event.json");
const AGENT_ERROR_JSON: &str = include_str!("fixtures/rust-derived-contracts/agent-error.json");
const AGENT_SESSION_EVENT_JSON: &str =
    include_str!("fixtures/rust-derived-contracts/agent-session-event.json");
const MCP_RESOURCE_RESPONSE_JSON: &str =
    include_str!("fixtures/rust-derived-contracts/mcp-resource-response.json");
const MCP_TOOL_CALL_JSON: &str = include_str!("fixtures/rust-derived-contracts/mcp-tool-call.json");
const MCP_ERROR_JSON: &str = include_str!("fixtures/rust-derived-contracts/mcp-error.json");
const EXECUTION_RECEIPT_JSON: &str =
    include_str!("fixtures/rust-derived-contracts/execution-receipt.json");
const EXECUTION_FAILURE_RECEIPT_JSON: &str =
    include_str!("fixtures/rust-derived-contracts/execution-failure-receipt.json");
const RECEIPT_DOMAIN_ID: &str = "receipt";
const RECEIPT_CONTRACT_PATH: &str = "seaglass-config-nickel/src/contracts/generated/receipt.ncl";
const EXECUTION_RECEIPT_FIXTURE_PATH: &str =
    "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/execution-receipt.json";
const AGENT_SESSION_CONTRACT_PATH: &str =
    "seaglass-config-nickel/src/contracts/generated/agent-session.ncl";
const EXPECTED_SELECTED_DOMAIN_ARTIFACT_COUNT: usize = 1;
const RECEIPT_STALE_FAILURE_MODE: &str =
    "stale generated contract: --check reports receipt.ncl drift";
const RECEIPT_DEFAULT_EXCEPTION: &str =
    "default-command compatibility: the no-argument generator still covers all domains";
const MCP_FAMILY_ID: &str = "mcp";
const RECEIPT_FAMILY_ID: &str = "receipt";
const RECEIPT_DYN_BUDGET_AFTER_STREAMING_REPLACEMENT: usize = 5;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
fn must_value<T, E: core::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
fn must_error<T, E>(result: Result<T, E>, context: &str) -> E {
    match result {
        Err(error) => error,
        Ok(_) => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

include!("rustderivedcontracts/first.rs");
include!("rustderivedcontracts/second.rs");
include!("rustderivedcontracts/third.rs");
