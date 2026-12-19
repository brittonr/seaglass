/// Shared column-type conversion dropdown browser dogfood contract.
#[must_use]
pub fn dogfood_ui_column_conversion_contract() -> DogfoodUiColumnConversionContract {
    DogfoodUiColumnConversionContract {
        rows: vec![
            DogfoodUiColumnConversionRow {
                id: "integer-to-text-valid-preview".to_string(),
                column_name: "age".to_string(),
                current_type: "Integer".to_string(),
                target_type: "Text".to_string(),
                preview_text: "full-column value(s) can convert to Text".to_string(),
                invalid_sample: None,
                can_apply: true,
                selector_or_test_id: "type-conversion-option-age-text".to_string(),
                format_test_id: None,
            },
            DogfoodUiColumnConversionRow {
                id: "text-to-integer-invalid-preview".to_string(),
                column_name: "name".to_string(),
                current_type: "Text".to_string(),
                target_type: "Integer".to_string(),
                preview_text: "full-column value(s) may fail converting to Integer".to_string(),
                invalid_sample: Some("row 1: Alice Johnson".to_string()),
                can_apply: false,
                selector_or_test_id: "type-conversion-option-name-integer".to_string(),
                format_test_id: None,
            },
            DogfoodUiColumnConversionRow {
                id: "text-to-date-format-preview".to_string(),
                column_name: "name".to_string(),
                current_type: "Text".to_string(),
                target_type: "Date".to_string(),
                preview_text: "full-column value(s) may fail converting to Date".to_string(),
                invalid_sample: Some("row 1: Alice Johnson".to_string()),
                can_apply: false,
                selector_or_test_id: "type-conversion-option-name-date".to_string(),
                format_test_id: Some("type-conversion-format-name-date".to_string()),
            },
        ],
        unsupported_surfaces: vec![
            "locale-specific date parsing guarantees".to_string(),
            "public-production data migration readiness".to_string(),
        ],
    }
}
