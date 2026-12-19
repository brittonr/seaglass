// Pure range-frame sparse-table, Arrow/DuckDB type naming, and statistical aggregate helpers.

const MAX_DUCKDB_TYPE_DEPTH: usize = 64;

/// A `RANGE` frame offset: non-negative numeric literal, or fixed-length `INTERVAL` in micros.
fn range_offset(offset: &sqlparser::ast::Expr) -> Result<f64> {
    if let sqlparser::ast::Expr::Interval(interval) = offset {
        let duration = interval_duration(interval)?;
        let mut total_micros: f64 = 0.0;
        let mut digits = String::new();
        let mut chars = duration.chars().peekable();
        while let Some(character) = chars.next() {
            if character.is_ascii_digit() {
                digits.push(character);
                continue;
            }
            let amount: f64 = digits.parse().unwrap_or(0.0);
            digits.clear();
            let unit = if character == 'm' && chars.peek() == Some(&'o') {
                chars.next();
                "mo"
            } else {
                match character {
                    'w' => "w",
                    'd' => "d",
                    'h' => "h",
                    'm' => "m",
                    's' => "s",
                    _ => "y",
                }
            };
            let secs = match unit {
                "w" => 604_800.0,
                "d" => 86_400.0,
                "h" => 3_600.0,
                "m" => 60.0,
                "s" => 1.0,
                _ => {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "RANGE offset {offset}: months and years vary in length; use days or weeks"
                    )));
                }
            };
            total_micros += amount * secs * 1_000_000.0;
        }
        debug_assert!(total_micros >= 0.0);
        return Ok(total_micros);
    }
    if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = offset {
        return text
            .parse::<f64>()
            .ok()
            .filter(|val| val.is_finite() && *val >= 0.0)
            .ok_or_else(|| {
                ExpressionError::UnsupportedOperation(format!(
                    "RANGE offset {offset} must be a non-negative number"
                ))
            });
    }
    Err(ExpressionError::UnsupportedOperation(format!(
        "RANGE offset {offset} must be a numeric literal"
    )))
}

/// Sparse-table range extreme positions for `[first, last]` windows over `values`.
fn range_extreme_positions(
    values: &Series,
    first: &Int64Chunked,
    last: &Int64Chunked,
    is_minimum: bool,
) -> PolarsResult<Vec<Option<usize>>> {
    let cells: Vec<AnyValue<'_>> = values.iter().collect();
    let pick_better = |left: Option<usize>, right: Option<usize>| -> Option<usize> {
        match (left, right) {
            (Some(a_idx), Some(b_idx)) => {
                let ord = cells[a_idx]
                    .partial_cmp(&cells[b_idx])
                    .unwrap_or(std::cmp::Ordering::Equal);
                let should_keep_left = if is_minimum { ord.is_le() } else { ord.is_ge() };
                Some(if should_keep_left { a_idx } else { b_idx })
            }
            (one, None) | (None, one) => one,
        }
    };
    let mut table: Vec<Vec<Option<usize>>> = Vec::with_capacity(16);
    table.push(
        (0..cells.len())
            .map(|idx| (!cells[idx].is_null()).then_some(idx))
            .collect(),
    );
    while u32::try_from(table.len())
        .ok()
        .and_then(|shift| 1_usize.checked_shl(shift))
        .is_some_and(|span| span <= cells.len())
    {
        let prev_level = table.len().saturating_sub(1);
        let step = 1_usize << prev_level;
        let previous = &table[prev_level];
        let next_row: Vec<Option<usize>> = (0..cells.len())
            .map(|idx| {
                let partner = idx
                    .checked_add(step)
                    .and_then(|p| previous.get(p).copied())
                    .flatten();
                pick_better(previous[idx], partner)
            })
            .collect();
        table.push(next_row);
    }
    let mut positions = Vec::with_capacity(cells.len());
    for (from_opt, to_opt) in first.iter().zip(last.iter()) {
        let (Some(from_i64), Some(to_i64)) = (from_opt, to_opt) else {
            positions.push(None);
            continue;
        };
        let (Ok(from_idx), Ok(to_idx)) = (usize::try_from(from_i64), usize::try_from(to_i64))
        else {
            positions.push(None);
            continue;
        };
        if to_idx < from_idx || to_idx >= cells.len() {
            positions.push(None);
            continue;
        }
        let span = to_idx.saturating_sub(from_idx).saturating_add(1);
        let level_idx = match usize::try_from(span.ilog2()) {
            Ok(converted) => converted,
            Err(_) => 0,
        };
        let block_len = 1_usize << level_idx;
        let right_start = to_idx.saturating_add(1).saturating_sub(block_len);
        positions.push(pick_better(
            table[level_idx][from_idx],
            table[level_idx][right_start],
        ));
    }
    debug_assert_eq!(positions.len(), first.len().min(last.len()));
    Ok(positions)
}

