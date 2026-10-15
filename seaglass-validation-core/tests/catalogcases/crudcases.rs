//! Rule CRUD cases.

use super::*;

#[test]
fn add_and_get_rule() {
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    let rule_identity = RuleIdentity {
        id: FIRST_RULE_ID,
        name: NULL_CHECK_NAME,
    };
    add_rule_ok(&mut service, make_rule(rule_identity));
    let rule = get_rule_or_fallback(&service, rule_identity);
    assert_eq!(rule.name, NULL_CHECK_NAME);
}

#[test]
fn get_nonexistent_rule_fails() {
    let service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    let result = service.get_rule(MISSING_RULE_ID);
    assert!(matches!(
        result,
        Err(seaglass_validation_core::validation::rules::ValidationRuleError::RuleNotFound(_))
    ));
}

#[test]
fn remove_rule() {
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    let rule_identity = RuleIdentity {
        id: FIRST_RULE_ID,
        name: "Rule",
    };
    add_rule_ok(&mut service, make_rule(rule_identity));
    let removed = ok_or_fallback(
        service.remove_rule(FIRST_RULE_ID),
        empty_rule(rule_identity),
    );
    assert_eq!(removed.id, FIRST_RULE_ID);
    assert!(service.get_rule(FIRST_RULE_ID).is_err());
}

#[test]
fn remove_nonexistent_fails() {
    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    assert!(matches!(
        service.remove_rule(MISSING_RULE_ID),
        Err(seaglass_validation_core::validation::rules::ValidationRuleError::RuleNotFound(_))
    ));
}

#[test]
fn get_all_rules() {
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
    let all_rules = service.get_all_rules();
    assert_eq!(all_rules.len(), TWO_RULE_COUNT);
}

#[test]
fn rule_queries_return_stable_name_then_id_order() {
    debug_assert!(!FIRST_RULE_ID.is_empty());
    debug_assert!(!SECOND_RULE_ID.is_empty());
    debug_assert!(!THIRD_RULE_ID.is_empty());

    let mut service = seaglass_validation_core::validation::rules::ValidationRuleService::new();
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
            id: THIRD_RULE_ID,
            name: "Beta",
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
            id: SECOND_RULE_ID,
            name: "Alpha",
        }),
    );
    add_rule_ok(
        &mut service,
        make_rule(RuleIdentity {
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
