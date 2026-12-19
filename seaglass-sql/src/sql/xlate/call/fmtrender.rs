// Pure FORMAT field rendering, row evaluation, and SQL expression translation helpers.

fn group_thousands_digits(digits: &str) -> String {
    let (whole, fraction) = digits
        .split_once('.')
        .map_or((digits, None), |(w, f)| (w, Some(f)));
    let mut grouped = String::with_capacity(whole.len().saturating_add(whole.len() / 3));
    for (idx, digit) in whole.chars().enumerate() {
        if idx > 0 && whole.len().saturating_sub(idx) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    match fraction {
        Some(frac) => format!("{grouped}.{frac}"),
        None => grouped,
    }
}

fn validate_format_field_type(field: &FormatField, value: &AnyValue<'_>) -> Result<bool> {
    let is_boolean = value.dtype() == DataType::Boolean;
    let is_integer_kind = matches!(field.kind, Some('d' | 'x' | 'X' | 'o' | 'b'));
    let is_integer = value.dtype().is_integer() || (is_boolean && is_integer_kind);
    let is_floating = matches!(value.dtype(), DataType::Float32 | DataType::Float64);
    let is_text = matches!(value.dtype(), DataType::String)
        || matches!(
            value.dtype(),
            DataType::Date | DataType::Datetime(_, _) | DataType::Time
        );
    let kind_error = |kind: char| {
        ExpressionError::UnsupportedOperation(format!(
            "FORMAT type specifier '{kind}' does not format a {} value",
            value.dtype()
        ))
    };
    if let Some(kind) = field.kind {
        match kind {
            'd' if !is_integer => return Err(kind_error('d')),
            's' if !is_text => return Err(kind_error('s')),
            'f' | 'e' | 'E' if !is_floating => return Err(kind_error(kind)),
            'x' | 'X' | 'o' | 'b' if !is_integer => return Err(kind_error(kind)),
            _ => {}
        }
    }
    if field.precision_digits.is_some() && (is_integer || is_boolean) {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT precision is not allowed for an integer or boolean value".to_string(),
        ));
    }
    if field.align == Some('=') && !value.dtype().is_primitive_numeric() && !is_boolean {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT '=' alignment requires a numeric or boolean value".to_string(),
        ));
    }
    if field.sign.is_some() && !value.dtype().is_primitive_numeric() {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT sign flags require a numeric value".to_string(),
        ));
    }
    if !value.dtype().is_primitive_numeric()
        && !is_boolean
        && (field.is_alternate || (field.is_zero && field.align.is_none()))
    {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT numeric flags require a numeric or boolean value".to_string(),
        ));
    }
    let is_numeric = value.dtype().is_primitive_numeric() || (is_boolean && is_integer_kind);
    debug_assert!(!is_integer_kind || is_integer);
    Ok(is_numeric)
}

/// Pure: one `FORMAT` field: numbers honor precision, text is truncated, padded to width.
fn format_field_value(field: &FormatField, value: &AnyValue<'_>) -> Result<String> {
    let is_boolean = value.dtype() == DataType::Boolean;
    let is_numeric = validate_format_field_type(field, value)?;
    if is_numeric {
        return format_number_field(field, value);
    }
    let raw_body = match (value, field.precision_digits) {
        (AnyValue::String(text), prec) => prec.map_or_else(
            || (*text).to_string(),
            |limit| text.chars().take(limit).collect(),
        ),
        (AnyValue::StringOwned(text), prec) => prec.map_or_else(
            || text.to_string(),
            |limit| text.chars().take(limit).collect(),
        ),
        (AnyValue::Float64(num), None) => {
            if num.is_nan() {
                "nan".to_string()
            } else {
                format!("{num:?}")
            }
        }
        (AnyValue::Float32(num), None) => {
            if num.is_nan() {
                "nan".to_string()
            } else {
                format!("{num:?}")
            }
        }
        (other, _) => other.to_string(),
    };
    let body = match field.precision_digits {
        Some(limit_chars) => raw_body.chars().take(limit_chars).collect(),
        None => raw_body,
    };
    let fill_chars = field.width_chars.saturating_sub(body.chars().count());
    let pad = |count: usize| field.fill.to_string().repeat(count);
    debug_assert!(field.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    if is_boolean && field.is_zero && field.align.is_none() {
        return Ok(format!("{body}{}", "0".repeat(fill_chars)));
    }
    match field.align.unwrap_or('<') {
        '>' => Ok(format!("{}{body}", pad(fill_chars))),
        '^' => {
            let left_pad = fill_chars / 2;
            let right_pad = fill_chars.saturating_sub(left_pad);
            Ok(format!("{}{body}{}", pad(left_pad), pad(right_pad)))
        }
        _ => Ok(format!("{body}{}", pad(fill_chars))),
    }
}

fn read_nonneg_format_arg(values: &[AnyValue<'_>], arg_idx: usize, label: &str) -> Result<usize> {
    let val = values.get(arg_idx).unwrap_or(&AnyValue::Null);
    if !val.dtype().is_integer() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "FORMAT {label} must be an integer"
        )));
    }
    let parsed = format_size_integer(val).ok_or_else(|| {
        ExpressionError::UnsupportedOperation(format!("FORMAT {label} must be an integer"))
    })?;
    if parsed < 0 {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "FORMAT {label} must not be negative"
        )));
    }
    Ok(clamp_i128_to_format_size(parsed))
}

