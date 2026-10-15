//! Rule group cases.

use super::*;

#[test]
fn get_rules_by_type() {
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
            id: FIRST_RULE_ID,
            name: "Custom",
        }),
    );

    let mut data_quality_rule = make_rule(RuleIdentity {
        id: SECOND_RULE_ID,
        name: "Quality",
    });
    data_quality_rule.rule_type = seaglass_validation_core::advanced::RuleCategory::DataQuality;
    add_rule_ok(&mut service, data_quality_rule);

    let custom_rules =
        service.get_rules_by_type(&seaglass_validation_core::advanced::RuleCategory::Custom);
    assert_eq!(custom_rules.len(), SINGLE_RULE_COUNT);
    assert_eq!(custom_rules[0].name, "Custom");
}

#[test]
fn create_rule_group() {
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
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
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
            id: FIRST_RULE_ID,
            name: FIRST_RULE_NAME,
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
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
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    let result = service.create_rule_group(
        DEFAULT_GROUP_ID.to_string(),
        vec![MISSING_GROUP_RULE_ID.to_string()],
    );
    assert!(result.is_err());
}

#[test]
fn empty_service() {
    let service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    assert_eq!(service.get_all_rules().len(), EMPTY_COUNT);
    assert_eq!(service.list_rule_groups().len(), EMPTY_COUNT);
}
