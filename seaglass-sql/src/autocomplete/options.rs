//! Static autocomplete suggestion builders.

type Suggestion = crate::autocomplete::types::Suggestion;
type SuggestionType = crate::autocomplete::types::SuggestionType;

pub(super) fn comparison_operators() -> Vec<Suggestion> {
    vec![
        Suggestion {
            text: " = ".to_string(),
            display: "=".to_string(),
            description: "Equal to".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " != ".to_string(),
            display: "!=".to_string(),
            description: "Not equal to".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " < ".to_string(),
            display: "<".to_string(),
            description: "Less than".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " > ".to_string(),
            display: ">".to_string(),
            description: "Greater than".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " <= ".to_string(),
            display: "<=".to_string(),
            description: "Less than or equal".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " >= ".to_string(),
            display: ">=".to_string(),
            description: "Greater than or equal".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " MATCHES ".to_string(),
            display: "MATCHES".to_string(),
            description: "Pattern matching".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
        Suggestion {
            text: " IN [".to_string(),
            display: "IN".to_string(),
            description: "Value in list".to_string(),
            suggestion_type: SuggestionType::ComparisonOperator,
        },
    ]
}

pub(super) fn regex_patterns() -> Vec<Suggestion> {
    vec![
        Suggestion {
            text: "'@email'".to_string(),
            display: "@email".to_string(),
            description: "Email pattern".to_string(),
            suggestion_type: SuggestionType::Value,
        },
        Suggestion {
            text: "'@phone'".to_string(),
            display: "@phone".to_string(),
            description: "Phone pattern".to_string(),
            suggestion_type: SuggestionType::Value,
        },
        Suggestion {
            text: "'@url'".to_string(),
            display: "@url".to_string(),
            description: "URL pattern".to_string(),
            suggestion_type: SuggestionType::Value,
        },
    ]
}

pub(super) fn logical_operators() -> Vec<Suggestion> {
    vec![
        Suggestion {
            text: " AND ".to_string(),
            display: "AND".to_string(),
            description: "Logical AND".to_string(),
            suggestion_type: SuggestionType::LogicalOperator,
        },
        Suggestion {
            text: " OR ".to_string(),
            display: "OR".to_string(),
            description: "Logical OR".to_string(),
            suggestion_type: SuggestionType::LogicalOperator,
        },
    ]
}

pub(super) fn array_elements() -> Vec<Suggestion> {
    vec![Suggestion {
        text: "'value'".to_string(),
        display: "'value'".to_string(),
        description: "String value".to_string(),
        suggestion_type: SuggestionType::Value,
    }]
}
