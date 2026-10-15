#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_validation::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation::validation::rules::{ValidationRuleError, ValidationRuleService};
use std::fmt::Debug;

const FIXED_YEAR: i32 = 2025;
const FIXED_MONTH: u32 = 6;
const FIXED_DAY: u32 = 7;
const FIXED_HOUR: u32 = 8;
const FIXED_MINUTE: u32 = 9;
const FIXED_SECOND: u32 = 10;
const FIRST_RULE_ID: &str = "r1";
const SECOND_RULE_ID: &str = "r2";
const THIRD_RULE_ID: &str = "r3";
const MISSING_RULE_ID: &str = "nope";
const MISSING_GROUP_RULE_ID: &str = "nonexistent";
const QUALITY_GROUP_ID: &str = "quality";
const DEFAULT_GROUP_ID: &str = "grp";
const FIRST_RULE_NAME: &str = "First";
const SECOND_RULE_NAME: &str = "Second";
const NULL_CHECK_NAME: &str = "Check nulls";
const SINGLE_RULE_COUNT: usize = 1;
const TWO_RULE_COUNT: usize = 2;
const EMPTY_COUNT: usize = 0;

struct RuleFixture<'a> {
    id: &'a str,
    name: &'a str,
}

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

fn ok_or_fallback<T, E: Debug>(result: Result<T, E>, fallback: T) -> T {
    assert!(result.is_ok());
    if let Ok(value) = result {
        value
    } else {
        fallback
    }
}

fn some_or_fallback<T>(value: Option<T>, fallback: T) -> T {
    assert!(value.is_some());
    if let Some(value) = value {
        value
    } else {
        fallback
    }
}

fn empty_rule(fixture: RuleFixture<'_>) -> AdvancedValidationRule {
    debug_assert!(!fixture.id.is_empty());
    debug_assert!(!fixture.name.is_empty());

    let now = fixed_timestamp();
    AdvancedValidationRule {
        id: fixture.id.to_string(),
        name: fixture.name.to_string(),
        description: String::new(),
        rule_type: RuleCategory::Custom,
        severity: Severity::Warning,
        enabled: true,
        created_at: now,
        updated_at: now,
        author: None,
        tags: Vec::new(),
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: Vec::new(),
        applies_to_columns: Vec::new(),
        execution_context: ExecutionContext::PostExecution,
    }
}

fn make_rule(fixture: RuleFixture<'_>) -> AdvancedValidationRule {
    debug_assert!(!fixture.id.is_empty());
    debug_assert!(!fixture.name.is_empty());

    let mut rule = empty_rule(fixture);
    rule.description = format!("Test rule: {}", rule.name);
    rule
}

fn add_rule_ok(service: &mut ValidationRuleService, rule: AdvancedValidationRule) {
    let add_result = service.add_rule(rule);
    assert!(add_result.is_ok());
}

fn get_rule_or_fallback(
    service: &ValidationRuleService,
    fallback: RuleFixture<'_>,
) -> AdvancedValidationRule {
    debug_assert!(!fallback.id.is_empty());
    debug_assert!(!fallback.name.is_empty());

    ok_or_fallback(service.get_rule(fallback.id).cloned(), empty_rule(fallback))
}

fn get_group_or_fallback(
    service: &ValidationRuleService,
    group_name: &str,
) -> Vec<AdvancedValidationRule> {
    let group = service
        .get_rule_group(group_name)
        .map(|rules| rules.into_iter().cloned().collect::<Vec<_>>());
    some_or_fallback(group, Vec::new())
}

#[test]
fn add_and_get_rule() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: NULL_CHECK_NAME,
        }),
    );
    let rule = get_rule_or_fallback(
        &service,
        RuleFixture {
            id: FIRST_RULE_ID,
            name: NULL_CHECK_NAME,
        },
    );
    assert_eq!(rule.name, NULL_CHECK_NAME);
}

#[test]
fn get_nonexistent_rule_fails() {
    let service = ValidationRuleService::new();
    let result = service.get_rule(MISSING_RULE_ID);
    assert!(matches!(result, Err(ValidationRuleError::RuleNotFound(_))));
}

