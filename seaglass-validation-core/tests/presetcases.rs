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

#[derive(Clone, Copy)]
struct TemplateSpec<'a> {
    id: &'a str,
    name: &'a str,
    category: &'a str,
    rule_type: seaglass_validation_core::advanced::RuleCategory,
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

fn fallback_rule_template(
    rule_type: seaglass_validation_core::advanced::RuleCategory,
) -> seaglass_validation_core::validation::templates::RuleTemplate {
    seaglass_validation_core::validation::templates::RuleTemplate {
        rule_type,
        severity: seaglass_kernel::validation::Severity::Warning,
        execution_context: seaglass_validation_core::advanced::ExecutionContext::PostExecution,
        data_quality_template: None,
        cross_pipeline_template: None,
        template_expression: None,
    }
}

fn fallback_template(
    spec: TemplateSpec<'_>,
) -> seaglass_validation_core::validation::templates::ValidationTemplate {
    seaglass_validation_core::validation::templates::ValidationTemplate {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        description: String::new(),
        category: spec.category.to_string(),
        rule_type: spec.rule_type,
        expression_template: String::new(),
        parameters: Vec::new(),
        severity: "warning".to_string(),
        tags: std::collections::HashSet::new(),
        rule_template: fallback_rule_template(spec.rule_type),
    }
}

fn template_or_fallback(
    service: &seaglass_validation_core::validation::templates::ValidationTemplateService,
    fallback: TemplateSpec<'_>,
) -> seaglass_validation_core::validation::templates::ValidationTemplate {
    ok_or_fallback(
        service.get_template(fallback.id).cloned(),
        fallback_template(fallback),
    )
}

fn add_template_ok(
    service: &mut seaglass_validation_core::validation::templates::ValidationTemplateService,
    template: seaglass_validation_core::validation::templates::ValidationTemplate,
) {
    let add_result = service.add_template(template);
    assert!(add_result.is_ok());
}

fn all_template_keys(
    service: &seaglass_validation_core::validation::templates::ValidationTemplateService,
) -> Vec<(String, String, String)> {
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
    service: &seaglass_validation_core::validation::templates::ValidationTemplateService,
    category: &str,
) -> Vec<(String, String)> {
    service
        .get_templates_by_category(category)
        .into_iter()
        .map(|template| (template.name.clone(), template.id.clone()))
        .collect()
}

fn type_template_keys(
    service: &seaglass_validation_core::validation::templates::ValidationTemplateService,
    rule_type: &seaglass_validation_core::advanced::RuleCategory,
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

fn seed_ordering_templates(
    service: &mut seaglass_validation_core::validation::templates::ValidationTemplateService,
) -> seaglass_validation_core::advanced::RuleCategory {
    debug_assert!(service.get_template(DATA_QUALITY_TEMPLATE_ID).is_ok());
    debug_assert!(service.get_template(SCHEMA_TEMPLATE_ID).is_ok());

    let base_template = template_or_fallback(
        service,
        TemplateSpec {
            id: DATA_QUALITY_TEMPLATE_ID,
            name: BASIC_DATA_QUALITY_NAME,
            category: DATA_QUALITY_CATEGORY,
            rule_type: seaglass_validation_core::advanced::RuleCategory::Custom,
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
        TemplateSpec {
            id: SCHEMA_TEMPLATE_ID,
            name: SCHEMA_TYPE_CHECK_NAME,
            category: SCHEMA_CATEGORY,
            rule_type: seaglass_validation_core::advanced::RuleCategory::Schema,
        },
    );
    schema_template.id = SCHEMA_AUDIT_TEMPLATE_ID.to_string();
    schema_template.name = SCHEMA_AUDIT_TEMPLATE_NAME.to_string();

    add_template_ok(service, later_template);
    add_template_ok(service, earlier_template);
    add_template_ok(service, schema_template);

    rule_type
}

fn empty_advanced_rule(
    now: chrono::DateTime<chrono::Utc>,
) -> seaglass_validation_core::advanced::AdvancedValidationRule {
    seaglass_validation_core::advanced::AdvancedValidationRule {
        id: RULE_TEMPLATE_ID.to_string(),
        name: RULE_TEMPLATE_NAME.to_string(),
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
        execution_context: seaglass_validation_core::advanced::ExecutionContext::PostNode,
    }
}

#[path = "presetcases/behaviorcases.rs"]
mod behaviorcases;
