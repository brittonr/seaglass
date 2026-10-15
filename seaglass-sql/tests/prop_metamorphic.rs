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
        reason = "test-only metamorphic rail: the catalog exhaustively matches its closed enum, public helpers expose collection indexes only inside the integration binary, bounded modulo uses a non-empty constant projection set, and panic/expect calls are deliberate assertion diagnostics that prove positive and negative controls fail loudly"
    )
)]
//! Planner metamorphic property rail.
//!
//! Generates a bounded SQL surface over fixed in-memory fixtures, applies
//! every applicable rewrite from the closed catalog, and requires identical
//! result multisets between original and rewritten forms through the public
//! engine. Negative controls prove each family's non-preserving counterpart
//! diverges. Runs under PROPTEST_RNG_SEED / PROPTEST_CASES and records a
//! deterministic receipt.
//!
//! Run:
//!   env CARGO_TARGET_DIR=target RUSTC_WRAPPER= PROPTEST_RNG_SEED=0x4D455441 \
//!     PROPTEST_CASES=64 cargo nextest run --workspace -P property-stress \
//!     --run-ignored only -E 'binary(prop_metamorphic)'

use proptest::prelude::*;
use seaglass_sql::engine::SqlEngine;

const ENV_RECEIPT_PATH: &str = "SEAGLASS_METAMORPHIC_RECEIPT";
const ENV_REQUIRE: &str = "SEAGLASS_METAMORPHIC_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const ENV_SEED: &str = "PROPTEST_RNG_SEED";
const ENV_CASES: &str = "PROPTEST_CASES";

const RECEIPT_SCHEMA: &str = "seaglass.metamorphic-receipt.v1";
const RECEIPT_REQUIRED_FIELDS: [&str; 6] = [
    "schema",
    "seed",
    "case_count",
    "generated_query_count",
    "applied_rewrite_count",
    "families",
];

include!("metamorphic/catalog.rs");
include!("metamorphic/driver.rs");

// The seeded property-stress entry point (opt-in via `-P property-stress`).
proptest! {
    #![proptest_config(proptest::test_runner::Config {
        failure_persistence: None,
        ..proptest::test_runner::Config::default()
    })]
    #[test]
    #[ignore = "reserved for opt-in property and stress coverage"]
    fn metamorphic_rewrites_preserve_result_multisets(plan in generated_query_strategy()) {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("register fixture tables");
        let summary = run_metamorphic_case(&mut engine, &plan)
            .unwrap_or_else(|error| panic!("metamorphic divergence on {plan:?}: {error}"));
        prop_assert!(summary.applied_count >= 1, "no rewrite applied for {plan:?}");
    }
}

