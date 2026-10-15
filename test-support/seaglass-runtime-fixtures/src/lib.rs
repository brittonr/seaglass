#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::ambiguous_params,
        tigerstyle::missing_const_fn,
        tigerstyle::assertion_density,
        tigerstyle::underscore_in_module_filename,
        reason = "test-only fixture core uses expected/actual positional comparison helpers, private evidence constructors stay deliberately non-const, Result-based classification replaces assertion calls, and included test module filenames follow the existing crate convention"
    )
)]

//! Shared test-only runtime fixture descriptors for Seaglass runtime surfaces.
//!
//! This crate is intentionally pure data plus deterministic assertion helpers.
//! Runtime entrypoint tests adapt real outputs into [`RuntimeObservation`] at
//! their shell boundary, then compare against fixture expectations here.

mod parts {
    include!("parts/core.rs");
    include!("parts/ui/types.rs");
    include!("parts/dogfood/a.rs");
    include!("parts/dogfood/b.rs");
    include!("parts/dogfood/c.rs");
    include!("parts/assertions.rs");
    include!("parts/proof.rs");
    include!("parts/node.rs");

    #[cfg(test)]
    mod tests {
        use super::*;

        include!("parts/tests.rs");
        include!("parts/proof_tests.rs");
        include!("parts/node/tests/core.rs");
    }
}

/// Runtime fixture descriptor owner module.
pub mod runtime {
    pub use super::parts::{
        basic_uppercase_fixture, empty_validation_summary, runtime_fixture_crate_id,
        BudgetExpectation, CacheExpectation, FixtureTable, FixtureValue, PlanOutcomeExpectation,
        RuntimeFixture, RuntimeObservation, ValidationSummaryExpectation, RUNTIME_FIXTURE_CRATE_ID,
    };
}

/// Browser/UI fixture fact owner module.
pub mod ui {
    pub use super::parts::{
        DogfoodUiAccessibilityContract, DogfoodUiAccessibilityRow,
        DogfoodUiColumnConversionContract, DogfoodUiColumnConversionRow, DogfoodUiExpectation,
        DogfoodUiNegativeCase, DogfoodUiNegativeContract, DogfoodUiPersistenceContract,
        DogfoodUiPersistenceRow, DogfoodUiSmokeContract,
    };
}

/// Dogfood contract data owner module.
pub mod dogfood {
    pub use super::parts::{
        dogfood_ui_accessibility_keyboard_contract, dogfood_ui_column_conversion_contract,
        dogfood_ui_negative_fail_closed_contract, dogfood_ui_persistence_migration_contract,
        dogfood_ui_smoke_contract,
    };
}

/// Per-node fixture contract and deterministic runner owner module.
pub mod node_fixture {
    pub use super::parts::{
        assert_node_fixture, decode_node_fixture_json, export_preview_node_fixture,
        join_node_fixture, run_node_fixture, uppercase_node_fixture,
        validate_node_fixture_contract, validation_node_fixture, NodeFixture,
        NodeFixtureDiagnostic, NodeFixtureDiagnosticSeverity, NodeFixtureExpectation,
        NodeFixtureFailure, NodeFixtureOperation, NodeFixtureOptions, NodeFixtureReport,
        NodeFixtureSpec, NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
        NODE_FIXTURE_ERROR_INVALID_CELL_TYPE, NODE_FIXTURE_ERROR_INVALID_PARAMS,
        NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE, NODE_FIXTURE_ERROR_JOIN_KEY_MISSING,
        NODE_FIXTURE_ERROR_MALFORMED_FIXTURE, NODE_FIXTURE_ERROR_MALFORMED_TABLE,
        NODE_FIXTURE_ERROR_MISSING_COLUMN, NODE_FIXTURE_ERROR_MISSING_NODE_ID,
        NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING, NODE_FIXTURE_ERROR_SHELL_EFFECT,
        NODE_FIXTURE_ERROR_UNEXPECTED_SUCCESS, NODE_FIXTURE_ERROR_UNSUPPORTED_NODE,
        NODE_FIXTURE_ERROR_UNSUPPORTED_VERSION, NODE_FIXTURE_SUPPORTED_VERSION,
    };
}

/// Proof-carrying executable fixture owner module.
pub mod proof {
    pub use super::parts::{
        classify_fixture_observation, AcceptedFixtureEvidence, FixtureEvidenceError,
        FixtureObservation, FixtureOracle, InputIdentity, ParsedFixtureSpec, RawFixtureSpec,
        ValidationObservation,
    };
}

/// Fixture assertion helper owner module.
pub mod assertions {
    pub use super::parts::{
        assert_runtime_observation, assert_table_rectangular, FixtureAssertionError,
    };
}

pub use parts::*;

#[cfg(test)]
mod owner_module_tests {
    use super::{assertions, basic_uppercase_fixture, runtime, runtime_fixture_crate_id};

    #[test]
    fn runtime_owner_module_preserves_compatibility_export() {
        assert_eq!(
            runtime::runtime_fixture_crate_id(),
            runtime_fixture_crate_id()
        );
        assert_eq!(
            runtime::basic_uppercase_fixture(),
            basic_uppercase_fixture()
        );
    }

    #[test]
    fn assertion_owner_module_rejects_ragged_table() {
        let table = runtime::FixtureTable {
            columns: vec!["name".to_string()],
            rows: vec![Vec::new()],
        };

        let result = assertions::assert_table_rectangular(&table);

        assert!(result.is_err());
    }
}
