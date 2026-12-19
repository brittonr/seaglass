// Pure PRINTF row formatting and SQL expression translation helpers.

fn clamp_i128_to_format_size(val: i128) -> usize {
    let clamped = val.clamp(0, MAX_FORMAT_WIDTH_CHARS as i128);
    match usize::try_from(clamped) {
        Ok(converted) => converted,
        Err(_) => MAX_FORMAT_WIDTH_CHARS,
    }
}

/// Pure: one PRINTF row from values already cast for their conversions; `None` when NULL.
fn printf_pieces_row(pieces: &[PrintfPiece], values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let mut text = String::new();
    for piece in pieces {
        match piece {
            PrintfPiece::Text(literal) => text.push_str(literal),
            PrintfPiece::Value(raw_spec) => {
                let mut spec = raw_spec.clone();
                if let Some(arg_idx) = spec.width_arg {
                    let width_val = values.get(arg_idx).unwrap_or(&AnyValue::Null);
                    if !width_val.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation(
                            "PRINTF width must be an integer".to_string(),
                        ));
                    }
                    let width_i128 = format_size_integer(width_val).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation(
                            "PRINTF width must be an integer".to_string(),
                        )
                    })?;
                    if width_i128 < 0 {
                        spec.is_left_align = true;
                    }
                    let abs_width = width_i128
                        .unsigned_abs()
                        .min(MAX_FORMAT_WIDTH_CHARS as u128);
                    spec.width_chars = match usize::try_from(abs_width) {
                        Ok(converted) => converted,
                        Err(_) => MAX_FORMAT_WIDTH_CHARS,
                    };
                }
                if let Some(arg_idx) = spec.precision_arg {
                    let prec_val = values.get(arg_idx).unwrap_or(&AnyValue::Null);
                    if !prec_val.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation(
                            "PRINTF precision must be an integer".to_string(),
                        ));
                    }
                    let prec_i128 = format_size_integer(prec_val).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation(
                            "PRINTF precision must be an integer".to_string(),
                        )
                    })?;
                    spec.precision_digits = Some(clamp_i128_to_format_size(prec_i128));
                }
                let value = values.get(spec.value_arg).unwrap_or(&AnyValue::Null);
                if value.is_null() {
                    return Ok(None);
                }
                text.push_str(&printf_value(&spec, value)?);
            }
        }
    }
    debug_assert!(!pieces.is_empty() || text.is_empty());
    Ok(Some(text))
}

/// Expected conversion for each PRINTF argument in order, after checking argument count.
pub(crate) fn printf_conversions(format: &str, supplied_count: usize) -> Result<Vec<char>> {
    let pieces = parse_printf_format(format)?;
    let expected_count = pieces
        .iter()
        .filter_map(|piece| match piece {
            PrintfPiece::Value(spec) => Some(
                spec.width_arg
                    .iter()
                    .chain(spec.precision_arg.iter())
                    .copied()
                    .chain(std::iter::once(spec.value_arg))
                    .max()
                    .unwrap_or(spec.value_arg),
            ),
            PrintfPiece::Text(_) => None,
        })
        .max()
        .map_or(0, |max_idx| max_idx.saturating_add(1));
    if expected_count != supplied_count {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "PRINTF format '{format}' has {expected_count} conversions but {supplied_count} arguments follow it"
        )));
    }
    let mut conversions = vec!['s'; expected_count];
    for piece in &pieces {
        if let PrintfPiece::Value(spec) = piece {
            if let Some(idx) = spec.width_arg {
                conversions[idx] = 'd';
            }
            if let Some(idx) = spec.precision_arg {
                conversions[idx] = 'd';
            }
            conversions[spec.value_arg] = spec.conversion;
        }
    }
    debug_assert_eq!(conversions.len(), supplied_count);
    Ok(conversions)
}

/// PRINTF for one row, shared with the validation evaluator.
pub(crate) fn printf_row(format: &str, values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let _ = printf_conversions(format, values.len())?;
    printf_pieces_row(&parse_printf_format(format)?, values)
}

fn translate_function_printf(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let format = sql_string_literal(func, 0, "PRINTF")?;
    let args = translate_function_extract_args(func, now_utc)?;
    let supplied_count = args.len().saturating_sub(1);
    let _ = printf_conversions(&format, supplied_count)?;
    let pieces = parse_printf_format(&format)?;
    if supplied_count == 0 {
        return Ok(lit(format.replace("%%", "%")));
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
            let row_struct = column.struct_()?;
            let columns = row_struct.fields_as_series();
            let mut values = Vec::with_capacity(column.len());
            let mut row_values = Vec::with_capacity(columns.len());
            for row_idx in 0..column.len() {
                row_values.clear();
                for series in &columns {
                    row_values.push(series.get(row_idx)?);
                }
                values.push(
                    printf_pieces_row(&pieces, &row_values)
                        .map_err(|error| PolarsError::ComputeError(error.to_string().into()))?,
                );
            }
            Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    ))
}