#[test]
fn remove_rule() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: "Rule",
        }),
    );
    let removed = ok_or_fallback(
        service.remove_rule(FIRST_RULE_ID),
        empty_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: "Rule",
        }),
    );
    assert_eq!(removed.id, FIRST_RULE_ID);
    assert!(service.get_rule(FIRST_RULE_ID).is_err());
}

#[test]
fn remove_nonexistent_fails() {
    let mut service = ValidationRuleService::new();
    assert!(matches!(
        service.remove_rule(MISSING_RULE_ID),
        Err(ValidationRuleError::RuleNotFound(_))
    ));
}

#[test]
fn get_all_rules() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: FIRST_RULE_NAME,
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: SECOND_RULE_ID,
            name: SECOND_RULE_NAME,
        }),
    );
    let all_rules = service.get_all_rules();
    assert_eq!(all_rules.len(), TWO_RULE_COUNT);
}

#[test]
fn rule_queries_return_stable_name_then_id_order() {
    debug_assert!(!FIRST_RULE_ID.is_empty());
    debug_assert!(!SECOND_RULE_ID.is_empty());
    debug_assert!(!THIRD_RULE_ID.is_empty());
    debug_assert_ne!(FIRST_RULE_ID, SECOND_RULE_ID);

    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: THIRD_RULE_ID,
            name: "Beta",
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: SECOND_RULE_ID,
            name: "Alpha",
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: "Alpha",
        }),
    );

    let ordered_ids: Vec<_> = service
        .get_all_rules()
        .into_iter()
        .map(|rule| rule.id.as_str())
        .collect();

    assert_eq!(
        ordered_ids,
        vec![FIRST_RULE_ID, SECOND_RULE_ID, THIRD_RULE_ID]
    );
}

#[test]
fn get_rules_by_type() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: "Custom",
        }),
    );

    let mut data_quality_rule = make_rule(RuleFixture {
        id: SECOND_RULE_ID,
        name: "Quality",
    });
    data_quality_rule.rule_type = RuleCategory::DataQuality;
    add_rule_ok(&mut service, data_quality_rule);

    let custom_rules = service.get_rules_by_type(&RuleCategory::Custom);
    assert_eq!(custom_rules.len(), SINGLE_RULE_COUNT);
    assert_eq!(custom_rules[0].name, "Custom");
}

#[test]
fn create_rule_group() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: "Rule",
        }),
    );
    let create_result = service.create_rule_group(
        QUALITY_GROUP_ID.to_string(),
        vec![FIRST_RULE_ID.to_string()],
    );
    assert!(create_result.is_ok());
    let groups = service.list_rule_groups();
    assert_eq!(groups.len(), SINGLE_RULE_COUNT);
}

#[test]
fn get_rule_group() {
    let mut service = ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: FIRST_RULE_ID,
            name: FIRST_RULE_NAME,
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleFixture {
            id: SECOND_RULE_ID,
            name: SECOND_RULE_NAME,
        }),
    );
    let create_result = service.create_rule_group(
        DEFAULT_GROUP_ID.to_string(),
        vec![FIRST_RULE_ID.to_string()],
    );
    assert!(create_result.is_ok());
    let group = get_group_or_fallback(&service, DEFAULT_GROUP_ID);
    assert_eq!(group.len(), SINGLE_RULE_COUNT);
    assert_eq!(group[0].id, FIRST_RULE_ID);
}

#[test]
fn create_group_with_missing_rule_fails() {
    let mut service = ValidationRuleService::new();
    let result = service.create_rule_group(
        DEFAULT_GROUP_ID.to_string(),
        vec![MISSING_GROUP_RULE_ID.to_string()],
    );
    assert!(result.is_err());
}

#[test]
fn empty_service() {
    let service = ValidationRuleService::new();
    assert_eq!(service.get_all_rules().len(), EMPTY_COUNT);
    assert_eq!(service.list_rule_groups().len(), EMPTY_COUNT);
}
