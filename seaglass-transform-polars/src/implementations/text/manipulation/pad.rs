/// Pads a UTF-8 string on its left to the requested character width.
pub struct PadLeftTransformation;

const MAX_PAD_WIDTH: u32 = 1_000_000;

/// Pads a UTF-8 string on its right to the requested character width.
pub struct PadRightTransformation;

pub(crate) fn pad_configuration(
    params: &HashMap<String, String>,
) -> Result<(u32, char), ParamValidationError> {
    super::common::reject_unknown_text_params(params, &["length", "fill_char"])?;
    let width = params
        .get("length")
        .ok_or_else(|| ParamValidationError::MissingParameter("length".to_string()))?
        .parse::<u32>()
        .map_err(|_| ParamValidationError::InvalidParameter {
            parameter: "length".to_string(),
            message: "must be a nonnegative integer fitting in u32".to_string(),
        })?;
    let fill = params.get("fill_char").map(String::as_str).unwrap_or(" ");
    if width > MAX_PAD_WIDTH {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "length".to_string(),
            message: format!("must be at most {MAX_PAD_WIDTH} characters"),
        });
    }
    let mut chars = fill.chars();
    let fill_char = chars.next().filter(|_| chars.next().is_none()).ok_or_else(|| {
        ParamValidationError::InvalidParameter {
            parameter: "fill_char".to_string(),
            message: "must contain exactly one Unicode character (space is valid)".to_string(),
        }
    })?;
    Ok((width, fill_char))
}

/// Report a rejected padding parameter by name with the value it held, so the message
/// reads `Invalid parameter value 'ab' for fill_char: ...` instead of naming nothing.
fn pad_schema_error(
    error: ParamValidationError,
    params: &HashMap<String, String>,
) -> SchemaError {
    if let ParamValidationError::InvalidParameter { parameter, message } = error {
        let value = params.get(&parameter).cloned().unwrap_or_default();
        return SchemaError::InvalidParameterValue {
            parameter,
            value,
            reason: message,
        };
    }
    SchemaError::ConfigurationError(error.to_string())
}

fn pad_metadata(name: &str, direction: &str) -> TransformationMetadata {
    TransformationMetadata {
        name: name.to_string(),
        category: TransformationCategory::String,
        description: format!("Pad a string on the {direction} to the specified character width"),
        parameters: vec![
            ParameterDef {
                name: "length".to_string(),
                param_type: ParameterType::Integer { min: Some(0), max: Some(i64::from(MAX_PAD_WIDTH)) },
                required: true,
                default_value: None,
                description: "Minimum width in characters".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            },
            ParameterDef {
                name: "fill_char".to_string(),
                param_type: ParameterType::String,
                required: false,
                default_value: Some(" ".to_string()),
                description: "Exactly one Unicode character; defaults to a space".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            },
        ],
        output_modes: vec![OutputMode::Replace],
        examples: vec![],
        validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
        performance_hints: PerformanceHints::moderate_complex(),
        memory_hints: MemoryHints::moderate_memory(),
    }
}

impl TransformationDefinition for PadLeftTransformation {
    fn metadata(&self) -> TransformationMetadata {
        pad_metadata("PadLeft", "left")
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let (width, fill_char) = pad_configuration(&args.params)
            .map_err(|error| pad_schema_error(error, &args.params))?;
        Ok(crate::implementations::text::common::text_source(&args.column).str().pad_start(lit(width), fill_char))
    }

    fn validate_params(&self, params: &HashMap<String, String>) -> Result<(), ParamValidationError> {
        pad_configuration(params).map(|_| ())
    }
}

impl TransformationDefinition for PadRightTransformation {
    fn metadata(&self) -> TransformationMetadata {
        pad_metadata("PadRight", "right")
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let (width, fill_char) = pad_configuration(&args.params)
            .map_err(|error| pad_schema_error(error, &args.params))?;
        Ok(crate::implementations::text::common::text_source(&args.column).str().pad_end(lit(width), fill_char))
    }

    fn validate_params(&self, params: &HashMap<String, String>) -> Result<(), ParamValidationError> {
        pad_configuration(params).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;

    #[test]
    fn pad_expressions_preserve_spaces_unicode_and_nulls() {
        let input = polars::df!("text" => ["é", "abc", ""]).unwrap();
        let args = TransformationArgs {
            column: "text".to_string(),
            params: HashMap::from([
                ("length".to_string(), "3".to_string()),
                ("fill_char".to_string(), " ".to_string()),
            ]),
            where_clause: None,
        };
        let padded = input.lazy().select([
            PadLeftTransformation.execute(&args).unwrap().alias("left"),
            PadRightTransformation.execute(&args).unwrap().alias("right"),
        ]).collect_in_memory().unwrap();
        let left = padded.column("left").unwrap().str().unwrap();
        let right = padded.column("right").unwrap().str().unwrap();
        assert_eq!(left.get(0), Some("  é"));
        assert_eq!(right.get(0), Some("é  "));
        assert_eq!(left.get(1), Some("abc"));
        assert_eq!(right.get(2), Some("   "));

        let null_input = polars::df!("text" => [Some("a"), None::<&str>]).unwrap();
        let result = null_input.lazy()
            .select([PadLeftTransformation.execute(&args).unwrap()])
            .collect_in_memory().unwrap();
        assert_eq!(result.column("text").unwrap().str().unwrap().get(1), None);
    }

    #[test]
    fn padding_rejects_invalid_width_or_fill_character() {
        let mut params = HashMap::from([("length".to_string(), "-1".to_string())]);
        assert!(PadLeftTransformation.validate_params(&params).is_err());
        params.insert("length".to_string(), "3".to_string());
        params.insert("fill_char".to_string(), "ab".to_string());
        assert!(PadRightTransformation.validate_params(&params).is_err());
        params.insert("fill_char".to_string(), "🦀".to_string());
        assert!(PadRightTransformation.validate_params(&params).is_ok());
        params.insert("length".to_string(), (MAX_PAD_WIDTH + 1).to_string());
        assert!(PadLeftTransformation.validate_params(&params).is_err());
    }

    #[test]
    fn execute_errors_name_the_rejected_parameter_and_its_value() {
        let rejected = |length: &str, fill: &str| {
            let args = TransformationArgs {
                column: "text".to_string(),
                params: HashMap::from([
                    ("length".to_string(), length.to_string()),
                    ("fill_char".to_string(), fill.to_string()),
                ]),
                where_clause: None,
            };
            PadLeftTransformation
                .execute(&args)
                .expect_err("invalid padding parameters are refused")
                .to_string()
        };

        assert_eq!(
            rejected("5", "ab"),
            "Invalid parameter value 'ab' for fill_char: must contain exactly one Unicode character (space is valid)"
        );
        assert_eq!(
            rejected("x", " "),
            "Invalid parameter value 'x' for length: must be a nonnegative integer fitting in u32"
        );
    }
}
