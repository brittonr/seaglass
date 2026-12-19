//! Unified cell-level lineage tracing and Datalog-aligned multi-table contract verification.

mod chain;
mod evalbase;
mod evalcycle;
mod evalextra;
mod evaljson;
mod rules;
mod sqlidents;

pub use chain::{LineageEdge, LineageGraph};
pub use rules::{
    evaluate_referential_contracts, ContractViolation, DatalogContractCheckResult,
    ReferentialContractRule, CONTRACT_REPORT_SCHEMA_VERSION,
};

#[cfg(test)]
mod tests;
