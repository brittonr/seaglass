#![allow(unknown_lints)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Transport-neutral agent session protocol for Seaglass.
//!
//! This crate intentionally contains only serializable protocol types, structural
//! validation helpers, deterministic planning helpers, and the `AgentHost` trait.
//! Native transports such as MCP and browser/WASM hosts implement this protocol
//! in shell crates.

mod model {
    include!("model/policy.rs");
    include!("model/observe.rs");
    include!("model/run.rs");
    include!("model/command.rs");
    include!("model/planning.rs");
    include!("model/patch.rs");
    include!("model/host.rs");

    #[cfg(test)]
    mod tests {
        use super::*;

        include!("model/tests/roundtrip.rs");
        include!("model/tests/validation.rs");
        include!("model/tests/planning.rs");
    }
}

mod catalog_impl {
    include!("wire/catalog/types.rs");
    include!("wire/catalog/catalog.rs");
    include!("wire/catalog/dispatch.rs");
    include!("wire/catalog/args.rs");

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::*;

        include!("wire/catalog/tests/core.rs");
        include!("wire/catalog/tests/support.rs");
    }
}

mod native_impl {
    include!("wire/native/envelope.rs");

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::*;

        include!("wire/native/tests.rs");
    }
}

/// Canonical owner for transport-neutral agent session model types.
pub mod model_owner {
    pub use crate::model::*;
}

/// Canonical owner for MCP/catalog wire DTOs and helpers.
pub mod catalog_wire_owner {
    pub use crate::catalog_impl::*;
}

/// Canonical owner for native agent-RPC wire DTOs and constants.
pub mod native_wire_owner {
    pub use crate::native_impl::*;
}

/// Compatibility grouping for callers that still consume the legacy umbrella API.
///
/// Canonical owners are [`model_owner`], [`catalog_wire_owner`], and
/// [`native_wire_owner`]. Retirement is allowed after downstream callers migrate
/// to those owner modules and release notes have covered the legacy aliases.
pub mod compatibility_owner {
    pub mod mcp {
        pub use crate::catalog_wire_owner::*;
    }

    pub mod rpc {
        pub use crate::native_wire_owner::*;
    }

    pub use crate::model_owner::*;
}

/// Compatibility shim for legacy `seaglass_agent_session::mcp` imports.
///
/// Canonical owner: [`catalog_wire_owner`]. Retirement requires all first-party
/// callers to use the owner module and public migration notes for external MCP
/// catalog consumers.
pub mod mcp {
    pub use crate::catalog_wire_owner::*;
}

/// Compatibility shim for legacy `seaglass_agent_session::rpc` imports.
///
/// Canonical owner: [`native_wire_owner`]. Retirement requires all first-party
/// callers to use the owner module and public migration notes for native RPC
/// transport consumers.
pub mod rpc {
    pub use crate::native_wire_owner::*;
}

/// Compatibility shim preserving legacy root model exports.
///
/// Canonical owner: [`model_owner`]. Retirement requires external migration
/// notes because older callers imported model DTOs from the crate root.
pub use model_owner::*;

#[cfg(test)]
mod owner_export_tests {
    use super::*;

    const OWNER_REQUEST_ID: &str = "owner-req";
    const INVALID_PROTOCOL_VERSION: u32 =
        native_wire_owner::AGENT_RPC_PROTOCOL_VERSION.saturating_add(1);

    #[test]
    fn native_wire_preserves_rpc_envelope_shape() {
        let request = native_wire_owner::AgentRpcRequest::new(
            OWNER_REQUEST_ID,
            native_wire_owner::AgentRpcCall::Observe,
        );
        let value = serde_json::to_value(&request).expect("serialize owner request");

        assert_eq!(value["request_id"], OWNER_REQUEST_ID);
        assert_eq!(
            value["protocol_version"],
            native_wire_owner::AGENT_RPC_PROTOCOL_VERSION
        );
        assert_eq!(value["call"]["method"], "observe");
    }

    #[test]
    fn native_wire_rejects_malformed_protocol_version() {
        let request = native_wire_owner::AgentRpcRequest {
            request_id: OWNER_REQUEST_ID.to_string(),
            protocol_version: INVALID_PROTOCOL_VERSION,
            call: native_wire_owner::AgentRpcCall::Observe,
        };
        let error = request.validate().expect_err("invalid version must fail");

        assert_eq!(error.kind, AgentErrorKind::UnsupportedOperation);
        assert_eq!(error.path.as_deref(), Some("protocol_version"));
    }

    #[test]
    fn compatibility_exports_preserve_root_mcp_and_rpc_paths() {
        let rpc_request = rpc::AgentRpcRequest::new(OWNER_REQUEST_ID, rpc::AgentRpcCall::Observe);
        let owner_request = native_wire_owner::AgentRpcRequest::new(
            OWNER_REQUEST_ID,
            native_wire_owner::AgentRpcCall::Observe,
        );

        assert_eq!(rpc_request, owner_request);
        assert_eq!(mcp::TOOL_UI_OBSERVE, catalog_wire_owner::TOOL_UI_OBSERVE);
    }
}
