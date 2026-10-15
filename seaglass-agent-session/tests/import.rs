#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::explicit_defaults,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        reason = "agent-session import-boundary integration test compares explicit owner and legacy facade imports and includes source fixtures"
    )
)]
use seaglass_agent_session::catalog_wire_owner::{
    session_control_tools, McpToolCall, TOOL_UI_OBSERVE,
};
use seaglass_agent_session::model_owner::{AgentErrorKind, AgentPolicy, AgentRunRequest};
use seaglass_agent_session::native_wire_owner::{
    AgentRpcCall, AgentRpcRequest, AGENT_RPC_PROTOCOL_VERSION,
};
use seaglass_agent_session::{mcp, rpc, AgentErrorKind as CompatAgentErrorKind};

const OWNER_IMPORT_REQUEST_ID: &str = "owner-import-boundary";
const FORBIDDEN_IMPORT_FIXTURE: &str = r#"
use seaglass_agent_session::*;
use seaglass_agent_session::{AgentRunRequest, AgentPolicy};
use seaglass_agent_session::AgentObservation;
use seaglass_agent_session::mcp::McpToolCall;
use seaglass_agent_session::rpc::AgentRpcRequest;

fn root_qualified() {
    let _ = seaglass_agent_session::AgentRunRequest::default();
    let _ = seaglass_agent_session::plan_from_observation;
}
"#;
const UNDOCUMENTED_COMPATIBILITY_FIXTURE: &str = r#"
pub mod mcp {
    pub use crate::catalog_wire_owner::*;
}

pub mod rpc {
    pub use crate::native_wire_owner::*;
}

