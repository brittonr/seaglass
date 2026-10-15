//! Shared plugin and transformation limits.
//!
//! Pure compile-time bounds used by registry code, Nickel contracts,
//! templates, and future plugin/runtime layers. Canonical values live in
//! `seaglass-registry-model`; this module remains a compatibility facade.

pub use seaglass_registry_model::limits::{
    MAX_BATCH_VALUES_PER_PLUGIN_CALL, MAX_COLUMN_NAME_BYTES, MAX_COLUMN_NAME_BYTES_USIZE,
    MAX_COMMAND_CHAIN_LENGTH, MAX_COMMAND_NESTING_DEPTH, MAX_CONTRACT_OUTPUT_ENTRIES,
    MAX_PARAMETERS_PER_TRANSFORMATION, MAX_PARAMETERS_PER_TRANSFORMATION_USIZE,
    MAX_REGISTRY_ENTRIES, MAX_REGISTRY_ENTRIES_USIZE, MAX_TRANSFORMATION_NAME_BYTES,
    MAX_TRANSFORMATION_NAME_BYTES_USIZE,
};

const _: () = {
    assert!(MAX_REGISTRY_ENTRIES >= 64);
    assert!(MAX_COMMAND_CHAIN_LENGTH >= 2);
    assert!(MAX_COMMAND_NESTING_DEPTH >= 2);
    assert!(MAX_PARAMETERS_PER_TRANSFORMATION >= 1);
    assert!(MAX_CONTRACT_OUTPUT_ENTRIES >= MAX_REGISTRY_ENTRIES);
};
