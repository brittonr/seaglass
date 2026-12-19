//! Pure routing helpers for dynamic parameter fields.

type ParameterType = seaglass_viewmodel::display::transformation_registry_types::ParameterType;
type UiHint = seaglass_viewmodel::display::transformation_registry_types::UiHint;

const DEFAULT_NUMBER_PLACEHOLDER: &str = "0";
const TABLE_NAME_PARAM: &str = "table_name";
const ADDITIONAL_TABLES_PARAM: &str = "additional_tables";
const DEFAULT_SQL_TABLE_NAME: &str = "input";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Text,
    Number,
    Select,
    TextArea,
    ColumnSelector,
    MultiColumnSelector,
    Checkbox,
    RegexBuilder,
    DatePicker,
    SqlAutocomplete,
    MappingEditor,
    ExpressionBuilder,
    AggregationBuilder,
    SqlQueryEditor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SqlContext {
    pub table_name: String,
    pub additional_tables_json: String,
}

pub(super) fn route_for_hint(hint: &UiHint) -> Route {
    match hint {
        UiHint::TextField | UiHint::FileInput => Route::Text,
        UiHint::NumberInput => Route::Number,
        UiHint::Select => Route::Select,
        UiHint::TextArea => Route::TextArea,
        UiHint::ColumnSelector => Route::ColumnSelector,
        UiHint::MultiColumnSelector => Route::MultiColumnSelector,
        UiHint::Checkbox => Route::Checkbox,
        UiHint::RegexBuilder => Route::RegexBuilder,
        UiHint::DatePicker => Route::DatePicker,
        UiHint::SqlAutocomplete => Route::SqlAutocomplete,
        UiHint::MappingEditor => Route::MappingEditor,
        UiHint::ExpressionBuilder => Route::ExpressionBuilder,
        UiHint::AggregationBuilder => Route::AggregationBuilder,
        UiHint::SqlQueryEditor => Route::SqlQueryEditor,
    }
}

pub(super) fn enum_options(param_type: &ParameterType) -> Vec<String> {
    match param_type {
        ParameterType::Enum { options } => options.clone(),
        _ => Vec::new(),
    }
}

pub(super) fn number_placeholder(default_value: Option<&String>) -> String {
    default_value
        .cloned()
        .unwrap_or_else(|| DEFAULT_NUMBER_PLACEHOLDER.to_string())
}

pub(super) fn sql_context(
    current_params: &std::collections::HashMap<String, String>,
) -> SqlContext {
    SqlContext {
        table_name: current_params
            .get(TABLE_NAME_PARAM)
            .cloned()
            .unwrap_or_else(|| DEFAULT_SQL_TABLE_NAME.to_string()),
        additional_tables_json: current_params
            .get(ADDITIONAL_TABLES_PARAM)
            .cloned()
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_DEFAULT_NUMBER: &str = "0";
    const TABLE_NAME: &str = "orders";
    const ADDITIONAL_TABLES_JSON: &str = "[]";

    #[test]
    fn routes_explicit_hints_to_expected_renderer() {
        assert_eq!(route_for_hint(&UiHint::Select), Route::Select);
        assert_eq!(route_for_hint(&UiHint::MappingEditor), Route::MappingEditor);
        assert_eq!(
            route_for_hint(&UiHint::SqlQueryEditor),
            Route::SqlQueryEditor
        );
    }

    #[test]
    fn routes_file_input_to_text_renderer() {
        assert_eq!(route_for_hint(&UiHint::FileInput), Route::Text);
    }

    #[test]
    fn enum_options_returns_declared_values() {
        let options = vec!["left".to_string(), "right".to_string()];
        let param_type = ParameterType::Enum {
            options: options.clone(),
        };

        assert_eq!(enum_options(&param_type), options);
    }

    #[test]
    fn enum_options_rejects_non_enum_values() {
        assert_eq!(enum_options(&ParameterType::String).len(), 0);
    }

    #[test]
    fn number_placeholder_uses_default_or_zero() {
        let explicit = "42".to_string();

        assert_eq!(number_placeholder(Some(&explicit)), explicit);
        assert_eq!(number_placeholder(None), EXPECTED_DEFAULT_NUMBER);
    }

    #[test]
    fn sql_context_reads_table_settings_or_defaults() {
        let mut current_params = std::collections::HashMap::new();
        current_params.insert(TABLE_NAME_PARAM.to_string(), TABLE_NAME.to_string());
        current_params.insert(
            ADDITIONAL_TABLES_PARAM.to_string(),
            ADDITIONAL_TABLES_JSON.to_string(),
        );

        assert_eq!(
            sql_context(&current_params),
            SqlContext {
                table_name: TABLE_NAME.to_string(),
                additional_tables_json: ADDITIONAL_TABLES_JSON.to_string(),
            }
        );
        assert_eq!(
            sql_context(&std::collections::HashMap::new()).table_name,
            DEFAULT_SQL_TABLE_NAME
        );
    }
}