pub use model_owner::*;
"#;
const FORBIDDEN_ROOT_AND_COMPAT_IMPORT_NEEDLES: &[&str] = &[
    "use seaglass_agent_session::*;",
    "use seaglass_agent_session::{",
    "use seaglass_agent_session::Agent",
    "seaglass_agent_session::Agent",
    "seaglass_agent_session::plan_from_observation",
    "use seaglass_agent_session::mcp",
    "seaglass_agent_session::mcp::",
    "use seaglass_agent_session::rpc",
    "seaglass_agent_session::rpc::",
];
const REQUIRED_COMPATIBILITY_RATIONALES: &[&str] = &[
    "Compatibility shim for legacy `seaglass_agent_session::mcp` imports.",
    "Canonical owner: [`catalog_wire_owner`].",
    "Compatibility shim for legacy `seaglass_agent_session::rpc` imports.",
    "Canonical owner: [`native_wire_owner`].",
    "Compatibility shim preserving legacy root model exports.",
    "Canonical owner: [`model_owner`].",
    "Retirement requires",
];
const SELECTED_PRODUCTION_SOURCES: &[SourceFile] = &[
    SourceFile {
        path: "seaglass-viewmodel/src/agent_host.rs",
        source: include_str!("../../seaglass-viewmodel/src/agent_host.rs"),
    },
    SourceFile {
        path: "seaglass-viewmodel/src/adapters/agent_artifacts.rs",
        source: include_str!("../../seaglass-viewmodel/src/adapters/agent_artifacts.rs"),
    },
    SourceFile {
        path: "seaglass-viewmodel/src/agent_observation.rs",
        source: include_str!("../../seaglass-viewmodel/src/agent_observation.rs"),
    },
    SourceFile {
        path: "seaglass-viewmodel/src/display/agent_panel_logic.rs",
        source: include_str!("../../seaglass-viewmodel/src/display/agent_panel_logic.rs"),
    },
    SourceFile {
        path: "seaglass-web/src/components/agent_panel.rs",
        source: include_str!("../../seaglass-web/src/components/agent_panel.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/agent_rpc.rs",
        source: include_str!("../../seaglass-daemon/src/agent_rpc.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/agent_rpc_client.rs",
        source: include_str!("../../seaglass-daemon/src/agent_rpc_client.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/mcp_bridge.rs",
        source: include_str!("../../seaglass-daemon/src/mcp_bridge.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/bin/seaglass-agent-rpc.rs",
        source: include_str!("../../seaglass-daemon/src/bin/seaglass-agent-rpc.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/bin/seaglass-p2p-harness.rs",
        source: include_str!("../../seaglass-daemon/src/bin/seaglass-p2p-harness.rs"),
    },
    SourceFile {
        path: "seaglass-daemon/src/main.rs",
        source: include_str!("../../seaglass-daemon/src/main.rs"),
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SourceFile {
    path: &'static str,
    source: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImportViolation {
    path: &'static str,
    needle: &'static str,
}

#[test]
fn selected_owner_and_compatibility_imports_compile() {
    let owner_request = AgentRpcRequest::new(OWNER_IMPORT_REQUEST_ID, AgentRpcCall::Observe);
    let compat_request =
        rpc::AgentRpcRequest::new(OWNER_IMPORT_REQUEST_ID, rpc::AgentRpcCall::Observe);
    let _owner_run_request = AgentRunRequest::default();
    let _owner_tool_call = McpToolCall {
        name: TOOL_UI_OBSERVE.to_string(),
        arguments: serde_json::Value::Null,
    };

    assert_eq!(owner_request, compat_request);
    assert_eq!(owner_request.protocol_version, AGENT_RPC_PROTOCOL_VERSION);
    assert_eq!(TOOL_UI_OBSERVE, mcp::TOOL_UI_OBSERVE);
    assert_eq!(session_control_tools(), mcp::session_control_tools());
    assert_eq!(AgentErrorKind::Validation, CompatAgentErrorKind::Validation);
    assert_eq!(
        AgentPolicy::read_only(),
        seaglass_agent_session::AgentPolicy::read_only()
    );
}

#[test]
fn selected_agent_session_callers_use_owner_imports() {
    let violations = forbidden_import_violations(SELECTED_PRODUCTION_SOURCES);

    assert!(
        violations.is_empty(),
        "selected agent-session callers still use legacy facade imports: {violations:?}"
    );
}

#[test]
fn root_import_guard_rejects_forbidden_and_wildcard_fixtures() {
    let violations = forbidden_import_violations(&[SourceFile {
        path: "fixture.rs",
        source: FORBIDDEN_IMPORT_FIXTURE,
    }]);

    assert!(has_violation(&violations, "use seaglass_agent_session::*;"));
    assert!(has_violation(&violations, "use seaglass_agent_session::{"));
    assert!(has_violation(
        &violations,
        "use seaglass_agent_session::Agent"
    ));
    assert!(has_violation(
        &violations,
        "seaglass_agent_session::plan_from_observation"
    ));
    assert!(has_violation(
        &violations,
        "use seaglass_agent_session::mcp"
    ));
    assert!(has_violation(
        &violations,
        "use seaglass_agent_session::rpc"
    ));
}

#[test]
fn compatibility_shims_carry_owner_and_retirement_rationale() {
    let missing = missing_compatibility_rationales(include_str!("../src/lib.rs"));

    assert!(
        missing.is_empty(),
        "agent-session compatibility shims need owner/retirement rationale: {missing:?}"
    );
}

#[test]
fn compatibility_rationale_guard_rejects_undocumented_fixture() {
    let missing = missing_compatibility_rationales(UNDOCUMENTED_COMPATIBILITY_FIXTURE);

    assert!(has_missing_rationale(
        &missing,
        "Canonical owner: [`catalog_wire_owner`]."
    ));
    assert!(has_missing_rationale(
        &missing,
        "Canonical owner: [`native_wire_owner`]."
    ));
    assert!(has_missing_rationale(
        &missing,
        "Canonical owner: [`model_owner`]."
    ));
    assert!(has_missing_rationale(&missing, "Retirement requires"));
}

fn forbidden_import_violations(sources: &[SourceFile]) -> Vec<ImportViolation> {
    let mut violations = Vec::new();
    for source in sources {
        violations.extend(source_violations(source));
    }
    violations
}

fn source_violations(source: &SourceFile) -> Vec<ImportViolation> {
    FORBIDDEN_ROOT_AND_COMPAT_IMPORT_NEEDLES
        .iter()
        .copied()
        .filter(|needle| source.source.contains(needle))
        .map(|needle| ImportViolation {
            path: source.path,
            needle,
        })
        .collect()
}

fn missing_compatibility_rationales(source: &str) -> Vec<&'static str> {
    REQUIRED_COMPATIBILITY_RATIONALES
        .iter()
        .copied()
        .filter(|required| !source.contains(required))
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test violation lookup uses iterator and string equality APIs unavailable as const"
    )
)]
fn has_violation(violations: &[ImportViolation], needle: &str) -> bool {
    violations
        .iter()
        .any(|violation| violation.needle == needle)
}

fn has_missing_rationale(missing: &[&str], required: &str) -> bool {
    missing.contains(&required)
}
