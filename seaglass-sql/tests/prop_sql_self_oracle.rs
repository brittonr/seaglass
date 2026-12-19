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
const RECEIPT_REQUIRED_FIELDS: [&str; 10] = [
    "schema",
    "seed",
    "case_count",
    "generated_query_count",
    "tlp_partition_count",
    "norec_variant_count",
    "bounds",
    "tlp_feature_counts",
    "skipped_feature_counts",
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
    fn generated_self_oracles_agree(
        plan in generated_oracle_strategy(),
        rows in generated_fixture_strategy(),
    ) {
        let bounds = GenerationBounds::default();
        let mut engine = seaglass_sql::create_engine();
        register_fixture_rows(&mut engine, &rows, &bounds).expect("register generated fixture");
        let outcome = run_self_oracle_case(&mut engine, &plan).unwrap_or_else(|error| {
            panic!("self-oracle divergence on {plan:?} over {rows:?}: {error}")
        });
        // A translator refusal rejects the case instead of passing it.
        prop_assume!(outcome.skipped.is_none(), "skipped: {:?}", outcome.skipped);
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
    let mut tally = FeatureTally::default();
    for plan in &plans {
        let outcome = run_self_oracle_case(&mut engine, plan)
            .unwrap_or_else(|error| panic!("self-oracle divergence on {plan:?}: {error}"));
        tlp_partition_count = tlp_partition_count.saturating_add(outcome.tlp_partitions);
        norec_variant_count = norec_variant_count.saturating_add(outcome.norec_variants);
        tally.record(&outcome);
    }
    reconcile_tlp_features(&tally).expect("every TLP feature passes on the fixed surface");

    let receipt = render_self_oracle_receipt(&SelfOracleReceipt {
        seed: std::env::var(ENV_SEED).unwrap_or_else(|_| "unset".to_string()),
        case_count: std::env::var(ENV_CASES).unwrap_or_else(|_| "unset".to_string()),
        generated_query_count: plans.len(),
        tlp_partition_count,
        norec_variant_count,
        bounds,
        tlp_feature_counts: tally.passed.clone(),
        skipped_feature_counts: tally.skipped_counts(),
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
        let outcome = run_tlp_case(&mut engine, &plan, TlpMutation::None)
            .expect("TLP runs")
            .expect_passed("WHERE plan");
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

    fn fixture_engine() -> seaglass_sql::engine::WasmEngine {
        let mut engine = seaglass_sql::create_engine();
        register_self_oracle_fixture(&mut engine).expect("fixture");
        engine
    }

    fn clause_plan(
        projections: Vec<&'static str>,
        subject: &str,
        clause: OracleClause,
    ) -> OraclePlan {
        OraclePlan::new(projections, None, subject)
            .and_then(|plan| plan.with_clause(clause))
            .expect("valid clause plan")
    }

    fn aggregate_plan(
        function: AggregateFunction,
        argument: &'static str,
        subject: &str,
    ) -> OraclePlan {
        let aggregate = AggregateCall::new(function, argument).expect("valid aggregate");
        clause_plan(vec![argument], subject, OracleClause::Aggregate(aggregate))
    }

    /// The unmutated oracle passes on `plan`, and `mutation` makes it diverge
    /// with a diagnostic naming the mutation and the feature.
    fn assert_mutation_detected(plan: &OraclePlan, mutation: TlpMutation) {
        let mut engine = fixture_engine();
        run_tlp_case(&mut engine, plan, TlpMutation::None)
            .unwrap_or_else(|error| panic!("unmutated {plan:?} must pass: {error}"))
            .expect_passed("unmutated clause plan");
        let error = run_tlp_case(&mut engine, plan, mutation)
            .expect_err("broken partition recombination must diverge");
        assert!(error.contains("TLP divergence"), "{error}");
        assert!(error.contains(mutation.name()), "{error}");
        assert!(error.contains(plan.clause.feature()), "{error}");
    }

    #[test]
    fn translator_refusal_is_reported_as_skipped_not_passed() {
        // The translator refuses a timestamp precision above 9 as
        // unsupported; the case is a skip tagged with its feature.
        let aggregate =
            AggregateCall::new(AggregateFunction::Count, COUNT_STAR).expect("valid aggregate");
        let plan = clause_plan(
            vec!["id"],
            "CURRENT_TIMESTAMP(12) IS NOT NULL",
            OracleClause::Aggregate(aggregate),
        );
        let mut engine = fixture_engine();
        match run_tlp_case(&mut engine, &plan, TlpMutation::None).expect("refusal is not an error")
        {
            TlpVerdict::Skipped(skip) => {
                assert_eq!(skip.feature, "count");
                assert!(skip.reason.contains("precision"), "{}", skip.reason);
            }
            TlpVerdict::Passed(outcome) => panic!("refused case must not pass: {outcome:?}"),
        }
        let outcome = run_self_oracle_case(&mut engine, &plan).expect("refusal is not an error");
        let mut tally = FeatureTally::default();
        tally.record(&outcome);
        assert!(tally.passed.is_empty(), "{:?}", tally.passed);
        assert_eq!(tally.skipped_counts().get("count"), Some(&1usize));
        // A real failure (unknown column) stays an error.
        let broken = clause_plan(vec!["id"], "missing > 1", OracleClause::Distinct);
        assert!(run_tlp_case(&mut engine, &broken, TlpMutation::None).is_err());
    }

    #[test]
    fn min_oracle_detects_dropped_false_class() {
        // The false class of `value > 20` holds the minimum (10).
        let plan = aggregate_plan(AggregateFunction::Min, "value", "value > 20");
        assert_mutation_detected(&plan, TlpMutation::DropFalseClass);
    }

    #[test]
    fn max_oracle_detects_dropped_null_class() {
        // Row 8 (the maximum id) has a NULL category.
        let plan = aggregate_plan(AggregateFunction::Max, "id", "category = 'c'");
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn sum_oracle_detects_dropped_null_class() {
        let plan = aggregate_plan(AggregateFunction::Sum, "value", "active = true");
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn sum_of_an_empty_partition_is_null_and_adds_nothing() {
        // No row has value > 100, so the true partition's SUM is NULL.
        let plan = aggregate_plan(AggregateFunction::Sum, "value", "value > 100");
        let mut engine = fixture_engine();
        let queries = build_tlp_queries(&plan, TlpMutation::None);
        let truthy = execute_oracle_rows(&mut engine, &queries.truthy).expect("truthy runs");
        assert_eq!(truthy, vec![vec!["NULL".to_string()]]);
        run_tlp_case(&mut engine, &plan, TlpMutation::None)
            .expect("SUM recombination tolerates a NULL partition")
            .expect_passed("SUM over an empty partition");
    }

    #[test]
    fn count_oracle_detects_dropped_null_class() {
        let plan = aggregate_plan(AggregateFunction::Count, COUNT_STAR, "active = true");
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn avg_oracle_detects_average_of_averages() {
        // Partition sizes differ (4, 1, 2 non-NULL values), so averaging the
        // partition averages is wrong.
        let plan = aggregate_plan(AggregateFunction::Avg, "value", "active = true");
        assert_mutation_detected(&plan, TlpMutation::AverageOfAverages);
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn distinct_oracle_detects_multiset_union() {
        // Categories a, b, and c each occur in two truth classes.
        let plan = clause_plan(vec!["category"], "active = true", OracleClause::Distinct);
        assert_mutation_detected(&plan, TlpMutation::MultisetUnion);
    }

    #[test]
    fn group_by_oracle_compares_per_group_key() {
        let aggregate =
            AggregateCall::new(AggregateFunction::Count, COUNT_STAR).expect("valid aggregate");
        let plan = clause_plan(
            vec!["category"],
            "active = true",
            OracleClause::GroupBy {
                key: "category",
                aggregate,
            },
        );
        // Group b loses row 3 (NULL active) without the null class.
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn group_by_recombination_keeps_group_keys_apart() {
        // Every group's SUM recombines separately: a whole-table SUM would
        // collapse four groups into one row.
        let aggregate =
            AggregateCall::new(AggregateFunction::Sum, "value").expect("valid aggregate");
        let plan = clause_plan(
            vec!["category"],
            "value > 20",
            OracleClause::GroupBy {
                key: "category",
                aggregate,
            },
        );
        let outcome = run_tlp_case(&mut fixture_engine(), &plan, TlpMutation::None)
            .expect("GROUP BY runs")
            .expect_passed("GROUP BY plan");
        assert_eq!(outcome.original_rows, 4usize, "groups a, b, c, and NULL");
        assert_eq!(outcome.partition_rows, 4usize);
    }

    #[test]
    fn having_oracle_partitions_the_having_predicate() {
        let aggregate =
            AggregateCall::new(AggregateFunction::Sum, "value").expect("valid aggregate");
        let plan = clause_plan(
            vec!["category"],
            "category = 'c'",
            OracleClause::Having {
                key: "category",
                aggregate,
            },
        );
        let queries = build_tlp_queries(&plan, TlpMutation::None);
        assert!(
            queries
                .nullish
                .ends_with("GROUP BY category HAVING (category = 'c') IS NULL"),
            "{}",
            queries.nullish
        );
        // The NULL category group is the HAVING predicate's null class.
        assert_mutation_detected(&plan, TlpMutation::DropNullClass);
    }

    #[test]
    fn feature_reconciliation_fails_when_a_feature_only_skipped() {
        let mut tally = FeatureTally::default();
        for feature in TLP_FEATURES.iter().filter(|feature| **feature != "having") {
            tally.passed.insert(feature, 1usize);
        }
        tally.skipped.push(OracleSkip {
            feature: "having",
            reason: "translator refused HAVING".to_string(),
        });
        let error = reconcile_tlp_features(&tally).expect_err("skipped feature is not a pass");
        assert!(error.contains("never passed: having"), "{error}");
        assert!(error.contains("translator refused HAVING"), "{error}");
        assert_eq!(tally.skipped_counts().get("having"), Some(&1usize));
    }

    #[test]
    fn generated_fixture_rows_respect_the_row_cap() {
        let bounds = GenerationBounds::default();
        let oversized: Vec<FixtureRow> = std::iter::repeat_n(
            FixtureRow {
                value: Some(1i64),
                category: None,
                active: None,
            },
            MAX_FIXTURE_ROWS + 1usize,
        )
        .collect();
        let error = register_fixture_rows(&mut seaglass_sql::create_engine(), &oversized, &bounds)
            .expect_err("oversized fixture rejected");
        assert!(error.contains("row cap"), "{error}");
    }

    #[test]
    fn invalid_clause_constructs_are_named() {
        let error =
            AggregateCall::new(AggregateFunction::Sum, COUNT_STAR).expect_err("SUM(*) rejected");
        assert!(error.contains("unsupported construct"), "{error}");
        let error = AggregateCall::new(AggregateFunction::Min, "category")
            .expect_err("non-numeric aggregate rejected");
        assert!(error.contains("unsupported construct"), "{error}");
        let aggregate =
            AggregateCall::new(AggregateFunction::Count, COUNT_STAR).expect("valid aggregate");
        let error = OraclePlan::new(vec!["id"], None, "value > 20")
            .and_then(|plan| {
                plan.with_clause(OracleClause::GroupBy {
                    key: "id",
                    aggregate,
                })
            })
            .expect_err("unsupported group key rejected");
        assert!(error.contains("unsupported construct"), "{error}");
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
