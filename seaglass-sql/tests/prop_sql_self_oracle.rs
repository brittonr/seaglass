#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::assertion_density,
        tigerstyle::ambient_env,
        tigerstyle::excessive_file_length,
        tigerstyle::raw_arithmetic_overflow,
        tigerstyle::borrowed_argument_types,
        tigerstyle::function_length,
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::usize_in_public_api,
        tigerstyle::catch_all_on_enum,
        tigerstyle::compound_condition,
        tigerstyle::no_unwrap,
        tigerstyle::unchecked_division,
        tigerstyle::explicit_defaults,
        tigerstyle::no_panic,
        reason = "test-only self-oracle rail: public helpers and assertions stay inside the integration binary, bounded modulo uses non-empty constant sets, and panic/expect diagnostics prove malformed receipts, invalid bounds, and non-preserving rewrites fail loudly"
    )
)]
//! TLP and NoREC self-oracle SQL property rail.

use proptest::prelude::*;
use seaglass_sql::engine::SqlEngine;

const ENV_RECEIPT_PATH: &str = "SEAGLASS_SELF_ORACLE_RECEIPT";
const ENV_REQUIRE: &str = "SEAGLASS_SELF_ORACLE_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const ENV_SEED: &str = "PROPTEST_RNG_SEED";
const ENV_CASES: &str = "PROPTEST_CASES";
const RECEIPT_SCHEMA: &str = "seaglass.sql-self-oracle-receipt.v1";
const RECEIPT_REQUIRED_FIELDS: [&str; 8] = [
    "schema",
    "seed",
    "case_count",
    "generated_query_count",
    "tlp_partition_count",
    "norec_variant_count",
    "bounds",
    "divergences",
];

include!("self_oracle/driver.rs");
include!("self_oracle/tlp.rs");
include!("self_oracle/norec.rs");

// Opt-in seeded property-stress entry point.
proptest! {
    #![proptest_config(proptest::test_runner::Config {
        failure_persistence: None,
        ..proptest::test_runner::Config::default()
    })]
    #[test]
    #[ignore = "reserved for opt-in property and stress coverage"]
    fn generated_self_oracles_agree(plan in generated_oracle_strategy()) {
        let mut engine = seaglass_sql::create_engine();
        register_self_oracle_fixture(&mut engine).expect("register self-oracle fixture");
        run_self_oracle_case(&mut engine, &plan)
            .unwrap_or_else(|error| panic!("self-oracle divergence on {plan:?}: {error}"));
    }
}

#[test]
fn fixed_surface_passes_and_receipt_validates() {
    let bounds = GenerationBounds::default();
    validate_bounds(&bounds).expect("default bounds valid");
    let mut engine = seaglass_sql::create_engine();
    register_self_oracle_fixture(&mut engine).expect("register fixture");

    let plans = deterministic_oracle_surface();
    let mut tlp_partition_count = 0usize;
    let mut norec_variant_count = 0usize;
    for plan in &plans {
        let outcome = run_self_oracle_case(&mut engine, plan)
            .unwrap_or_else(|error| panic!("self-oracle divergence on {plan:?}: {error}"));
        tlp_partition_count = tlp_partition_count.saturating_add(outcome.tlp_partitions);
        norec_variant_count = norec_variant_count.saturating_add(outcome.norec_variants);
    }

    let receipt = render_self_oracle_receipt(&SelfOracleReceipt {
        seed: std::env::var(ENV_SEED).unwrap_or_else(|_| "unset".to_string()),
        case_count: std::env::var(ENV_CASES).unwrap_or_else(|_| "unset".to_string()),
        generated_query_count: plans.len(),
        tlp_partition_count,
        norec_variant_count,
        bounds,
        divergences: Vec::new(),
    });
    validate_self_oracle_receipt(&receipt).expect("rendered receipt validates");

    if std::env::var(ENV_REQUIRE).is_ok_and(|value| value == REQUIRE_VALUE) {
        let path = std::env::var(ENV_RECEIPT_PATH)
            .unwrap_or_else(|_| panic!("{ENV_REQUIRE} set but {ENV_RECEIPT_PATH} missing"));
        std::fs::write(&path, receipt).expect("write self-oracle receipt");
        println!("self-oracle receipt written to {path}");
    }
}

