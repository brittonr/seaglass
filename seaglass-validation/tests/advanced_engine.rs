#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use polars::{df, prelude::DataFrame};
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::Severity;
use seaglass_validation::advanced::{
    AdvancedValidationEngine, AdvancedValidationRule, ExecutionContext, RuleCategory,
    ValidationExpression, ValidationValue,
};

const FIXED_YEAR: i32 = 2025;
const FIXED_MONTH: u32 = 7;
const FIXED_DAY: u32 = 8;
const FIXED_HOUR: u32 = 9;
const FIXED_MINUTE: u32 = 10;
const FIXED_SECOND: u32 = 11;
const SUGGESTION_ID: &str = "auto_outlier_value";
const FIRST_RULE_ID: &str = "rule-1";
const SECOND_RULE_ID: &str = "rule-2";
const THIRD_RULE_ID: &str = "rule-3";

fn fixed_timestamp() -> DateTime<Utc> {
    let timestamp = Utc.with_ymd_and_hms(
        FIXED_YEAR,
        FIXED_MONTH,
        FIXED_DAY,
        FIXED_HOUR,
        FIXED_MINUTE,
        FIXED_SECOND,
    );
    let is_single_timestamp = matches!(timestamp, LocalResult::Single(_));
    assert!(is_single_timestamp);
    if let LocalResult::Single(value) = timestamp {
        value
    } else {
        DateTime::UNIX_EPOCH
    }
}

fn suggestion_df() -> DataFrame {
    let dataframe_result = df!("value" => [1_i64, 2, 3]);
    assert!(dataframe_result.is_ok());
    if let Ok(dataframe) = dataframe_result {
        dataframe
    } else {
        DataFrame::empty()
    }
}

fn add_rule_ok(engine: &mut AdvancedValidationEngine, rule: AdvancedValidationRule) {
    let add_result = engine.add_rule(rule);
    assert!(add_result.is_ok());
}

fn pipeline_with_input_node() -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.add_node(Some("Input".to_string()), Some("original".to_string()))
        .expect("valid fixture source selector");
    pipeline
}

struct CustomRuleSpec<'a> {
    id: &'a str,
    name: &'a str,
}

fn make_custom_rule(now: DateTime<Utc>) -> AdvancedValidationRule {
    make_named_custom_rule(
        CustomRuleSpec {
            id: FIRST_RULE_ID,
            name: "Always passes",
        },
        now,
    )
}

fn make_named_custom_rule(spec: CustomRuleSpec<'_>, now: DateTime<Utc>) -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        description: "Test rule".to_string(),
        rule_type: RuleCategory::Custom,
        severity: Severity::Warning,
        enabled: true,
        created_at: now,
        updated_at: now,
        author: Some("tester".to_string()),
        tags: vec!["engine".to_string()],
        custom_expression: Some(ValidationExpression::Literal(ValidationValue::Boolean(
            true,
        ))),
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: vec![],
        applies_to_columns: vec![],
        execution_context: ExecutionContext::PostNode,
    }
}

#[test]
fn validate_pipeline_at_uses_explicit_timestamp_and_zero_duration() {
    let now = fixed_timestamp();
    let mut engine = AdvancedValidationEngine::new();
    add_rule_ok(&mut engine, make_custom_rule(now));

    let pipeline = pipeline_with_input_node();
    let results =
        engine.validate_pipeline_at(&pipeline, ExecutionContext::PostNode, None, None, now);

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].executed_at, now);
    assert_eq!(results[0].duration_ms, 0);
    assert!(results[0].passed);
}

#[test]
fn suggest_rules_at_uses_explicit_timestamp() {
    let now = fixed_timestamp();
    let engine = AdvancedValidationEngine::new();
    let dataframe = suggestion_df();

    let suggestions = engine.suggest_rules_at(&dataframe, now);

    assert!(suggestions.is_ok());
    if let Ok(suggestions) = suggestions {
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].created_at, now);
        assert_eq!(suggestions[0].updated_at, now);
        assert_eq!(suggestions[0].id, SUGGESTION_ID);
    }
}

#[test]
fn engine_rule_queries_and_results_use_stable_name_then_id_order() {
    let now = fixed_timestamp();
    let mut engine = AdvancedValidationEngine::new();
    add_rule_ok(
        &mut engine,
        make_named_custom_rule(
            CustomRuleSpec {
                id: THIRD_RULE_ID,
                name: "Beta",
            },
            now,
        ),
    );
    add_rule_ok(
        &mut engine,
        make_named_custom_rule(
            CustomRuleSpec {
                id: SECOND_RULE_ID,
                name: "Alpha",
            },
            now,
        ),
    );
    add_rule_ok(
        &mut engine,
        make_named_custom_rule(
            CustomRuleSpec {
                id: FIRST_RULE_ID,
                name: "Alpha",
            },
            now,
        ),
    );

    let ordered_ids: Vec<_> = engine
        .get_rules()
        .into_iter()
        .map(|rule| rule.id.as_str())
        .collect();
    assert_eq!(
        ordered_ids,
        vec![FIRST_RULE_ID, SECOND_RULE_ID, THIRD_RULE_ID]
    );

    let pipeline = pipeline_with_input_node();
    let result_ids: Vec<_> = engine
        .validate_pipeline_at(&pipeline, ExecutionContext::PostNode, None, None, now)
        .into_iter()
        .map(|result| result.rule_id)
        .collect();
    assert_eq!(
        result_ids,
        vec![FIRST_RULE_ID, SECOND_RULE_ID, THIRD_RULE_ID]
    );
}