/// Pure: one FORMAT row; `None` when a field reads a NULL value.
fn format_pieces_row(pieces: &[FormatPiece], values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let mut text = String::new();
    for piece in pieces {
        match piece {
            FormatPiece::Text(literal) => text.push_str(literal),
            FormatPiece::Field(raw_field) => {
                let mut field = raw_field.clone();
                if let Some(arg_idx) = field.width_arg {
                    field.width_chars = read_nonneg_format_arg(values, arg_idx, "width")?;
                }
                if let Some(arg_idx) = field.precision_arg {
                    field.precision_digits =
                        Some(read_nonneg_format_arg(values, arg_idx, "precision")?);
                }
                let value = values.get(field.argument).unwrap_or(&AnyValue::Null);
                if value.is_null() {
                    return Ok(None);
                }
                text.push_str(&format_field_value(&field, value)?);
            }
        }
    }
    debug_assert!(!pieces.is_empty() || text.is_empty());
    Ok(Some(text))
}

/// Check that every FORMAT field reads a supplied argument.
fn check_format_arguments(
    format: &str,
    pieces: &[FormatPiece],
    supplied_count: usize,
) -> Result<()> {
    for piece in pieces {
        if let FormatPiece::Field(field) = piece {
            for arg_idx in [Some(field.argument), field.width_arg, field.precision_arg]
                .into_iter()
                .flatten()
            {
                if arg_idx >= supplied_count {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "FORMAT string '{format}' reads argument {arg_idx} but only {supplied_count} follow it"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// FORMAT for one row of values, shared with the validation evaluator.
pub(crate) fn format_row(format: &str, values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let pieces = parse_format_string(format)?;
    check_format_arguments(format, &pieces, values.len())?;
    format_pieces_row(&pieces, values)
}

/// `FORMAT(format, args...)`: DuckDB/fmt-style formatting with a literal format string.
fn translate_function_format(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let format = sql_string_literal(func, 0, "FORMAT")?;
    let pieces = parse_format_string(&format)?;
    let args = translate_function_extract_args(func, now_utc)?;
    let supplied_count = args.len().saturating_sub(1);
    check_format_arguments(&format, &pieces, supplied_count)?;
    if supplied_count == 0 {
        let text: String = pieces
            .iter()
            .map(|piece| match piece {
                FormatPiece::Text(lit_text) => lit_text.as_str(),
                FormatPiece::Field(_) => "",
            })
            .collect();
        return Ok(lit(text));
    }
    let fields: Vec<Expr> = args[1..]
        .iter()
        .enumerate()
        .map(|(idx, arg)| arg.clone().alias(format!("_{idx}")))
        .collect();
    debug_assert_eq!(fields.len(), supplied_count);
    Ok(polars_lazy::dsl::as_struct(fields).map(
        move |column| {
            let name = column.name().clone();
            let columns = column.struct_()?.fields_as_series();
            let mut values = Vec::with_capacity(column.len());
            let mut row_values = Vec::with_capacity(columns.len());
            for row_idx in 0..column.len() {
                row_values.clear();
                for series in &columns {
                    row_values.push(series.get(row_idx)?);
                }
                values.push(
                    format_pieces_row(&pieces, &row_values)
                        .map_err(|error| PolarsError::ComputeError(error.to_string().into()))?,
                );
            }
            Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    ))
}
