//! Pure table state and filtering helpers.

pub(super) type Rule = seaglass_types::pipeline::Validation;
pub(super) type PipelineData = seaglass_types::pipeline::Pipeline;
pub(super) type Channel = crate::models::DataChannel;
pub(super) type History = crate::commands::CommandHistory;

pub(super) const DEFAULT_EXPANDED_COUNT: usize = 2;

pub(super) trait RuleRowFacts: Clone {
    fn mode_debug_label(&self) -> String;
}

impl RuleRowFacts for Rule {
    fn mode_debug_label(&self) -> String {
        format!("{:?}", self.mode)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SeverityFilter {
    All,
    Errors,
    Warnings,
}

pub(super) struct OrderInput {
    pub count: usize,
    pub index: usize,
}

pub(super) fn order_indices(input: OrderInput) -> Option<(u64, u64)> {
    Some((u64::try_from(input.count).ok()?, index_to_u64(input.index)?))
}

pub(super) fn index_to_u64(index: usize) -> Option<u64> {
    u64::try_from(index).ok()
}

pub(super) fn filter_rules<R: RuleRowFacts>(
    rules: &[R],
    filter: SeverityFilter,
) -> Vec<(usize, R)> {
    rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule_matches_filter(*rule, filter))
        .map(|(index, rule)| (index, rule.clone()))
        .collect()
}

fn rule_matches_filter<R: RuleRowFacts>(rule: &R, filter: SeverityFilter) -> bool {
    match filter {
        SeverityFilter::All => true,
        SeverityFilter::Errors => is_error_mode(rule),
        SeverityFilter::Warnings => is_warning_mode(rule),
    }
}

fn is_error_mode<R: RuleRowFacts>(rule: &R) -> bool {
    let mode_text = rule.mode_debug_label();
    mode_text.contains("Error") || !mode_text.contains("WARN")
}

fn is_warning_mode<R: RuleRowFacts>(rule: &R) -> bool {
    rule.mode_debug_label().contains("Warn")
}

pub(super) fn default_collapsed_indices(rule_count: usize) -> Option<std::ops::Range<usize>> {
    if rule_count <= DEFAULT_EXPANDED_COUNT {
        return None;
    }
    Some(DEFAULT_EXPANDED_COUNT..rule_count)
}

pub(super) fn toggle_index(
    mut collapsed: std::collections::HashSet<usize>,
    index: usize,
) -> std::collections::HashSet<usize> {
    if collapsed.contains(&index) {
        collapsed.remove(&index);
    } else {
        collapsed.insert(index);
    }
    collapsed
}

#[cfg(test)]
mod tests {
    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const THIRD_INDEX: usize = 2;
    const MANY_RULES_COUNT: usize = 4;
    const EXPECTED_ERROR_RULES: usize = 3;
    const WARNING_MODE_LABEL: &str = "Warn";
    const STRICT_MODE_LABEL: &str = "Strict";
    const FAIL_MODE_LABEL: &str = "Fail";

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct TestRule {
        mode_label: &'static str,
    }

    impl super::RuleRowFacts for TestRule {
        fn mode_debug_label(&self) -> String {
            self.mode_label.to_string()
        }
    }

    #[test]
    fn filter_rules_keeps_all_rules_for_all_filter() {
        let rules = vec![warning_rule(), error_rule()];

        assert_eq!(
            super::filter_rules(&rules, super::SeverityFilter::All).len(),
            rules.len()
        );
    }

    #[test]
    fn filter_rules_preserves_broad_error_like_modes() {
        let rules = vec![warning_rule(), error_rule(), fail_rule()];

        assert_eq!(
            super::filter_rules(&rules, super::SeverityFilter::Errors).len(),
            EXPECTED_ERROR_RULES
        );
    }

    #[test]
    fn filter_rules_selects_warning_modes() {
        let rules = vec![warning_rule(), error_rule()];
        let filtered = super::filter_rules(&rules, super::SeverityFilter::Warnings);

        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].0, FIRST_INDEX);
        assert_eq!(filtered[0].1.mode_label, WARNING_MODE_LABEL);
    }

    #[test]
    fn default_collapsed_indices_skips_first_visible_rules() {
        let collapsed: Vec<usize> = super::default_collapsed_indices(MANY_RULES_COUNT)
            .expect("many rules should produce collapsed tail")
            .collect();

        assert_eq!(collapsed, vec![THIRD_INDEX, 3]);
    }

    #[test]
    fn default_collapsed_indices_keeps_short_lists_expanded() {
        assert!(super::default_collapsed_indices(SECOND_INDEX).is_none());
    }

    #[test]
    fn toggle_index_adds_missing_index() {
        let collapsed = std::collections::HashSet::new();
        let toggled = super::toggle_index(collapsed, FIRST_INDEX);

        assert!(toggled.contains(&FIRST_INDEX));
    }

    #[test]
    fn toggle_index_removes_existing_index() {
        let mut collapsed = std::collections::HashSet::new();
        collapsed.insert(FIRST_INDEX);
        let toggled = super::toggle_index(collapsed, FIRST_INDEX);

        assert!(!toggled.contains(&FIRST_INDEX));
    }

    fn warning_rule() -> TestRule {
        TestRule {
            mode_label: WARNING_MODE_LABEL,
        }
    }

    fn error_rule() -> TestRule {
        TestRule {
            mode_label: STRICT_MODE_LABEL,
        }
    }

    fn fail_rule() -> TestRule {
        TestRule {
            mode_label: FAIL_MODE_LABEL,
        }
    }
}
