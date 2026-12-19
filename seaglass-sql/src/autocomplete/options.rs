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

/// Ready-made `MATCHES` patterns. `MATCHES` matches the whole value and takes a
/// regular expression, so each suggestion inserts one; `[.]` is a literal dot.
pub(super) fn regex_patterns() -> Vec<Suggestion> {
    vec![
        Suggestion {
            text: "'^[^@]+@[^@]+[.][a-z]{2,}$'".to_string(),
            display: "email".to_string(),
            description: "Email address, such as a@b.co".to_string(),
            suggestion_type: SuggestionType::Value,
        },
        Suggestion {
            text: "'^[0-9]{3}-[0-9]{3}-[0-9]{4}$'".to_string(),
            display: "phone".to_string(),
            description: "Phone number, such as 555-123-4567".to_string(),
            suggestion_type: SuggestionType::Value,
        },
        Suggestion {
            text: "'^https?://[^ ]+$'".to_string(),
            display: "url".to_string(),
            description: "Web address, such as https://example.com".to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::SqlEngine;
    use polars::prelude::*;

    /// For each suggestion: a value it must accept and one it must reject.
    const SAMPLES: [(&str, &str, &str); 3] = [
        ("email", "a@b.co", "bad@nodot"),
        ("phone", "555-123-4567", "5551234567"),
        ("url", "https://example.com/a?b=1", "example.com"),
    ];

    #[test]
    fn every_suggested_pattern_matches_its_sample_and_rejects_the_other() {
        let engine = crate::engine::create_engine();
        let suggestions = regex_patterns();
        assert_eq!(suggestions.len(), SAMPLES.len(), "a sample for each suggestion");
        for (display, good, bad) in SAMPLES {
            let suggestion = suggestions
                .iter()
                .find(|suggestion| suggestion.display == display)
                .expect("suggestion for the sample");
            let condition = format!("v MATCHES {}", suggestion.text);
            let expr = engine
                .parse_to_polars(&condition)
                .expect("suggested pattern should parse after MATCHES");
            let verdicts = df!("v" => [good, bad])
                .expect("sample frame")
                .lazy()
                .select([expr.alias("hit")])
                .collect()
                .expect("suggested pattern should evaluate");
            let hits: Vec<Option<bool>> = verdicts
                .column("hit")
                .and_then(Column::bool)
                .expect("boolean verdicts")
                .iter()
                .collect();
            assert_eq!(
                hits,
                vec![Some(true), Some(false)],
                "{display}: {good} should match and {bad} should not"
            );
        }
    }
}
