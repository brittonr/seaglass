//! Pure display decisions for validation result UI.

pub(super) type Issue = seaglass_validation_viewmodel::validation_service_types::ValidationIssue;
pub(super) type ResultData =
    seaglass_validation_viewmodel::validation_service_types::ValidationResult;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SummaryTally {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SectionKind {
    pub class_name: &'static str,
    pub icon: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SectionVisibility {
    pub show_details: bool,
    pub always_visible: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct IssueState {
    pub is_expanded: bool,
    pub show_details: bool,
}

pub(super) struct IssueGroups {
    pub errors: Vec<(u64, Issue)>,
    pub warnings: Vec<(u64, Issue)>,
    pub infos: Vec<(u64, Issue)>,
}

pub(super) const ERROR_SECTION: SectionKind = SectionKind {
    class_name: "error",
    icon: "🚫",
};
pub(super) const WARNING_SECTION: SectionKind = SectionKind {
    class_name: "warning",
    icon: "⚠️",
};
pub(super) const INFO_SECTION: SectionKind = SectionKind {
    class_name: "info",
    icon: "ℹ️",
};

impl IssueGroups {
    pub(super) fn tally(&self) -> SummaryTally {
        SummaryTally {
            errors: self.errors.len(),
            warnings: self.warnings.len(),
            infos: self.infos.len(),
        }
    }
}

pub(super) fn groups(result: &ResultData) -> IssueGroups {
    let (errors_ref, warnings_ref, infos_ref) =
        seaglass_validation_viewmodel::validation_display::group_issues_by_severity(result);
    IssueGroups {
        errors: clone_issue_rows(errors_ref),
        warnings: clone_issue_rows(warnings_ref),
        infos: clone_issue_rows(infos_ref),
    }
}

pub(super) fn clone_issue_rows(rows: Vec<(u64, &Issue)>) -> Vec<(u64, Issue)> {
    debug_assert!(rows.len() <= rows.capacity());
    rows.into_iter()
        .map(|(index, issue)| (index, issue.clone()))
        .collect()
}

pub(super) fn has_issue_details(issue: &Issue) -> bool {
    debug_assert!(issue.affected_columns.len() <= issue.affected_columns.capacity());
    debug_assert!(
        issue.affected_transformations.len() <= issue.affected_transformations.capacity()
    );
    !issue.affected_columns.is_empty() || !issue.affected_transformations.is_empty()
}

pub(super) fn should_hide_section(issue_count: usize, visibility: SectionVisibility) -> bool {
    issue_count == 0 || (!visibility.always_visible && !visibility.show_details)
}

#[derive(Clone, Copy)]
pub(super) struct DependencyCounts {
    pub total: usize,
    pub visible: usize,
}

pub(super) fn hidden_dependency_count(counts: DependencyCounts) -> usize {
    counts.total.saturating_sub(counts.visible)
}

#[cfg(test)]
mod tests {
    const SINGLE_COUNT: usize = 1;
    const VISIBLE_DEPENDENCY_COUNT: usize = 3;
    const TOTAL_DEPENDENCY_COUNT: usize = 5;
    const EXPECTED_HIDDEN_DEPENDENCY_COUNT: usize = 2;

    #[test]
    fn has_issue_details_accepts_affected_columns() {
        let issue = issue_with_details(vec!["email"], Vec::new());

        assert!(super::has_issue_details(&issue));
    }

    #[test]
    fn has_issue_details_rejects_empty_detail_lists() {
        let issue = issue_with_details(Vec::new(), Vec::new());

        assert!(!super::has_issue_details(&issue));
    }

    #[test]
    fn should_hide_section_hides_empty_sections() {
        let visibility = super::SectionVisibility {
            show_details: true,
            always_visible: true,
        };

        assert!(super::should_hide_section(0, visibility));
    }

    #[test]
    fn should_hide_section_keeps_non_empty_always_visible_sections() {
        let visibility = super::SectionVisibility {
            show_details: false,
            always_visible: true,
        };

        assert!(!super::should_hide_section(SINGLE_COUNT, visibility));
    }

    #[test]
    fn hidden_dependency_count_saturates_when_limit_exceeds_total() {
        assert_eq!(
            super::hidden_dependency_count(super::DependencyCounts {
                total: SINGLE_COUNT,
                visible: VISIBLE_DEPENDENCY_COUNT,
            }),
            0
        );
    }

    #[test]
    fn hidden_dependency_count_reports_hidden_tail() {
        assert_eq!(
            super::hidden_dependency_count(super::DependencyCounts {
                total: TOTAL_DEPENDENCY_COUNT,
                visible: VISIBLE_DEPENDENCY_COUNT,
            }),
            EXPECTED_HIDDEN_DEPENDENCY_COUNT
        );
    }

    fn issue_with_details(columns: Vec<&str>, transformations: Vec<&str>) -> super::Issue {
        super::Issue {
            severity: seaglass_validation_viewmodel::validation_service_types::Severity::Error,
            message: "issue".to_string(),
            column: None,
            node_id: None,
            affected_columns: columns.into_iter().map(String::from).collect(),
            affected_transformations: transformations.into_iter().map(String::from).collect(),
        }
    }
}
