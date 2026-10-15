const ROOT_VALUE_DEPTH: u16 = 0;
const CHILD_VALUE_DEPTH_STEP: u16 = 1;

#[derive(Clone, Copy)]
enum IdentifierKind {
    Input,
    OutputColumn,
    RowField,
    TransformationId,
}

impl IdentifierKind {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new identifier kinds must fail compilation until their diagnostic label is defined"
        )
    )]
    const fn label(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::OutputColumn => "output column",
            Self::RowField => "row field",
            Self::TransformationId => "transformation id",
        }
    }
}

#[derive(Clone, Copy)]
struct ValueDepthFrame<'a> {
    value: &'a SteelValue,
    depth: u16,
}

fn validate_script_bytes(script: &str, max_script_bytes: u32) -> Result<(), SteelBoundaryError> {
    let script_len = script.len();
    if count_exceeds_u32_limit(script_len, max_script_bytes) {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Budget,
            format!("script is {script_len} bytes, above limit {max_script_bytes}"),
        ));
    }

    Ok(())
}

fn validate_prelude_version(prelude_version: &str) -> Result<(), SteelBoundaryError> {
    if prelude_version != DEFAULT_PRELUDE_VERSION {
        return Err(diagnostic_error(
            SteelDiagnosticKind::UnsupportedPolicy,
            format!("unsupported Steel prelude version: {prelude_version}"),
        ));
    }

    Ok(())
}

fn validate_output_contract(output: &SteelOutputContract) -> Result<(), SteelBoundaryError> {
    match output {
        SteelOutputContract::Scalar(_) => Ok(()),
        SteelOutputContract::Row(columns) | SteelOutputContract::Table(columns) => {
            if columns.is_empty() {
                return Err(diagnostic_error(
                    SteelDiagnosticKind::Type,
                    "row/table output contract must declare at least one column",
                ));
            }

            for name in columns.keys() {
                validate_identifier(IdentifierKind::OutputColumn, name)?;
            }

            Ok(())
        }
    }
}

fn validate_inputs(
    inputs: &std::collections::BTreeMap<String, SteelValue>,
    options: &SteelEvalOptions,
) -> Result<(), SteelBoundaryError> {
    for (name, value) in inputs {
        validate_identifier(IdentifierKind::Input, name)?;
        validate_value_depth(value, options.max_value_depth)?;
        validate_row_budget(value, options.max_input_rows)?;
    }

    Ok(())
}

fn validate_identifier(kind: IdentifierKind, identifier: &str) -> Result<(), SteelBoundaryError> {
    let label = kind.label();
    if identifier.is_empty() {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Type,
            format!("{label} name must not be empty"),
        ));
    }

    if !identifier
        .chars()
        .all(|character| character == '_' || character == '-' || character.is_ascii_alphanumeric())
    {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Type,
            format!("{label} name contains unsupported characters: {identifier}"),
        ));
    }

    Ok(())
}

fn validate_value_depth(value: &SteelValue, max_depth: u16) -> Result<(), SteelBoundaryError> {
    debug_assert_eq!(ROOT_VALUE_DEPTH, 0);
    debug_assert!(CHILD_VALUE_DEPTH_STEP > 0);

    let mut pending = vec![ValueDepthFrame {
        value,
        depth: ROOT_VALUE_DEPTH,
    }];
    while let Some(frame) = pending.pop() {
        if frame.depth > max_depth {
            return Err(diagnostic_error(
                SteelDiagnosticKind::Budget,
                format!("value depth exceeds limit {max_depth}"),
            ));
        }

        let child_depth = frame.depth.saturating_add(CHILD_VALUE_DEPTH_STEP);
        match frame.value {
            SteelValue::List(values) => {
                for child in values {
                    pending.push(ValueDepthFrame {
                        value: child,
                        depth: child_depth,
                    });
                }
            }
            SteelValue::Row(values) => {
                for (name, child) in values {
                    validate_identifier(IdentifierKind::RowField, name)?;
                    pending.push(ValueDepthFrame {
                        value: child,
                        depth: child_depth,
                    });
                }
            }
            SteelValue::Boolean(_)
            | SteelValue::Integer(_)
            | SteelValue::Float(_)
            | SteelValue::String(_)
            | SteelValue::Null => {}
        }
    }

    Ok(())
}

fn validate_row_budget(value: &SteelValue, max_input_rows: u32) -> Result<(), SteelBoundaryError> {
    if let SteelValue::List(values) = value {
        let row_count = values.len();
        if count_exceeds_u32_limit(row_count, max_input_rows) {
            return Err(diagnostic_error(
                SteelDiagnosticKind::Budget,
                format!("input list contains {row_count} rows, above limit {max_input_rows}"),
            ));
        }
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn count_exceeds_u32_limit(count: usize, maximum_allowed: u32) -> bool {
    match u32::try_from(count) {
        Ok(count) => count > maximum_allowed,
        Err(_) => true,
    }
}

fn validate_unbudgeted_loop_forms(script: &str) -> Result<(), SteelBoundaryError> {
    const UNBUDGETED_FORMS: &[&str] = &[
        "(let loop",
        "(while",
        "(for",
        "(define (loop",
        "(define loop",
    ];

    if let Some(form) = UNBUDGETED_FORMS.iter().find(|form| script.contains(**form)) {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Budget,
            format!(
                "Steel loop/recursion form `{form}` is unsupported until fuel limits are wired"
            ),
        ));
    }

    Ok(())
}

#[cfg(feature = "engine")]
fn classify_steel_error(message: &str) -> SteelDiagnosticKind {
    let normalized = message.to_ascii_lowercase();
    if normalized.contains("parse") || normalized.contains("syntax") {
        SteelDiagnosticKind::Parse
    } else {
        SteelDiagnosticKind::Runtime
    }
}

fn validate_forbidden_capabilities(script: &str) -> Result<(), SteelBoundaryError> {
    for token in FORBIDDEN_SCRIPT_TOKENS {
        if script.contains(token) {
            return Err(diagnostic_error(
                SteelDiagnosticKind::ForbiddenCapability,
                format!("Steel script uses forbidden host capability token: {token}"),
            ));
        }
    }

    Ok(())
}

fn diagnostic_error(kind: SteelDiagnosticKind, message: impl Into<String>) -> SteelBoundaryError {
    SteelBoundaryError::Diagnostic(SteelDiagnostic {
        kind,
        message: message.into(),
    })
}

fn canonical_columns(
    prefix: &str,
    columns: &std::collections::BTreeMap<String, SteelScalarType>,
) -> String {
    let mut rendered = String::from(prefix);
    for (name, kind) in columns {
        rendered.push(';');
        rendered.push_str(name);
        rendered.push('=');
        rendered.push_str(kind.as_str());
    }
    rendered
}
