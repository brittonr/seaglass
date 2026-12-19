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
const RECEIPT_REQUIRED_FIELDS: [&str; 8] = [
    "schema",
    "seed",
    "case_count",
    "generated_query_count",
    "applied_rewrite_count",
    "families",
    "eet_rules",
    "skipped",
];

include!("metamorphic/catalog.rs");
include!("metamorphic/driver.rs");
include!("metamorphic/eet.rs");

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
        // A translator refusal rejects the case instead of passing it.
        prop_assume!(summary.skipped.is_empty(), "skipped: {:?}", summary.skipped);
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
    reconcile_eet_rules_exercised(&summaries).expect("every EET rule exercised");
    let skipped: Vec<&RewriteSkip> = summaries
        .iter()
        .flat_map(|summary| &summary.skipped)
        .collect();
    assert!(
        skipped.is_empty(),
        "fixed surface must not skip rewrites: {skipped:?}"
    );

    let tally = |names: Vec<&'static str>,
                 counts: &dyn Fn(&CaseSummary) -> Vec<(&'static str, usize)>| {
        let mut totals: Vec<(&'static str, usize)> =
            names.into_iter().map(|name| (name, 0usize)).collect();
        for summary in &summaries {
            for (name, count) in counts(summary) {
                let total = totals
                    .iter_mut()
                    .find(|(total_name, _)| *total_name == name)
                    .expect("count names come from a closed set");
                total.1 = total.1.saturating_add(count);
            }
        }
        totals
    };
    let family_names: Vec<&'static str> = Family::ALL.iter().map(|family| family.name()).collect();
    let receipt_data = ReceiptData {
        seed: std::env::var(ENV_SEED).unwrap_or_else(|_| "unset".to_string()),
        case_count: std::env::var(ENV_CASES).unwrap_or_else(|_| "unset".to_string()),
        generated_query_count: summaries.len(),
        applied_rewrite_count: total_applied,
        family_counts: tally(family_names.clone(), &|summary| {
            summary.family_counts.clone()
        }),
        eet_rule_counts: tally(
            EetRule::ALL.iter().map(|rule| rule.name()).collect(),
            &|summary| {
                summary
                    .eet_rule_counts
                    .iter()
                    .map(|(rule, count)| (rule.name(), *count))
                    .collect()
            },
        ),
        skipped_counts: tally(family_names, &|summary| {
            summary
                .skipped
                .iter()
                .map(|skip| (skip.family, 1usize))
                .collect()
        }),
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
            eet_seed: 7u64,
        }
    }

    fn single_plan() -> QueryPlan {
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "salary"],
            predicate: Some("salary > 100 AND id <= 4".to_string()),
            order_by: Some("salary"),
            join: None,
            eet_seed: 11u64,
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
                    Family::ExpressionEquivalence => {
                        plan.to_sql_expression_non_equivalent(plan.eet_seed)
                    }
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
            eet_rule_counts: std::collections::BTreeMap::new(),
            skipped: Vec::new(),
        };
        let error = reconcile_families_exercised(&[empty_summary])
            .expect_err("zero-applied families must fail reconciliation");
        assert!(error.contains("never exercised"), "{error}");
    }

    #[test]
    fn eet_reconciliation_fails_when_a_rule_never_fires() {
        let mut eet_rule_counts = std::collections::BTreeMap::new();
        for rule in EetRule::ALL
            .iter()
            .filter(|rule| **rule != EetRule::CaseTrueExprThen)
        {
            eet_rule_counts.insert(*rule, 1usize);
        }
        let summary = CaseSummary {
            applied_count: 1usize,
            family_counts: Family::ALL.iter().map(|f| (f.name(), 1usize)).collect(),
            eet_rule_counts,
            skipped: Vec::new(),
        };
        let error = reconcile_eet_rules_exercised(&[summary])
            .expect_err("a rule that never fired must fail reconciliation");
        assert!(error.contains("rule-4-case-true-expr"), "{error}");
    }

    fn emp_generator() -> ExprGenerator<'static> {
        ExprGenerator {
            columns: &EMP_COLUMNS,
            max_depth: MAX_EET_EXPRESSION_DEPTH,
        }
    }

    fn count_rows(engine: &mut seaglass_sql::engine::WasmEngine, predicate: &str) -> usize {
        execute_lines(
            engine,
            &format!("SELECT id FROM {FIXTURE_EMP} WHERE {predicate}"),
        )
        .unwrap_or_else(|error| panic!("{predicate}: {error}"))
        .len()
    }

    #[test]
    fn true_and_false_expr_are_constant_for_random_predicates() {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        let generator = emp_generator();
        for seed in 0u64..48u64 {
            let mut rng = EetRng::new(seed);
            let p = generator.generate(&mut rng, SqlType::Bool, MAX_EET_EXPRESSION_DEPTH);
            let always = true_expr(&mut rng, &p).render(EetMutation::None);
            let never = false_expr(&mut rng, &p).render(EetMutation::None);
            assert_eq!(
                count_rows(&mut engine, &always),
                8usize,
                "true_expr: {always}"
            );
            assert_eq!(
                count_rows(&mut engine, &never),
                0usize,
                "false_expr: {never}"
            );
        }
    }

    #[test]
    fn eet_generation_and_rewrites_respect_bounds() {
        let bounds = EetBounds::default();
        validate_eet_bounds(&bounds).expect("default EET bounds valid");
        let generator = emp_generator();
        for seed in 0u64..256u64 {
            let mut rng = EetRng::new(seed);
            for sql_type in [SqlType::Int, SqlType::Text, SqlType::Bool] {
                let expr = generator.generate(&mut rng, sql_type, MAX_EET_EXPRESSION_DEPTH);
                assert!(expr.depth() <= bounds.max_expression_depth, "{expr:?}");
                assert_eq!(expr.sql_type(), sql_type, "{expr:?}");
            }
            let plan = QueryPlan {
                eet_seed: seed,
                ..single_plan()
            };
            let rewrite = plan
                .to_sql_expression_equivalent(seed, &bounds, EetMutation::None)
                .expect("single-table plan is EET-applicable");
            let used: usize = rewrite
                .rules
                .iter()
                .filter(|(rule, _)| **rule != EetRule::Unchanged)
                .map(|(_, count)| *count)
                .sum();
            assert!(
                used <= bounds.max_rewrites,
                "{used} rewrites: {}",
                rewrite.sql
            );
        }
    }

    #[test]
    fn eet_bound_violations_are_named() {
        let too_deep = EetBounds {
            max_expression_depth: MAX_EET_EXPRESSION_DEPTH + 1usize,
            ..EetBounds::default()
        };
        assert!(validate_eet_bounds(&too_deep)
            .expect_err("depth cap")
            .contains("expression depth cap"));
        let no_rewrites = EetBounds {
            max_rewrites: 0usize,
            ..EetBounds::default()
        };
        assert!(validate_eet_bounds(&no_rewrites)
            .expect_err("rewrite cap")
            .contains("rewrite count cap"));
        let too_many = EetBounds {
            max_rewrites: MAX_EET_REWRITES + 1usize,
            ..EetBounds::default()
        };
        assert!(validate_eet_bounds(&too_many)
            .expect_err("rewrite cap")
            .contains("rewrite count cap"));
    }

    #[test]
    fn every_eet_rule_preserves_results_on_a_nullable_column() {
        // Rules 1-2 (boolean only) apply to a nullable boolean predicate;
        // rules 3-7 apply to both it and a nullable text column, so NULL
        // rows reach every branch.
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        let original = execute_lines(&mut engine, "SELECT id, dept FROM emp WHERE active = true")
            .expect("original executes");
        let dept = Expr::Column("dept".to_string(), SqlType::Text);
        let predicate =
            parse_generated_predicate("active = true", &EMP_COLUMNS).expect("predicate parses");
        for seed in 0u64..16u64 {
            for rule in EetRule::ALL {
                let mut rewriter = EetRewriter::new(seed, &EMP_COLUMNS, &EetBounds::default());
                let is_boolean_only = rule == EetRule::FalseExprOr || rule == EetRule::TrueExprAnd;
                let projection = if is_boolean_only {
                    dept.clone()
                } else {
                    rewriter.apply_rule(rule, dept.clone())
                };
                let filter = rewriter.apply_rule(rule, predicate.clone());
                let sql = format!(
                    "SELECT id, {} AS dept FROM emp WHERE {}",
                    projection.render(EetMutation::None),
                    filter.render(EetMutation::None)
                );
                let rows = execute_lines(&mut engine, &sql)
                    .unwrap_or_else(|error| panic!("{}: {error}", rule.name()));
                assert!(
                    !multisets_diverge(&original, &rows),
                    "{} diverged:\nsql: {sql}\noriginal: {original:?}\nrewritten: {rows:?}",
                    rule.name()
                );
            }
        }
    }

    #[test]
    fn seeded_case_is_null_mistranslation_is_detected() {
        // Rule 4 with p = (dept = 'eng'): p is NULL for the two NULL-dept
        // rows, so true_expr(p) relies on its IS NULL operand there. A
        // translator that reads IS NULL as IS NOT NULL inside the CASE
        // condition falls through to e' = 'x' on those rows.
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        let original =
            execute_lines(&mut engine, "SELECT id, dept FROM emp").expect("original executes");
        let dept = Expr::Column("dept".to_string(), SqlType::Text);
        let p = Expr::Compare(
            CompareOp::Eq,
            Box::new(dept.clone()),
            Box::new(Expr::Text("eng".to_string())),
        );
        let transformed = Expr::Case {
            condition: Box::new(true_expr(&mut EetRng::new(3u64), &p)),
            then: Box::new(dept),
            otherwise: Box::new(Expr::Text("x".to_string())),
        };
        let render = |mutation| {
            format!(
                "SELECT id, {} AS dept FROM emp",
                transformed.render(mutation)
            )
        };
        let correct = execute_lines(&mut engine, &render(EetMutation::None)).expect("runs");
        assert!(!multisets_diverge(&original, &correct), "{correct:?}");
        let mutated_sql = render(EetMutation::CaseConditionIsNullFlipped);
        assert!(mutated_sql.contains("IS NOT NULL"), "{mutated_sql}");
        let mutated = execute_lines(&mut engine, &mutated_sql).expect("runs");
        assert!(
            multisets_diverge(&original, &mutated),
            "mutation not detected: {mutated_sql}"
        );
    }

    #[test]
    fn seeded_case_is_null_mistranslation_fails_the_generated_family() {
        // Through the full driver: across a fixed seed range every unmutated
        // run passes and the mutated runs report an expression-equivalence
        // divergence.
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        let mut detected = 0usize;
        for seed in 0u64..32u64 {
            for plan in deterministic_surface() {
                let plan = QueryPlan {
                    eet_seed: seed.wrapping_mul(EET_VARIANTS_PER_PLAN),
                    ..plan
                };
                run_metamorphic_case(&mut engine, &plan)
                    .unwrap_or_else(|error| panic!("unmutated {plan:?}: {error}"));
                if let Err(error) = run_metamorphic_case_with(
                    &mut engine,
                    &plan,
                    EetMutation::CaseConditionIsNullFlipped,
                ) {
                    assert!(error.contains("family expression-equivalence"), "{error}");
                    detected += 1usize;
                }
            }
        }
        assert!(
            detected > 0usize,
            "seeded IS NULL mistranslation never detected"
        );
    }

    #[test]
    fn eet_outside_its_grammar_is_reported_as_skipped() {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        let plan = QueryPlan {
            predicate: Some("dept LIKE 'e%'".to_string()),
            ..single_plan()
        };
        let summary = run_metamorphic_case(&mut engine, &plan).expect("other families pass");
        let eet_applied = summary
            .family_counts
            .iter()
            .find(|(name, _)| *name == Family::ExpressionEquivalence.name())
            .map(|(_, count)| *count);
        assert_eq!(
            eet_applied,
            Some(0usize),
            "a skip is never counted as applied"
        );
        assert!(
            summary
                .skipped
                .iter()
                .any(|skip| skip.family == "expression-equivalence"
                    && skip.reason.contains("outside the EET predicate grammar")),
            "{:?}",
            summary.skipped
        );
    }

    #[test]
    fn translator_refusals_are_classified_as_unsupported() {
        let mut engine = seaglass_sql::create_engine();
        register_fixture_tables(&mut engine).expect("fixture tables");
        match execute_classified_lines(
            &mut engine,
            "SELECT id FROM emp WHERE CURRENT_TIMESTAMP(12) IS NOT NULL",
        ) {
            Err(RewriteQueryError::Unsupported(reason)) => {
                assert!(reason.contains("precision"), "{reason}");
            }
            other => panic!("expected an unsupported refusal, got {other:?}"),
        }
        match execute_classified_lines(&mut engine, "SELECT missing FROM emp") {
            Err(RewriteQueryError::Failed(_)) => {}
            other => panic!("a missing column is a failure, not a skip: {other:?}"),
        }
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
            "eet_rules": {}, "skipped": {},
        });
        let error =
            validate_receipt(&wrong_schema.to_string()).expect_err("wrong schema must fail");
        assert!(error.contains("does not match"), "{error}");
    }
}
