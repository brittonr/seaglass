//! Template behavior cases.

use super::*;

#[test]
fn new_service_has_builtin_templates() {
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
    let all_templates = service.get_all_templates();
    assert!(!all_templates.is_empty(), "should have built-in templates");
}

#[test]
fn get_template_by_id() {
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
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
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
    let result = service.get_template("nonexistent_template_xyz");
    assert!(result.is_err());
}

#[test]
fn get_categories() {
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
    let categories = service.get_categories();
    assert!(!categories.is_empty(), "should have at least one category");
}

#[test]
fn get_templates_by_category() {
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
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
    let mut service =
        seaglass_validation_core::validation::templates::ValidationTemplateService::new();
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
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
    let now = fixed_timestamp();
    let mut parameters = std::collections::HashMap::new();
    parameters.insert(
        RULE_TEMPLATE_COLUMN_PARAM.to_string(),
        RULE_TEMPLATE_COLUMN_VALUE.to_string(),
    );

    let result = ok_or_fallback(
        service.create_rule_from_template(
            DATA_QUALITY_TEMPLATE_ID,
            seaglass_validation_core::validation::templates::TemplateRuleIdentity {
                rule_id: RULE_TEMPLATE_ID.to_string(),
                rule_name: RULE_TEMPLATE_NAME.to_string(),
            },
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
    let service = seaglass_validation_core::validation::templates::ValidationTemplateService::new();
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
