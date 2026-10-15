//! Imperative shell: stateful rule collection management with export/import coordination.

pub mod store;

pub mod document_backed {
    pub use super::store::*;
}

include!("model.rs");
include!("ops.rs");
include!("outbound.rs");
include!("inbound.rs");
include!("management.rs");
include!("stats.rs");
include!("maker.rs");
include!("tests.rs");
