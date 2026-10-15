#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::display::validation_editor_logic::*;
use seaglass_viewmodel::display::validation_editor_models::{ValidationRule, ValidationRuleDef};

struct RuleSpec<'a> {
    id: &'a str,
    condition: &'a str,
}

fn make_rule(spec: RuleSpec<'_>) -> ValidationRule {
    ValidationRule {
        id: spec.id.to_string(),
        column: "col".to_string(),
        condition: spec.condition.to_string(),
        error_message: "msg".to_string(),
        rule_type: ValidationRuleDef::Required,
    }
}

fn indexed_rule(i: usize) -> ValidationRule {
    let id = format!("id_{i}");
    let condition = format!("cond_{i}");
    make_rule(RuleSpec {
        id: &id,
        condition: &condition,
    })
}

fn rule_id_gen() -> impl hegel::Generator<String> {
    text().min_size(1).max_size(20).map(|s| format!("rule_{s}"))
}

// ---------- remove_rule_by_id properties ----------

#[hegel::test]
fn remove_absent_id_is_noop(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(20));
    let rules: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let absent_id = "definitely_not_present_xyz";
    let (result, found) = remove_rule_by_id(&rules, absent_id);

    assert!(!found, "should not find absent ID");
    assert_eq!(
        result.len(),
        rules.len(),
        "length should be unchanged for absent ID"
    );
}

#[hegel::test]
fn remove_present_id_decreases_length(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(1).max_value(20));
    let rules: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let target_idx = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let target_id = &rules[target_idx].id.clone();

    let (result, found) = remove_rule_by_id(&rules, target_id);

    assert!(found, "should find present ID");
    assert_eq!(
        result.len(),
        rules.len().saturating_sub(1),
        "remove should decrease length by 1"
    );
    assert!(
        !result.iter().any(|r| &r.id == target_id),
        "removed ID should not be in result"
    );
}

// ---------- upsert_rule properties ----------

#[hegel::test]
fn upsert_existing_preserves_length(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(1).max_value(20));
    let rules: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let target_idx = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let updated_rule = make_rule(RuleSpec {
        id: &rules[target_idx].id,
        condition: "updated_condition",
    });

    let result = upsert_rule(&rules, updated_rule);

    assert_eq!(
        result.len(),
        rules.len(),
        "upsert existing should preserve length"
    );
}

#[hegel::test]
fn upsert_new_increases_length(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(20));
    let rules: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let new_id = tc.draw(rule_id_gen());
    // Make sure the new ID is actually absent
    let is_rule_id_present = rules.iter().any(|r| r.id == new_id);
    tc.assume(!is_rule_id_present);

    let new_rule = make_rule(RuleSpec {
        id: &new_id,
        condition: "new_condition",
    });
    let result = upsert_rule(&rules, new_rule);

    assert_eq!(
        result.len(),
        rules.len().saturating_add(1),
        "upsert new should increase length by 1"
    );
}

// ---------- count_unsaved_changes properties ----------

#[hegel::test]
fn count_changes_zero_for_identical(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(20));
    let rules: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let changes = count_unsaved_changes(&rules, &rules);

    assert_eq!(changes, 0, "identical lists should have 0 changes");
}

#[hegel::test]
fn count_changes_one_for_addition(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(0).max_value(20));
    let base: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let mut extended = base.clone();
    extended.push(make_rule(RuleSpec {
        id: "new_unique_id",
        condition: "new",
    }));

    let changes = count_unsaved_changes(&extended, &base);

    assert_eq!(
        changes, 1,
        "adding one rule should count as 1 change, got {changes}"
    );
}

#[hegel::test]
fn count_changes_one_for_deletion(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(1).max_value(20));
    let base: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let target_idx = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let mut reduced = base.clone();
    reduced.remove(target_idx);

    let changes = count_unsaved_changes(&reduced, &base);

    assert_eq!(
        changes, 1,
        "removing one rule should count as 1 change, got {changes}"
    );
}

#[hegel::test]
fn count_changes_one_for_modification(tc: TestCase) {
    let count = tc.draw(integers::<usize>().min_value(1).max_value(20));
    let base: Vec<ValidationRule> = (0..count).map(indexed_rule).collect();

    let target_idx = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(count.saturating_sub(1)),
    );
    let mut modified = base.clone();
    modified[target_idx].condition = "modified_condition".to_string();

    let changes = count_unsaved_changes(&modified, &base);

    assert_eq!(
        changes, 1,
        "modifying one rule should count as 1 change, got {changes}"
    );
}
