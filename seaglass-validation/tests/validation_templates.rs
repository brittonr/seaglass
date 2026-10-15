#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_validation::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation::validation::templates::{
    RuleTemplate, ValidationTemplate, ValidationTemplateService,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

const FIXED_YEAR: i32 = 2025;
const FIXED_MONTH: u32 = 6;
const FIXED_DAY: u32 = 7;
const FIXED_HOUR: u32 = 8;
const FIXED_MINUTE: u32 = 9;
const FIXED_SECOND: u32 = 10;
const DATA_QUALITY_TEMPLATE_ID: &str = "data_quality_basic";
const SCHEMA_TEMPLATE_ID: &str = "schema_type_check";
const DATA_QUALITY_CATEGORY: &str = "Data Quality";
const SCHEMA_CATEGORY: &str = "Schema";
const BASIC_DATA_QUALITY_NAME: &str = "Basic Data Quality";
const SCHEMA_TYPE_CHECK_NAME: &str = "Schema Type Check";
const ALPHA_TEMPLATE_NAME: &str = "Alpha Check";
const FIRST_ALPHA_TEMPLATE_ID: &str = "data_quality_alpha_1";
const SECOND_ALPHA_TEMPLATE_ID: &str = "data_quality_alpha_2";
const SCHEMA_AUDIT_TEMPLATE_ID: &str = "schema_audit";
const SCHEMA_AUDIT_TEMPLATE_NAME: &str = "Schema Audit";
const RULE_TEMPLATE_ID: &str = "rule-template-1";
const RULE_TEMPLATE_NAME: &str = "test_rule";
const RULE_TEMPLATE_COLUMN_PARAM: &str = "column";
const RULE_TEMPLATE_COLUMN_VALUE: &str = "customer_id";

struct TemplateFallback<'a> {
    id: &'a str,
    name: &'a str,
    category: &'a str,
    rule_type: RuleCategory,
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

fn fallback_rule_template(rule_type: RuleCategory) -> RuleTemplate {
    RuleTemplate {
        rule_type,
        severity: Severity::Warning,
        execution_context: ExecutionContext::PostExecution,
        data_quality_template: None,
        cross_pipeline_template: None,
        template_expression: None,
    }
}

fn fallback_template(fallback: TemplateFallback<'_>) -> ValidationTemplate {
    debug_assert!(!fallback.id.is_empty());
    debug_assert!(!fallback.name.is_empty());
    debug_assert!(!fallback.category.is_empty());

    ValidationTemplate {
        id: fallback.id.to_string(),
        name: fallback.name.to_string(),
        description: String::new(),
        category: fallback.category.to_string(),
        rule_type: fallback.rule_type,
        expression_template: String::new(),
        parameters: Vec::new(),
        severity: "warning".to_string(),
        tags: HashSet::new(),
        rule_template: fallback_rule_template(fallback.rule_type),
    }
}

fn template_or_fallback(
    service: &ValidationTemplateService,
    fallback: TemplateFallback<'_>,
) -> ValidationTemplate {
    debug_assert!(!fallback.id.is_empty());
    ok_or_fallback(
        service.get_template(fallback.id).cloned(),
        fallback_template(fallback),
    )
}

fn add_template_ok(service: &mut ValidationTemplateService, template: ValidationTemplate) {
    let add_result = service.add_template(template);
    assert!(add_result.is_ok());
}

fn all_template_keys(service: &ValidationTemplateService) -> Vec<(String, String, String)> {
    service
        .get_all_templates()
        .into_iter()
        .map(|template| {
            (
                template.category.clone(),
                template.name.clone(),
                template.id.clone(),
            )
        })
        .collect()
}

fn category_template_keys(
    service: &ValidationTemplateService,
    category: &str,
) -> Vec<(String, String)> {
    service
        .get_templates_by_category(category)
        .into_iter()
        .map(|template| (template.name.clone(), template.id.clone()))
        .collect()
}

fn type_template_keys(
    service: &ValidationTemplateService,
    rule_type: &RuleCategory,
) -> Vec<(String, String, String)> {
    service
        .get_templates_by_type(rule_type)
        .into_iter()
        .map(|template| {
            (
                template.category.clone(),
                template.name.clone(),
                template.id.clone(),
            )
        })
        .collect()
}

