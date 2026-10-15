pub fn render_program(request: &SteelEvalRequest) -> Result<String, SteelBoundaryError> {
    let mut program = String::from("(begin\n");
    for (name, value) in &request.inputs {
        program.push_str("  (define ");
        program.push_str(name);
        program.push(' ');
        program.push_str(&steel_literal(value)?);
        program.push_str(")\n");
    }
    program.push_str("  ");
    program.push_str(&request.script);
    program.push_str("\n)");
    Ok(program)
}

pub fn steel_literal(value: &SteelValue) -> Result<String, SteelBoundaryError> {
    match value {
        SteelValue::Boolean(value) => Ok(if *value { "#true" } else { "#false" }.to_owned()),
        SteelValue::Integer(value) => Ok(value.to_string()),
        SteelValue::Float(value) => {
            if value.is_finite() {
                Ok(value.to_string())
            } else {
                Err(diagnostic_error(
                    SteelDiagnosticKind::Type,
                    "non-finite floats are not supported as Steel inputs",
                ))
            }
        }
        SteelValue::String(value) => Ok(format!("\"{}\"", escape_scheme_string(value))),
        SteelValue::Null => Ok("'()".to_owned()),
        SteelValue::List(values) => {
            let rendered = values
                .iter()
                .map(steel_literal)
                .collect::<Result<Vec<_>, _>>()?
                .join(" ");
            Ok(format!("(list {rendered})"))
        }
        SteelValue::Row(values) => {
            let rendered = values
                .values()
                .map(steel_literal)
                .collect::<Result<Vec<_>, _>>()?
                .join(" ");
            Ok(format!("(list {rendered})"))
        }
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string replacement allocates at runtime"
    )
)]
fn escape_scheme_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(feature = "engine")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Steel VM values and recursive converters are runtime-only"
    )
)]
fn steel_value_to_boundary_value(
    value: steel::rvals::SteelVal,
    output: &SteelOutputContract,
) -> Result<SteelValue, SteelBoundaryError> {
    match output {
        SteelOutputContract::Scalar(kind) => steel_scalar_to_boundary_value(value, *kind),
        SteelOutputContract::Row(columns) => steel_row_to_boundary_value(value, columns),
        SteelOutputContract::Table(columns) => steel_table_to_boundary_value(value, columns),
    }
}

#[cfg(feature = "engine")]
fn steel_scalar_to_boundary_value(
    value: steel::rvals::SteelVal,
    kind: SteelScalarType,
) -> Result<SteelValue, SteelBoundaryError> {
    match (kind, value) {
        (SteelScalarType::Boolean, steel::rvals::SteelVal::BoolV(value)) => {
            Ok(SteelValue::Boolean(value))
        }
        (SteelScalarType::Integer, steel::rvals::SteelVal::IntV(value)) => {
            i64::try_from(value).map(SteelValue::Integer).map_err(|_| {
                diagnostic_error(SteelDiagnosticKind::Type, "Steel integer did not fit i64")
            })
        }
        (SteelScalarType::Float, steel::rvals::SteelVal::NumV(value)) => {
            Ok(SteelValue::Float(value))
        }
        (SteelScalarType::String, steel::rvals::SteelVal::StringV(value)) => {
            Ok(SteelValue::String(value.to_string()))
        }
        (SteelScalarType::Null, steel::rvals::SteelVal::Void) => Ok(SteelValue::Null),
        (expected, found) => Err(diagnostic_error(
            SteelDiagnosticKind::Type,
            format!("Steel value did not match expected {expected:?}: {found}"),
        )),
    }
}

#[cfg(feature = "engine")]
fn steel_row_values(
    value: steel::rvals::SteelVal,
) -> Result<Vec<steel::rvals::SteelVal>, SteelBoundaryError> {
    let steel::rvals::SteelVal::ListV(values) = value else {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Type,
            "Steel row result must be a list matching declared columns",
        ));
    };
    Ok(values.into_iter().collect())
}

#[cfg(feature = "engine")]
struct SteelRowWidth {
    actual_values: usize,
    declared_columns: usize,
}

#[cfg(feature = "engine")]
fn validate_steel_row_width(width: SteelRowWidth) -> Result<(), SteelBoundaryError> {
    if width.actual_values == width.declared_columns {
        return Ok(());
    }
    Err(diagnostic_error(
        SteelDiagnosticKind::Type,
        format!(
            "Steel row result has {} values for {} declared columns",
            width.actual_values, width.declared_columns
        ),
    ))
}

#[cfg(feature = "engine")]
fn steel_row_to_boundary_value(
    value: steel::rvals::SteelVal,
    columns: &std::collections::BTreeMap<String, SteelScalarType>,
) -> Result<SteelValue, SteelBoundaryError> {
    let values = steel_row_values(value)?;
    validate_steel_row_width(SteelRowWidth {
        actual_values: values.len(),
        declared_columns: columns.len(),
    })?;
    let row = columns
        .iter()
        .zip(values)
        .map(|((name, kind), value)| {
            steel_scalar_to_boundary_value(value, *kind).map(|value| (name.clone(), value))
        })
        .collect::<Result<std::collections::BTreeMap<_, _>, _>>()?;
    Ok(SteelValue::Row(row))
}

#[cfg(feature = "engine")]
fn steel_table_to_boundary_value(
    value: steel::rvals::SteelVal,
    columns: &std::collections::BTreeMap<String, SteelScalarType>,
) -> Result<SteelValue, SteelBoundaryError> {
    let steel::rvals::SteelVal::ListV(rows) = value else {
        return Err(diagnostic_error(
            SteelDiagnosticKind::Type,
            "Steel table result must be a list of row lists",
        ));
    };
    let rows = rows
        .into_iter()
        .map(|row| steel_row_to_boundary_value(row, columns))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SteelValue::List(rows))
}
