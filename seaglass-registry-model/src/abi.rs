//! Backend-neutral plugin/provider ABI model types.
//!
//! These types describe the control-plane contract between durable pipeline
//! invocations and host-owned provider execution. They intentionally avoid
//! references to Polars, Extism, filesystems, clocks, caches, or concrete
//! backend handles.

mod parts {
    pub use seaglass_process_port_wire::*;
    include!("abi/core.rs");
    include!("abi/contract.rs");
    include!("abi/kind.rs");
    include!("abi/shape.rs");
    include!("abi/request.rs");
    include!("abi/plan/policy.rs");
    include!("abi/host/policy.rs");
    include!("abi/install/lockfile.rs");
    include!("abi/observability.rs");
    include!("abi/provenance.rs");
    include!("abi/permission/diff.rs");
    include!("abi/schema/evolution.rs");
    include!("abi/catalog.rs");
    include!("abi/secret/endpoint.rs");
    include!("abi/sink/semantics.rs");
    include!("abi/compatibility.rs");
    include!("abi/replay.rs");
    include!("abi/sandbox/abuse.rs");
    include!("abi/policy/profile.rs");
    include!("abi/dynamic/phase.rs");
    include!("abi/wire.rs");
    include!("abi/convert.rs");
    include!("abi/preserves.rs");
    include!("abi/process/port.rs");
    include!("abi/checks.rs");
}

pub use parts::*;
pub use seaglass_kernel::pipeline::{ProviderEndpointRequest, ProviderEndpointSpec};