fn seed_ordering_templates(service: &mut ValidationTemplateService) -> RuleCategory {
    debug_assert!(!DATA_QUALITY_TEMPLATE_ID.is_empty());
    debug_assert!(!SCHEMA_TEMPLATE_ID.is_empty());
    debug_assert!(!ALPHA_TEMPLATE_NAME.is_empty());
    debug_assert_ne!(FIRST_ALPHA_TEMPLATE_ID, SECOND_ALPHA_TEMPLATE_ID);

    let base_template = template_or_fallback(
        service,
        TemplateFallback {
            id: DATA_QUALITY_TEMPLATE_ID,
            name: BASIC_DATA_QUALITY_NAME,
            category: DATA_QUALITY_CATEGORY,
            rule_type: RuleCategory::Custom,
        },
    );

    let mut later_template = base_template.clone();
    later_template.id = SECOND_ALPHA_TEMPLATE_ID.to_string();
    later_template.name = ALPHA_TEMPLATE_NAME.to_string();
    later_template.category = DATA_QUALITY_CATEGORY.to_string();

    let mut earlier_template = base_template;
    earlier_template.id = FIRST_ALPHA_TEMPLATE_ID.to_string();
    earlier_template.name = ALPHA_TEMPLATE_NAME.to_string();
    earlier_template.category = DATA_QUALITY_CATEGORY.to_string();

    let rule_type = earlier_template.rule_type;

    let mut schema_template = template_or_fallback(
        service,
        TemplateFallback {
            id: SCHEMA_TEMPLATE_ID,
            name: SCHEMA_TYPE_CHECK_NAME,
            category: SCHEMA_CATEGORY,
            rule_type: RuleCategory::Schema,
        },
    );
    schema_template.id = SCHEMA_AUDIT_TEMPLATE_ID.to_string();
    schema_template.name = SCHEMA_AUDIT_TEMPLATE_NAME.to_string();

    add_template_ok(service, later_template);
    add_template_ok(service, earlier_template);
    add_template_ok(service, schema_template);

    rule_type
}

fn empty_advanced_rule(now: DateTime<Utc>) -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: RULE_TEMPLATE_ID.to_string(),
        name: RULE_TEMPLATE_NAME.to_string(),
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
        execution_context: ExecutionContext::PostNode,
    }
}

#[test]
fn new_service_has_builtin_templates() {
    let service = ValidationTemplateService::new();
    let all_templates = service.get_all_templates();
    assert!(!all_templates.is_empty(), "should have built-in templates");
}

#[test]
fn get_template_by_id() {
    let service = ValidationTemplateService::new();
    let all_templates = service.get_all_templates();
    if let Some(first_template) = all_templates.first() {
        let result = service.get_template(&first_template.id);
        assert!(
            result.is_ok(),
            "should find template by id: {}",
            first_template.id
        );
    }
}

#[test]
fn get_template_not_found() {
    let service = ValidationTemplateService::new();
    let result = service.get_template("nonexistent_template_xyz");
    assert!(result.is_err());
}

#[test]
fn get_categories() {
    let service = ValidationTemplateService::new();
    let categories = service.get_categories();
    assert!(!categories.is_empty(), "should have at least one category");
}

#[test]
fn get_templates_by_category() {
    let service = ValidationTemplateService::new();
    let categories = service.get_categories();
    if let Some(category) = categories.first() {
        let templates = service.get_templates_by_category(category);
        assert!(
            !templates.is_empty(),
            "category '{category}' should have templates"
        );
    }
}

#[test]
fn template_queries_return_stable_category_name_then_id_order() {
    let mut service = ValidationTemplateService::new();
    let rule_type = seed_ordering_templates(&mut service);

    let all_keys = all_template_keys(&service);
    let category_keys = category_template_keys(&service, DATA_QUALITY_CATEGORY);
    let type_keys = type_template_keys(&service, &rule_type);

    assert!(all_keys.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(
        category_keys,
        vec![
            (
                ALPHA_TEMPLATE_NAME.to_string(),
                FIRST_ALPHA_TEMPLATE_ID.to_string(),
            ),
            (
                ALPHA_TEMPLATE_NAME.to_string(),
                SECOND_ALPHA_TEMPLATE_ID.to_string(),
            ),
            (
                BASIC_DATA_QUALITY_NAME.to_string(),
                DATA_QUALITY_TEMPLATE_ID.to_string(),
            ),
        ]
    );
    assert!(type_keys.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn create_rule_from_template() {
    let service = ValidationTemplateService::new();
    let now = fixed_timestamp();
    let mut parameters = HashMap::new();
    parameters.insert(
        RULE_TEMPLATE_COLUMN_PARAM.to_string(),
        RULE_TEMPLATE_COLUMN_VALUE.to_string(),
    );

    let result = ok_or_fallback(
        service.create_rule_from_template(
            DATA_QUALITY_TEMPLATE_ID,
            RULE_TEMPLATE_ID.to_string(),
            RULE_TEMPLATE_NAME.to_string(),
            parameters,
            now,
        ),
        empty_advanced_rule(now),
    );

    assert_eq!(result.id, RULE_TEMPLATE_ID);
    assert_eq!(result.name, RULE_TEMPLATE_NAME);
    assert_eq!(result.created_at, now);
    assert_eq!(result.updated_at, now);
}

#[test]
fn templates_have_non_empty_names() {
    let service = ValidationTemplateService::new();
    for template in service.get_all_templates() {
        assert!(
            !template.name.is_empty(),
            "template name should not be empty"
        );
        assert!(
            !template.description.is_empty(),
            "template description should not be empty"
        );
    }
}
