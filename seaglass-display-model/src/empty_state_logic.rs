//! Pure display logic for empty state content.
//!
//! Functional core: determines what guidance to show when panels have no items.

/// Context for which panel is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyStateContext {
    NoTransformations,
    NoValidationRules,
    NoNodes,
    NoDataLoaded,
}

/// A suggested action in an empty state panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyStateSuggestion {
    pub label: &'static str,
    pub description: &'static str,
}

/// Content for an empty state panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyStateContent {
    pub message: &'static str,
    pub suggestions: Vec<EmptyStateSuggestion>,
}

/// Derive empty state content based on context.
pub fn empty_state_content(context: EmptyStateContext) -> EmptyStateContent {
    match context {
        EmptyStateContext::NoTransformations => EmptyStateContent {
            message: "No transformations yet",
            suggestions: vec![
                EmptyStateSuggestion {
                    label: "Filter",
                    description: "Remove rows matching a condition",
                },
                EmptyStateSuggestion {
                    label: "Rename",
                    description: "Rename or reorder columns",
                },
                EmptyStateSuggestion {
                    label: "Convert",
                    description: "Change column types (String → Int)",
                },
            ],
        },
        EmptyStateContext::NoValidationRules => EmptyStateContent {
            message: "No validation rules",
            suggestions: vec![
                EmptyStateSuggestion {
                    label: "Range check",
                    description: "Verify values fall within bounds",
                },
                EmptyStateSuggestion {
                    label: "Format check",
                    description: "Validate string patterns or formats",
                },
                EmptyStateSuggestion {
                    label: "Aggregate check",
                    description: "Validate group-level statistics",
                },
            ],
        },
        EmptyStateContext::NoNodes => EmptyStateContent {
            message: "No pipeline nodes",
            suggestions: vec![EmptyStateSuggestion {
                label: "Add node",
                description: "Pipeline → Add Node or use the flow canvas",
            }],
        },
        EmptyStateContext::NoDataLoaded => EmptyStateContent {
            message: "No data loaded",
            suggestions: vec![
                EmptyStateSuggestion {
                    label: "Import file",
                    description: "CSV, JSON, Parquet, or XML",
                },
                EmptyStateSuggestion {
                    label: "Use sample data",
                    description: "Load built-in sample dataset",
                },
            ],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transforms_has_three_suggestions() {
        let content = empty_state_content(EmptyStateContext::NoTransformations);
        assert_eq!(content.suggestions.len(), 3);
        assert_eq!(content.message, "No transformations yet");
    }

    #[test]
    fn validation_rules_has_three_suggestions() {
        let content = empty_state_content(EmptyStateContext::NoValidationRules);
        assert_eq!(content.suggestions.len(), 3);
    }

    #[test]
    fn no_nodes_has_suggestion() {
        let content = empty_state_content(EmptyStateContext::NoNodes);
        assert!(!content.suggestions.is_empty());
    }

    #[test]
    fn no_data_has_suggestions() {
        let content = empty_state_content(EmptyStateContext::NoDataLoaded);
        assert_eq!(content.suggestions.len(), 2);
    }

    #[test]
    fn all_suggestions_have_non_empty_fields() {
        for ctx in [
            EmptyStateContext::NoTransformations,
            EmptyStateContext::NoValidationRules,
            EmptyStateContext::NoNodes,
            EmptyStateContext::NoDataLoaded,
        ] {
            let content = empty_state_content(ctx);
            assert!(!content.message.is_empty());
            for s in &content.suggestions {
                assert!(!s.label.is_empty());
                assert!(!s.description.is_empty());
            }
        }
    }
}
