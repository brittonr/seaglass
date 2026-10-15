#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::TimeZone;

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

#[derive(Clone, Copy)]
struct RuleIdentity<'a> {
    id: &'a str,
    name: &'a str,
}

fn fixed_timestamp() -> chrono::DateTime<chrono::Utc> {
    let timestamp = chrono::Utc.with_ymd_and_hms(
        FIXED_YEAR,
        FIXED_MONTH,
        FIXED_DAY,
        FIXED_HOUR,
        FIXED_MINUTE,
        FIXED_SECOND,
    );
    let is_single_timestamp = matches!(timestamp, chrono::LocalResult::Single(_));
    assert!(is_single_timestamp);
    if let chrono::LocalResult::Single(value) = timestamp {
        value
    } else {
        chrono::DateTime::UNIX_EPOCH
    }
}

fn ok_or_fallback<T, E: std::fmt::Debug>(result: Result<T, E>, fallback: T) -> T {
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

fn empty_rule(
    identity: RuleIdentity<'_>,
) -> seaglass_validation_core::advanced::AdvancedValidationRule {
    debug_assert!(!identity.id.is_empty());
    debug_assert!(!identity.name.is_empty());
    let now = fixed_timestamp();
    seaglass_validation_core::advanced::AdvancedValidationRule {
        id: identity.id.to_string(),
        name: identity.name.to_string(),
        description: String::new(),
        rule_type: seaglass_validation_core::advanced::RuleCategory::Custom,
        severity: seaglass_kernel::validation::Severity::Warning,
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
        execution_context: seaglass_validation_core::advanced::ExecutionContext::PostExecution,
    }
}

fn make_rule(
    identity: RuleIdentity<'_>,
) -> seaglass_validation_core::advanced::AdvancedValidationRule {
    let mut rule = empty_rule(identity);
    rule.description = format!("Test rule: {}", identity.name);
    rule
}

fn add_rule_ok(
    service: &mut seaglass_validation_core::validation::rules::ValidationRuleService,
    rule: seaglass_validation_core::advanced::AdvancedValidationRule,
) {
    let add_result = service.add_rule(rule);
    assert!(add_result.is_ok());
}

fn get_rule_or_fallback(
    service: &seaglass_validation_core::validation::rules::ValidationRuleService,
    fallback: RuleIdentity<'_>,
) -> seaglass_validation_core::advanced::AdvancedValidationRule {
    ok_or_fallback(service.get_rule(fallback.id).cloned(), empty_rule(fallback))
}

fn get_group_or_fallback(
    service: &seaglass_validation_core::validation::rules::ValidationRuleService,
    group_name: &str,
) -> Vec<seaglass_validation_core::advanced::AdvancedValidationRule> {
    let group = service
        .get_rule_group(group_name)
        .map(|rules| rules.into_iter().cloned().collect::<Vec<_>>());
    some_or_fallback(group, Vec::new())
}

#[path = "catalogcases/crudcases.rs"]
mod crudcases;
#[path = "catalogcases/groupcases.rs"]
mod groupcases;