/// Always-on smoke: the deterministic fixture surface passes end to end,
/// every catalog family is exercised, and the receipt renders + validates.
#[test]
fn metamorphic_fixed_surface_passes_and_receipt_validates() {
    let mut engine = seaglass_sql::create_engine();
    register_fixture_tables(&mut engine).expect("register fixture tables");

    let mut summaries = Vec::new();
    let mut total_applied = 0usize;
    for plan in deterministic_surface() {
        let summary = run_metamorphic_case(&mut engine, &plan)
            .unwrap_or_else(|error| panic!("metamorphic divergence on {plan:?}: {error}"));
        total_applied += summary.applied_count;
        summaries.push(summary);
    }
    reconcile_families_exercised(&summaries).expect("every family exercised");

    let mut aggregate_family_counts: Vec<(&'static str, usize)> = Family::ALL
        .iter()
        .map(|family| (family.name(), 0usize))
        .collect();
    for summary in &summaries {
        for (name, count) in &summary.family_counts {
            let aggregate = aggregate_family_counts
                .iter_mut()
                .find(|(family_name, _)| family_name == name)
                .expect("family is from the closed catalog");
            aggregate.1 = aggregate.1.saturating_add(*count);
        }
    }
    let receipt_data = ReceiptData {
        seed: std::env::var(ENV_SEED).unwrap_or_else(|_| "unset".to_string()),
        case_count: std::env::var(ENV_CASES).unwrap_or_else(|_| "unset".to_string()),
        generated_query_count: summaries.len(),
        applied_rewrite_count: total_applied,
        family_counts: aggregate_family_counts,
    };
    let receipt = render_receipt(&receipt_data);
    validate_receipt(&receipt).expect("rendered receipt must validate");

    if std::env::var(ENV_REQUIRE).is_ok_and(|value| value == REQUIRE_VALUE) {
        let path = std::env::var(ENV_RECEIPT_PATH)
            .unwrap_or_else(|_| panic!("{ENV_REQUIRE} is set but {ENV_RECEIPT_PATH} is missing"));
        std::fs::write(&path, receipt).expect("write metamorphic receipt");
        println!("metamorphic receipt written to {path}");
    }
}

#[cfg(test)]
mod metamorphic_unit_tests {
    use super::*;

    fn join_plan() -> QueryPlan {
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["budget", "salary"],
            predicate: None,
            order_by: Some("salary"),
            join: Some((FIXTURE_EMP, FIXTURE_DEPT, "1 = 1".to_string())),
        }
    }

    fn single_plan() -> QueryPlan {
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "salary"],
            predicate: Some("salary > 100 AND id <= 4".to_string()),
            order_by: Some("salary"),
            join: None,
        }
    }

    fn multisets_diverge(left: &[String], right: &[String]) -> bool {
        let mut l = left.to_vec();
        let mut r = right.to_vec();
        l.sort();
        r.sort();
        l != r
    }

    #[test]
    fn every_family_preserves_results_on_its_probe() {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        for plan in [single_plan(), join_plan()] {
            let sql = plan.to_sql();
            let original = execute_lines(&mut engine, &sql).expect("probe executes");
            for entry in catalog() {
                let is_applicable = if entry.family == Family::JoinOperandSwap {
                    plan.has_join()
                } else {
                    !plan.has_join()
                };
                if !is_applicable {
                    continue;
                }
                let Some(rewritten) = apply_rewrite(entry, &plan, &sql) else {
                    panic!("{} must apply to its probe", entry.family.name());
                };
                let rows = execute_lines(&mut engine, &rewritten).unwrap_or_else(|error| {
                    panic!("{} rewrite must execute: {error}", entry.family.name())
                });
                let un_permuted = permute_rows(rows.clone(), entry.column_permutation());
                assert!(
                    !multisets_diverge(&original, &un_permuted),
                    "preserving rewrite for {} diverged:\nsql: {rewritten}\noriginal: {original:?}\nrewritten: {rows:?}",
                    entry.family.name()
                );
            }
        }
    }

    #[test]
    fn non_equivalent_counterparts_diverge_or_fail_execution() {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        for plan in [single_plan(), join_plan()] {
            let sql = plan.to_sql();
            let original = execute_lines(&mut engine, &sql).expect("probe executes");
            for entry in catalog() {
                if entry.family == Family::JoinOperandSwap && !plan.has_join() {
                    continue;
                }
                if entry.family != Family::JoinOperandSwap && plan.has_join() {
                    continue;
                }
                let broken = match entry.family {
                    Family::JoinOperandSwap => plan.to_sql_join_swapped_outer(),
                    _ => entry.non_equivalent(&sql),
                }
                .unwrap_or_else(|| panic!("{} counterpart applies", entry.family.name()));
                let outcome = execute_lines(&mut engine, &broken);
                let has_diverged = match outcome {
                    Ok(rows) => multisets_diverge(&original, &rows),
                    Err(_) => true,
                };
                assert!(
                    has_diverged,
                    "{} non-equivalent counterpart was not detected",
                    entry.family.name()
                );
            }
        }
    }

    #[test]
    fn reconciliation_fails_when_a_family_is_never_exercised() {
        let empty_summary = CaseSummary {
            applied_count: 0usize,
            family_counts: Family::ALL.iter().map(|f| (f.name(), 0usize)).collect(),
        };
        let error = reconcile_families_exercised(&[empty_summary])
            .expect_err("zero-applied families must fail reconciliation");
        assert!(error.contains("never exercised"), "{error}");
    }

    #[test]
    fn malformed_receipt_fails_naming_the_missing_field() {
        assert!(validate_receipt("not json").is_err());
        assert!(validate_receipt("[]").is_err());
        let incomplete = serde_json::json!({"schema": RECEIPT_SCHEMA, "seed": "0x1"});
        let error =
            validate_receipt(&incomplete.to_string()).expect_err("incomplete receipt must fail");
        assert!(error.contains("case_count"), "{error}");
        let wrong_schema = serde_json::json!({
            "schema": "other.v1", "seed": "x", "case_count": "1",
            "generated_query_count": 1, "applied_rewrite_count": 1, "families": {},
        });
        let error =
            validate_receipt(&wrong_schema.to_string()).expect_err("wrong schema must fail");
        assert!(error.contains("does not match"), "{error}");
    }
}