/// Pure: an Arrow type name as written for DataFusion's `ARROW_CAST`.
fn arrow_type_by_name(type_name: &str) -> Result<DataType> {
    let compact: String = type_name.chars().filter(|ch| !ch.is_whitespace()).collect();
    debug_assert!(compact.len() <= type_name.len());
    debug_assert!(!compact.chars().any(char::is_whitespace));
    Ok(match compact.as_str() {
        "Int8" => DataType::Int8,
        "Int16" => DataType::Int16,
        "Int32" => DataType::Int32,
        "Int64" => DataType::Int64,
        "UInt8" => DataType::UInt8,
        "UInt16" => DataType::UInt16,
        "UInt32" => DataType::UInt32,
        "UInt64" => DataType::UInt64,
        "Float32" => DataType::Float32,
        "Float64" => DataType::Float64,
        "Boolean" => DataType::Boolean,
        "Utf8" | "LargeUtf8" | "Utf8View" => DataType::String,
        "Date32" => DataType::Date,
        "Timestamp(Millisecond,None)" => DataType::Datetime(TimeUnit::Milliseconds, None),
        "Timestamp(Microsecond,None)" => DataType::Datetime(TimeUnit::Microseconds, None),
        "Timestamp(Nanosecond,None)" => DataType::Datetime(TimeUnit::Nanoseconds, None),
        dict if dict.starts_with("Dictionary(") && dict.ends_with(",Utf8)") => DataType::String,
        _ => {
            return Err(ExpressionError::UnsupportedType(format!(
                "ARROW_CAST type '{type_name}': supported are Int8-64, UInt8-64, Float32/64, Boolean, Utf8/LargeUtf8/Utf8View, Date32, Timestamp(<unit>, None), and Dictionary(<key>, Utf8)"
            )));
        }
    })
}

/// DuckDB's spelling of a column type, iterative over nested List/Array types.
fn duckdb_type_name(mut data_type: &DataType) -> String {
    let mut suffixes: Vec<String> = Vec::with_capacity(4);
    while suffixes.len() < MAX_DUCKDB_TYPE_DEPTH {
        match data_type {
            DataType::List(inner) => {
                suffixes.push("[]".to_string());
                data_type = inner.as_ref();
            }
            DataType::Array(inner, width) => {
                suffixes.push(format!("[{width}]"));
                data_type = inner.as_ref();
            }
            _ => break,
        }
    }
    let mut name = match data_type {
        DataType::Boolean => "BOOLEAN".to_string(),
        DataType::Int8 => "TINYINT".to_string(),
        DataType::Int16 => "SMALLINT".to_string(),
        DataType::Int32 => "INTEGER".to_string(),
        DataType::Int64 => "BIGINT".to_string(),
        DataType::Int128 => "HUGEINT".to_string(),
        DataType::UInt8 => "UTINYINT".to_string(),
        DataType::UInt16 => "USMALLINT".to_string(),
        DataType::UInt32 => "UINTEGER".to_string(),
        DataType::UInt64 => "UBIGINT".to_string(),
        DataType::UInt128 => "UHUGEINT".to_string(),
        DataType::Float32 => "FLOAT".to_string(),
        DataType::Float64 => "DOUBLE".to_string(),
        DataType::String => "VARCHAR".to_string(),
        DataType::Binary => "BLOB".to_string(),
        DataType::Date => "DATE".to_string(),
        DataType::Time => "TIME".to_string(),
        DataType::Datetime(_, None) => "TIMESTAMP".to_string(),
        DataType::Datetime(_, Some(_)) => "TIMESTAMP WITH TIME ZONE".to_string(),
        DataType::Duration(_) => "INTERVAL".to_string(),
        DataType::Decimal(precision, scale) => format!("DECIMAL({precision},{scale})"),
        DataType::Null => "\"NULL\"".to_string(),
        other => other.to_string().to_uppercase(),
    };
    for suffix in suffixes.into_iter().rev() {
        name.push_str(&suffix);
    }
    debug_assert_ne!(name.len(), 0);
    name
}
