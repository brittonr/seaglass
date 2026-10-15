//! Pure export-config editor facts and edit plans.

use std::collections::HashMap;

pub const PARAM_OUTPUT_PATH: &str = "output_path";
pub const PARAM_FORMAT: &str = "format";
pub const PARAM_OVERWRITE: &str = "overwrite";
pub const PARAM_CSV_DELIMITER: &str = "csv_delimiter";

const FORMAT_CSV: &str = "csv";
const FORMAT_EXCEL: &str = "excel";
const FORMAT_JSON: &str = "json";
const FORMAT_PARQUET: &str = "parquet";
const FORMAT_XML: &str = "xml";
const COMMA_DELIMITER_NAME: &str = "comma";
const SEMICOLON_DELIMITER_NAME: &str = "semicolon";
const TAB_DELIMITER_NAME: &str = "tab";
const PIPE_DELIMITER_NAME: &str = "pipe";
const CUSTOM_DELIMITER_NAME: &str = "custom";
const COMMA_DELIMITER: &str = ",";
const SEMICOLON_DELIMITER: &str = ";";
const TAB_DELIMITER: &str = "\t";
const PIPE_DELIMITER: &str = "|";
const SINGLE_DELIMITER_CHAR_COUNT: usize = 1;

const VALID_FORMATS: &[&str] = &[
    FORMAT_CSV,
    FORMAT_EXCEL,
    FORMAT_JSON,
    FORMAT_PARQUET,
    FORMAT_XML,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportConfigInitialFacts {
    pub output_path: String,
    pub format: String,
    pub is_overwrite: bool,
    pub dropdown: String,
    pub custom: String,
}

impl Default for ExportConfigInitialFacts {
    fn default() -> Self {
        Self {
            output_path: String::new(),
            format: FORMAT_CSV.to_string(),
            is_overwrite: false,
            dropdown: COMMA_DELIMITER_NAME.to_string(),
            custom: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportConfigSaveRequest<'a> {
    pub output_path: &'a str,
    pub format: &'a str,
    pub is_overwrite: bool,
    pub delimiter_value: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportConfigSavePlan {
    pub output_path: String,
    pub format: String,
    pub is_overwrite: bool,
    pub csv_delimiter: String,
    pub command_description: String,
    pub transformation_description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ExportConfigFactsError {
    #[error("export format is required")]
    MissingFormat,
    #[error("unsupported export format `{0}`")]
    UnsupportedFormat(String),
    #[error("overwrite flag `{0}` is not a boolean")]
    InvalidOverwriteFlag(String),
    #[error("CSV delimiter `{0}` is not a supported single-character delimiter")]
    InvalidCsvDelimiter(String),
}

pub fn initial_params(
    params: Option<&HashMap<String, String>>,
) -> Result<ExportConfigInitialFacts, ExportConfigFactsError> {
    let output_path = get_param(params, PARAM_OUTPUT_PATH);
    let format = defaulted_format(get_param(params, PARAM_FORMAT))?;
    let is_overwrite = parse_overwrite(params)?;
    let csv = defaulted_csv_delimiter(get_param(params, PARAM_CSV_DELIMITER))?;
    let (dropdown, custom) = delimiter_parts(csv);

    debug_assert!(!format.is_empty());
    debug_assert!(!dropdown.is_empty());
    Ok(ExportConfigInitialFacts {
        output_path,
        format,
        is_overwrite,
        dropdown,
        custom,
    })
}

pub fn save_plan(
    request: ExportConfigSaveRequest<'_>,
) -> Result<ExportConfigSavePlan, ExportConfigFactsError> {
    let format = supported_format(request.format)?;
    let csv_delimiter = defaulted_csv_delimiter(request.delimiter_value.to_string())?;
    let output_path = request.output_path.to_string();
    let command_description = format!("Update export to {} ({})", output_path, format);
    let transformation_description = format!("Export to {} ({})", output_path, format);

    Ok(ExportConfigSavePlan {
        output_path,
        format: format.to_string(),
        is_overwrite: request.is_overwrite,
        csv_delimiter,
        command_description,
        transformation_description,
    })
}

pub fn delimiter_name_to_char(name: &str) -> Option<&'static str> {
    match name {
        COMMA_DELIMITER_NAME => Some(COMMA_DELIMITER),
        SEMICOLON_DELIMITER_NAME => Some(SEMICOLON_DELIMITER),
        TAB_DELIMITER_NAME => Some(TAB_DELIMITER),
        PIPE_DELIMITER_NAME => Some(PIPE_DELIMITER),
        _ => None,
    }
}

pub fn delimiter_char_to_name(ch: &str) -> &'static str {
    match ch {
        COMMA_DELIMITER => COMMA_DELIMITER_NAME,
        SEMICOLON_DELIMITER => SEMICOLON_DELIMITER_NAME,
        TAB_DELIMITER => TAB_DELIMITER_NAME,
        PIPE_DELIMITER => PIPE_DELIMITER_NAME,
        _ => CUSTOM_DELIMITER_NAME,
    }
}

pub fn validate_csv_delimiter(delimiter: &str) -> bool {
    if is_named_delimiter(delimiter) || delimiter == CUSTOM_DELIMITER_NAME {
        return true;
    }
    is_valid_custom_delimiter(delimiter)
}

fn defaulted_format(value: String) -> Result<String, ExportConfigFactsError> {
    if value.is_empty() {
        Ok(FORMAT_CSV.to_string())
    } else {
        supported_format(&value).map(str::to_string)
    }
}

fn supported_format(value: &str) -> Result<&str, ExportConfigFactsError> {
    if value.is_empty() {
        return Err(ExportConfigFactsError::MissingFormat);
    }
    if VALID_FORMATS.contains(&value) {
        Ok(value)
    } else {
        Err(ExportConfigFactsError::UnsupportedFormat(value.to_string()))
    }
}

fn defaulted_csv_delimiter(value: String) -> Result<String, ExportConfigFactsError> {
    if value.is_empty() {
        return Ok(COMMA_DELIMITER.to_string());
    }
    if let Some(ch) = delimiter_name_to_char(&value) {
        return Ok(ch.to_string());
    }
    if is_valid_custom_delimiter(&value) {
        Ok(value)
    } else {
        Err(ExportConfigFactsError::InvalidCsvDelimiter(value))
    }
}

fn delimiter_parts(csv: String) -> (String, String) {
    let name = delimiter_char_to_name(&csv);
    if name == CUSTOM_DELIMITER_NAME {
        (CUSTOM_DELIMITER_NAME.to_string(), csv)
    } else {
        (name.to_string(), String::new())
    }
}

fn get_param(params: Option<&HashMap<String, String>>, key: &str) -> String {
    params
        .and_then(|params| params.get(key))
        .cloned()
        .unwrap_or_default()
}

fn is_named_delimiter(value: &str) -> bool {
    matches!(
        value,
        COMMA_DELIMITER_NAME | SEMICOLON_DELIMITER_NAME | TAB_DELIMITER_NAME | PIPE_DELIMITER_NAME
    )
}

fn is_valid_custom_delimiter(value: &str) -> bool {
    if value.chars().count() != SINGLE_DELIMITER_CHAR_COUNT {
        return false;
    }
    let Some(ch) = value.chars().next() else {
        return false;
    };
    !matches!(ch, '"' | '\'' | '\n' | '\r')
}

fn parse_overwrite(
    params: Option<&HashMap<String, String>>,
) -> Result<bool, ExportConfigFactsError> {
    let Some(value) = params.and_then(|params| params.get(PARAM_OVERWRITE)) else {
        return Ok(false);
    };
    value
        .parse::<bool>()
        .map_err(|_| ExportConfigFactsError::InvalidOverwriteFlag(value.clone()))
}

#[cfg(test)]
mod tests {
    use super::{
        delimiter_char_to_name, delimiter_name_to_char, initial_params, save_plan,
        validate_csv_delimiter, ExportConfigFactsError, ExportConfigInitialFacts,
        ExportConfigSaveRequest, PARAM_CSV_DELIMITER, PARAM_FORMAT, PARAM_OUTPUT_PATH,
        PARAM_OVERWRITE,
    };
    use std::collections::HashMap;

    const OUTPUT_PATH: &str = "out/data.csv";
    const CUSTOM_DELIMITER: &str = "@";
    const UNSUPPORTED_FORMAT: &str = "sqlite";
    const INVALID_OVERWRITE: &str = "truthy";
    const MULTI_CHAR_DELIMITER: &str = "||";
    const QUOTE_DELIMITER: &str = "\"";
    const BANNED_OWNER_IMPORTS: &[&str] = &[
        concat!("diox", "us"),
        concat!("web", "_", "sys"),
        concat!("wasm", "_bindgen"),
        concat!("seaglass", "_document"),
        concat!("seaglass", "_runtime"),
        concat!("pol", "ars"),
        concat!("seaglass", "_types", "::", "pipeline"),
    ];

    #[test]
    fn initial_params_defaults_empty_input() {
        let params = initial_params(None).expect("default export facts are valid");

        assert_eq!(params, ExportConfigInitialFacts::default());
    }

    #[test]
    fn initial_params_preserves_custom_delimiter() {
        let input = HashMap::from([
            (PARAM_OUTPUT_PATH.to_string(), OUTPUT_PATH.to_string()),
            (
                PARAM_CSV_DELIMITER.to_string(),
                CUSTOM_DELIMITER.to_string(),
            ),
        ]);
        let params = initial_params(Some(&input)).expect("custom delimiter is valid");

        assert_eq!(params.output_path, OUTPUT_PATH);
        assert_eq!(params.dropdown, "custom");
        assert_eq!(params.custom, CUSTOM_DELIMITER);
    }

    #[test]
    fn save_plan_accepts_valid_csv_facts() {
        let plan = save_plan(ExportConfigSaveRequest {
            output_path: OUTPUT_PATH,
            format: "csv",
            is_overwrite: true,
            delimiter_value: CUSTOM_DELIMITER,
        })
        .expect("valid CSV export facts plan successfully");

        assert_eq!(plan.output_path, OUTPUT_PATH);
        assert_eq!(plan.format, "csv");
        assert_eq!(plan.csv_delimiter, CUSTOM_DELIMITER);
        assert_eq!(
            plan.command_description,
            "Update export to out/data.csv (csv)"
        );
        assert_eq!(
            plan.transformation_description,
            "Export to out/data.csv (csv)"
        );
        assert!(plan.is_overwrite);
    }

    #[test]
    fn save_plan_defaults_blank_csv_delimiter_to_comma() {
        let plan = save_plan(ExportConfigSaveRequest {
            output_path: OUTPUT_PATH,
            format: "csv",
            is_overwrite: false,
            delimiter_value: "",
        })
        .expect("blank CSV delimiter falls back to the default delimiter");

        assert_eq!(plan.csv_delimiter, ",");
        assert!(!plan.is_overwrite);
    }

    #[test]
    fn delimiter_name_to_char_accepts_pipe() {
        assert_eq!(delimiter_name_to_char("pipe"), Some("|"));
    }

    #[test]
    fn delimiter_char_to_name_defaults_custom() {
        assert_eq!(delimiter_char_to_name(CUSTOM_DELIMITER), "custom");
    }

    #[test]
    fn validate_csv_delimiter_rejects_quote() {
        assert!(!validate_csv_delimiter(QUOTE_DELIMITER));
    }

    #[test]
    fn save_plan_rejects_unsupported_format() {
        let error = save_plan(ExportConfigSaveRequest {
            output_path: OUTPUT_PATH,
            format: UNSUPPORTED_FORMAT,
            is_overwrite: false,
            delimiter_value: CUSTOM_DELIMITER,
        })
        .expect_err("unsupported format must fail closed");

        assert_eq!(
            error,
            ExportConfigFactsError::UnsupportedFormat(UNSUPPORTED_FORMAT.to_string())
        );
    }

    #[test]
    fn save_plan_rejects_malformed_csv_delimiter() {
        let error = save_plan(ExportConfigSaveRequest {
            output_path: OUTPUT_PATH,
            format: "csv",
            is_overwrite: false,
            delimiter_value: MULTI_CHAR_DELIMITER,
        })
        .expect_err("multi-character delimiter must fail closed");

        assert_eq!(
            error,
            ExportConfigFactsError::InvalidCsvDelimiter(MULTI_CHAR_DELIMITER.to_string())
        );
    }

    #[test]
    fn initial_params_rejects_malformed_overwrite_flag() {
        let input = HashMap::from([(PARAM_OVERWRITE.to_string(), INVALID_OVERWRITE.to_string())]);
        let error = initial_params(Some(&input)).expect_err("malformed overwrite must fail closed");

        assert_eq!(
            error,
            ExportConfigFactsError::InvalidOverwriteFlag(INVALID_OVERWRITE.to_string())
        );
    }

    #[test]
    fn initial_params_rejects_unknown_format() {
        let input = HashMap::from([(PARAM_FORMAT.to_string(), UNSUPPORTED_FORMAT.to_string())]);
        let error = initial_params(Some(&input)).expect_err("unknown format must fail closed");

        assert_eq!(
            error,
            ExportConfigFactsError::UnsupportedFormat(UNSUPPORTED_FORMAT.to_string())
        );
    }

    #[test]
    fn owner_source_avoids_shell_and_pipeline_dependencies() {
        let source = include_str!("export_config_editor_model.rs");

        for banned in BANNED_OWNER_IMPORTS {
            assert!(
                !source.contains(banned),
                "owner source contains banned dependency marker {banned}"
            );
        }
    }
}