#[cfg(test)]
mod self_oracle_unit_tests {
    use super::*;

    #[test]
    fn tlp_partitions_cover_duplicates_and_null_class() {
        let plan =
            OraclePlan::new(vec!["category", "value"], None, "active = true").expect("valid plan");
        let mut engine = seaglass_sql::create_engine();
        register_self_oracle_fixture(&mut engine).expect("fixture");
        let outcome = run_tlp_case(&mut engine, &plan, TlpMutation::None).expect("TLP passes");
        assert_eq!(outcome.partition_count, 3usize);
        assert!(
            outcome.null_rows > 0usize,
            "NULL truth class must be distinct"
        );
        assert_eq!(outcome.original_rows, outcome.partition_rows);
    }

    #[test]
    fn missing_truth_class_is_detected_as_divergence() {
        let plan =
            OraclePlan::new(vec!["id", "active"], None, "active = true").expect("valid plan");
        let mut engine = seaglass_sql::create_engine();
        register_self_oracle_fixture(&mut engine).expect("fixture");
        let error = run_tlp_case(&mut engine, &plan, TlpMutation::DropNullClass)
            .expect_err("missing NULL partition must diverge");
        assert!(error.contains("TLP divergence"), "{error}");
        assert!(error.contains("null class"), "{error}");
    }

    #[test]
    fn multiset_and_numeric_tolerance_fail_closed() {
        let left = vec![vec!["1.0000000001".to_string(), "x".to_string()]];
        let close = vec![vec!["1.0000000002".to_string(), "x".to_string()]];
        let far = vec![vec!["1.1".to_string(), "x".to_string()]];
        assert!(multisets_match(&left, &close));
        assert!(!multisets_match(&left, &far));
        let duplicate = vec![left[0].clone(), left[0].clone()];
        assert!(!multisets_match(&left, &duplicate));
    }

    #[test]
    fn norec_variants_agree_and_broken_variant_diverges() {
        let plan = OraclePlan::new(vec!["id", "value"], Some("id >= 2"), "value > 20")
            .expect("valid plan");
        let mut engine = seaglass_sql::create_engine();
        register_self_oracle_fixture(&mut engine).expect("fixture");
        let outcome =
            run_norec_case(&mut engine, &plan, NorecMutation::None).expect("NoREC variants agree");
        assert_eq!(outcome.variant_count, 3usize);
        let error = run_norec_case(&mut engine, &plan, NorecMutation::Contradiction)
            .expect_err("broken NoREC rewrite must diverge");
        assert!(error.contains("NoREC divergence"), "{error}");
    }

    #[test]
    fn bound_violations_and_unsupported_constructs_are_named() {
        let bad_rows = GenerationBounds {
            max_rows: MAX_FIXTURE_ROWS - 1usize,
            ..GenerationBounds::default()
        };
        assert!(validate_bounds(&bad_rows)
            .expect_err("row cap")
            .contains("row cap"));
        let bad_tables = GenerationBounds {
            max_tables: 0usize,
            ..GenerationBounds::default()
        };
        assert!(validate_bounds(&bad_tables)
            .expect_err("table cap")
            .contains("table cap"));
        let bad_depth = GenerationBounds {
            max_predicate_depth: 0usize,
            ..GenerationBounds::default()
        };
        assert!(validate_bounds(&bad_depth)
            .expect_err("depth cap")
            .contains("predicate depth"));
        let error = OraclePlan::new(vec!["id"], None, "id IN (SELECT id FROM facts)")
            .expect_err("subquery predicate rejected");
        assert!(error.contains("unsupported construct"), "{error}");
    }

    #[test]
    fn malformed_receipt_names_missing_field() {
        assert!(validate_self_oracle_receipt("not json").is_err());
        let incomplete = serde_json::json!({"schema": RECEIPT_SCHEMA, "seed": "x"});
        let error = validate_self_oracle_receipt(&incomplete.to_string())
            .expect_err("missing fields rejected");
        assert!(error.contains("case_count"), "{error}");
    }
}
