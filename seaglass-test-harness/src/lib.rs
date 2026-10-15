#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]
//! Browser driver trait and E2E test harness for Seaglass.
//!
//! Provides a `BrowserDriver` trait (port) with an OMP Eval browser adapter (imperative shell),
//! pure assertion functions (functional core), and a `WebTestHarness` orchestrator.

pub mod assertions;
pub mod benchmark {
    pub mod connectors;
}
pub mod bundles;
pub mod collaboration;
pub mod database;
pub mod delays;
pub mod drivers;
pub mod endpoint;
pub mod identity;
pub mod interface;
pub(crate) mod loops;
pub mod measurements;
pub mod object;
pub mod ownership;
pub mod readiness;
pub mod runner;
pub mod runtime;
pub(crate) mod selectors;
pub mod settings;
pub mod stability;
pub mod workflow;

pub mod artifact_owner {
    pub use crate::ownership::*;
}

pub mod artifacts {
    pub use crate::bundles::*;
}

pub mod browser_test {
    pub use crate::runner::*;
}

pub mod config {
    pub use crate::settings::*;
}

pub mod connector_evidence_digest {
    pub use crate::identity::*;
}

pub(crate) mod dom_queries {
    pub(crate) use crate::selectors::*;
}

pub mod driver {
    pub use crate::interface::*;
}

pub mod harness {
    pub use crate::runtime::*;
}

pub mod live_benchmark_connectors {
    pub use crate::benchmark::connectors::*;
}

pub mod live_http_webhook {
    pub use crate::endpoint::*;
}

pub mod live_postgres {
    pub use crate::database::*;
}

pub mod live_s3 {
    pub use crate::object::*;
}

pub(crate) mod polling {
    pub(crate) use crate::loops::*;
}

pub mod preflight {
    pub use crate::readiness::*;
}

pub mod retry {
    pub use crate::stability::*;
}

pub mod session {
    pub use crate::collaboration::*;
}

pub mod test_setup {
    pub use crate::workflow::*;
}

pub mod timing {
    pub use crate::measurements::*;
}

pub mod wait_profiles {
    pub use crate::delays::*;
}
