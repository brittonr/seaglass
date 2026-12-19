/// Date and literal-argument helpers for the SQL function translator.
///
/// These functions read literal unit, format, and precision arguments from
/// the sqlparser AST before lowering to Polars expressions. Keeping them in
/// a dedicated file keeps the translator section files within the linted
/// length bound.

/// SQL `CURRENT_TIME[(precision)]`, `LOCALTIME[(precision)]`,
/// `CURRENT_TIMESTAMP[(precision)]`, and `LOCALTIMESTAMP[(precision)]`.
fn translate_current_time_function(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let precision = function_time_precision(func, name)?;
    let now_utc = now_utc.ok_or_else(|| {
        ExpressionError::EvaluationError(format!(
            "{name} requires explicit timestamp context; use translate_at(...)"
        ))
    })?;
    let mut timestamp = now_utc.naive_utc();
    if let Some(precision) = precision {
        use chrono::Timelike;
        let factor = 10_u32.pow(9 - precision);
        let nanos = (timestamp.nanosecond() / factor) * factor;
        timestamp = timestamp.with_nanosecond(nanos).unwrap_or(timestamp);
    }
    if matches!(name, "CURRENT_TIME" | "LOCALTIME") {
        Ok(lit(timestamp).cast(DataType::Time))
    } else {
        Ok(lit(timestamp))
    }
}

fn function_time_precision(
    func: &sqlparser::ast::Function,
    name: &str,
) -> Result<Option<u32>> {
    if func.args.len() > 1 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 1,
            actual: func.args.len(),
        });
    }
    let Some(sqlparser::ast::FunctionArg::Unnamed(
        sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::Number(text, _),
        )),
    )) = func.args.first()
    else {
        if func.args.is_empty() {
            return Ok(None);
        }
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} precision must be a literal integer between 0 and 9"
        )));
    };
    let precision = text.parse::<u32>().ok().filter(|value| *value <= 9);
    precision.map(Some).ok_or_else(|| {
        ExpressionError::UnsupportedOperation(format!(
            "{name} precision must be a literal integer between 0 and 9"
        ))
    })
}

/// SQL `DATE_TRUNC(unit, timestamp)` truncated to a calendar boundary.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "DATE_TRUNC keeps a closed unit map; the every-unit invariant is asserted before lowering"
    )
)]
fn translate_function_date_trunc(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATE_TRUNC".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let unit = sql_string_literal(func, 0, "DATE_TRUNC")?.to_ascii_lowercase();
    // DuckDB returns a TIMESTAMP even for a DATE input.
    let expr = args[1].clone().map(
        |column| {
            if column.dtype() == &DataType::Date {
                column.cast(&DataType::Datetime(TimeUnit::Microseconds, None))
            } else {
                Ok(column)
            }
        },
        |_, field| {
            if field.dtype() == &DataType::Date {
                Ok(Field::new(field.name().clone(), DataType::Datetime(TimeUnit::Microseconds, None)))
            } else {
                Ok(field.clone())
            }
        },
    );
    let every = date_trunc_unit(&unit)?.interval;
    debug_assert!(
        ["1000y", "100y", "10y", "1y", "1q", "1mo", "1w", "1d", "1h", "1m", "1s", "1ms", "1us"]
            .contains(&every),
        "every unit must come from the closed DATE_TRUNC map"
    );
    // Polars aligns multi-year steps to 1970; SQL aligns them to year 0 (2024 is in the
    // century starting 2000, as DuckDB), so step back `year mod N` years from the year start.
    let span = match every {
        "1000y" => Some(1000_i64),
        "100y" => Some(100),
        "10y" => Some(10),
        _ => None,
    };
    if let Some(span) = span {
        let year_start = expr.clone().dt().truncate(lit("1y"));
        let back = expr.dt().year().cast(DataType::Int64) % lit(span);
        let offset = polars_lazy::dsl::concat_str([lit("-"), back.cast(DataType::String), lit("y")], "", false);
        return Ok(year_start.dt().offset_by(offset));
    }
    Ok(expr.dt().truncate(lit(every)))
}

pub(crate) struct DateTruncUnit {
    pub(crate) canonical: &'static str,
    pub(crate) interval: &'static str,
}

/// The closed DATE_TRUNC unit table shared by native and scalar execution.
pub(crate) fn date_trunc_unit(unit: &str) -> Result<DateTruncUnit> {
    let (canonical, interval) = match unit {
        "millennium" => ("millennium", "1000y"),
        "century" => ("century", "100y"),
        "decade" => ("decade", "10y"),
        "year" | "yr" | "y" => ("year", "1y"),
        "quarter" => ("quarter", "1q"),
        "month" | "mon" => ("month", "1mo"),
        "week" | "weekofyear" | "w" => ("week", "1w"),
        "day" | "dayofmonth" | "dayofweek" | "dow" | "isodow" | "weekday" | "d" => ("day", "1d"),
        "hour" | "hr" | "h" => ("hour", "1h"),
        "minute" | "min" | "m" => ("minute", "1m"),
        "second" | "sec" | "s" => ("second", "1s"),
        "millisecond" | "milliseconds" | "msec" | "ms" => ("millisecond", "1ms"),
        "microsecond" | "microseconds" | "usec" | "us" => ("microsecond", "1us"),
        _ => return Err(ExpressionError::UnsupportedOperation(format!(
            "DATE_TRUNC unit '{unit}' is not supported (expected millennium, century, decade, year, quarter, month, week, day, hour, minute, second, millisecond, or microsecond)"
        ))),
    };
    Ok(DateTruncUnit { canonical, interval })
}

/// SQL `TRUNC(value[, decimals])` truncated toward zero.
fn translate_function_trunc(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.is_empty() || args.len() > 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "TRUNC".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    if let Some(places) = negative_round_places(func) {
        return Ok(round_to_tens(args[0].clone(), places, true));
    }
    let precision = match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => {
            crate::adapters::eval_round_precision(expr)
        }
        Some(_) => None,
        None => Some(0),
    };
    let precision = precision.ok_or_else(|| {
        ExpressionError::UnsupportedOperation(
            "TRUNC precision must be a literal integer between -18 and 15".to_string(),
        )
    })?;
    Ok(args[0].clone().truncate(precision))
}

/// SQL `STRPTIME(text, format)` parsed into a millisecond datetime.
fn translate_function_strptime(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    translate_function_strptime_with(func, now_utc, true, "STRPTIME")
}

/// DuckDB's `TRY_STRPTIME`: same parsing as `STRPTIME`, NULL instead of an error.
pub(super) fn translate_function_try_strptime(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    translate_function_strptime_with(func, now_utc, false, "TRY_STRPTIME")
}

fn translate_function_strptime_with(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
    strict: bool,
    function: &str,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: function.to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let format = temporal_format_argument(func, function)?;
    let time_only = strptime_format_is_time_only(&format);
    let format = strptime_duckdb_format(&format);
    let has_year = ["%Y", "%y", "%G"].iter().any(|token| format.contains(token));
    let (time_input_prefix, time_format_prefix) = if time_only {
        let has_hour = ["%H", "%h", "%I", "%i"].iter().any(|token| format.contains(token));
        let has_minute = format.contains("%M");
        let has_second = format.contains("%S");
        let has_fraction = ["%f", "%6f", "%9f", "%.f"].iter().any(|token| format.contains(token));
        let mut input = String::new();
        let mut template = String::new();
        if !has_hour {
            input.push_str("00:");
            template.push_str("%H:");
        }
        if !has_minute && (has_second || has_fraction) {
            input.push_str("00:");
            template.push_str("%M:");
        }
        if !has_second && has_fraction && !has_minute {
            input.push_str("00.");
            template.push_str("%S.");
        }
        (input, template)
    } else {
        (String::new(), String::new())
    };
    let date_prefix = if !time_only && !has_year { Some("1900-") } else { None };
    let format = if date_prefix.is_some() {
        format!("%Y-{format}")
    } else if time_only {
        format!("%Y-%m-%d {time_format_prefix}{format}")
    } else {
        format
    };
    // DuckDB fills a trailing week number with its first day; chrono needs a weekday.
    let week_default = if format.ends_with("%W") {
        Some(("%u", "-1"))
    } else if format.ends_with("%U") {
        Some(("%w", "-0"))
    } else if format.ends_with("%V") {
        Some(("%u", "-1"))
    } else {
        None
    };
    let format = week_default.map_or(format.clone(), |(suffix, _)| format!("{format}-{suffix}"));
    // DuckDB fills a trailing hour's missing minute with zero.
    let hour_default = format.ends_with("%H")
        || format.ends_with("%I")
        || (format.ends_with("%p") && !format.contains("%M") && (format.contains("%H") || format.contains("%I")));
    let format = if hour_default { format!("{format}:%M") } else { format };
    let options = polars::prelude::StrptimeOptions {
        format: Some(format.into()),
        strict,
        exact: true,
        cache: true,
    };
    let mut pieces = Vec::new();
    if time_only {
        pieces.push(lit("1900-01-01 "));
        if !time_input_prefix.is_empty() {
            pieces.push(lit(time_input_prefix));
        }
    } else if date_prefix.is_some() {
        pieces.push(lit("1900-"));
    }
    pieces.push(if strict { args[0].clone() } else { args[0].clone().cast(DataType::String) });
    if let Some((_, suffix)) = week_default {
        pieces.push(lit(suffix));
    }
    if hour_default {
        pieces.push(lit(":00"));
    }
    let text = if pieces.len() == 1 {
        pieces.pop().unwrap_or_else(|| lit(NULL))
    } else {
        polars_lazy::dsl::concat_str(pieces, "", false)
    };
    Ok(text.str().to_datetime(
        Some(TimeUnit::Milliseconds),
        None,
        options,
        lit("raise"),
    ))
}

/// MySQL `STR_TO_DATE(text, format)`: translate MySQL minute/second specifiers
/// to chrono's and return a DATE when the format has no time fields.
fn translate_function_str_to_date(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "STR_TO_DATE".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let mysql_format = sql_string_literal(func, 1, "STR_TO_DATE")?;
    let kind = mysql_date_format_kind(&mysql_format);
    let format = mysql_date_format_to_chrono(&mysql_format, "STR_TO_DATE")?;
    let options = polars::prelude::StrptimeOptions {
        format: Some(format.into()),
        strict: true,
        exact: true,
        cache: true,
    };
    if matches!(kind, MysqlDateFormatKind::Time) {
        return Ok(args[0].clone().str().to_time(options));
    }
    let parsed = args[0].clone().str().to_datetime(
        Some(TimeUnit::Microseconds),
        None,
        options,
        lit("raise"),
    );
    if matches!(kind, MysqlDateFormatKind::DateTime) {
        Ok(parsed)
    } else {
        Ok(parsed.dt().date())
    }
}

pub(crate) enum MysqlDateFormatKind {
    Date,
    Time,
    DateTime,
}

/// Classify unescaped MySQL directives for native and scalar STR_TO_DATE.
pub(crate) fn mysql_date_format_kind(format: &str) -> MysqlDateFormatKind {
    let mut has_time = false;
    let mut has_date = false;
    let mut characters = format.chars();
    while let Some(character) = characters.next() {
        if character != '%' {
            continue;
        }
        match characters.next() {
            Some('H' | 'h' | 'I' | 'i' | 'k' | 'l' | 's' | 'S' | 'T' | 'r' | 'f' | 'p') => has_time = true,
            Some('Y' | 'y' | 'm' | 'c' | 'd' | 'e' | 'j' | 'M' | 'b' | 'a' | 'W' | 'w' | 'U' | 'u') => has_date = true,
            _ => {}
        }
    }
    match (has_date, has_time) {
        (false, true) => MysqlDateFormatKind::Time,
        (true, true) => MysqlDateFormatKind::DateTime,
        _ => MysqlDateFormatKind::Date,
    }
}

/// Translate MySQL date-format specifiers to chrono's. Unknown specifiers
/// fail closed instead of formatting or parsing a different field.
pub(crate) fn mysql_date_format_to_chrono(format: &str, function_name: &str) -> Result<String> {
    let mut translated = String::with_capacity(format.len());
    let mut chars = format.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            translated.push(character);
            continue;
        }
        let Some(specifier) = chars.next() else {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{function_name} format ends with a bare '%'"
            )));
        };
        let chrono = match specifier {
            '%' => "%%",
            'a' => "%a",
            'b' => "%b",
            'c' => "%-m",
            'd' => "%d",
            'e' => "%-d",
            'f' => "%6f",
            'H' => "%H",
            'h' | 'I' => "%I",
            'i' => "%M",
            'j' => "%j",
            'k' => "%-H",
            'l' => "%-I",
            'M' => "%B",
            'm' => "%m",
            'p' => "%p",
            'r' => "%r",
            'S' | 's' => "%S",
            'T' => "%T",
            'U' => "%U",
            'u' => "%W",
            'W' => "%A",
            'w' => "%w",
            'Y' => "%Y",
            'y' => "%y",
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "{function_name} format specifier '%{specifier}' is not supported"
                )))
            }
        };
        translated.push_str(chrono);
    }
    Ok(translated)
}

/// MySQL `DATE_FORMAT(timestamp, format)`; `%i`/`%s` are MySQL minute/second
/// specifiers rather than chrono's month/second spellings.
fn translate_function_date_format(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATE_FORMAT".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let format = sql_string_literal(func, 1, "DATE_FORMAT")?;
    let format = mysql_date_format_to_chrono(&format, "DATE_FORMAT")?;
    Ok(strftime_with_midnight(args[0].clone(), &format))
}

/// SQL `strftime(timestamp, format)` formatted with a chrono-compatible style.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "STRFTIME validates its literal format before lowering; the format invariant is asserted at its single logic point"
    )
)]
fn translate_function_strftime(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "STRFTIME".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let format = temporal_format_argument(func, "STRFTIME")?;
    debug_assert!(
        !format.is_empty(),
        "STRFTIME format must be the literal string from the AST"
    );
    Ok(strftime_with_midnight(args[0].clone(), &format))
}

/// Read a literal string argument from the SQL function AST.
fn sql_string_literal(
    func: &sqlparser::ast::Function,
    index: usize,
    function_name: &str,
) -> Result<String> {
    match func.args.get(index) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)),
        ))) => Ok(text.clone()),
        None => Err(ExpressionError::UnsupportedOperation(format!(
            "{function_name} argument {} must be a literal string",
            index.saturating_add(1)
        ))),
        Some(_) => Err(ExpressionError::UnsupportedOperation(format!(
            "{function_name} argument {} must be a literal string",
            index.saturating_add(1)
        ))),
    }
}

/// SQL `ROUND(x, n)` rounded half away from zero with n decimal places.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "ROUND reads its literal precision from the AST; the precision bound is asserted before lowering"
    )
)]
fn translate_function_round(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.is_empty() || args.len() > 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "ROUND".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    if let Some(places) = negative_round_places(func) {
        return Ok(round_to_tens(args[0].clone(), places, false));
    }
    let precision = match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => {
            crate::adapters::eval_round_precision(expr)
        }
        Some(_) => None,
        None => Some(0),
    };
    let precision = precision.ok_or_else(|| {
        ExpressionError::UnsupportedOperation(
            "ROUND precision must be a literal integer between -18 and 15".to_string(),
        )
    })?;
    debug_assert!(
        precision <= 15,
        "ROUND precision must stay within the accepted literal bound"
    );
    if let Some(folded) = crate::decimal_fold::fold_round_function(func) {
        if let Ok(value) = folded.parse::<f64>() {
            return Ok(lit(value));
        }
    }
    Ok(args[0]
        .clone()
        .round(precision, polars::prelude::RoundMode::HalfAwayFromZero))
}

/// The chrono format for a date/time format argument. `TO_CHAR`, `TO_DATE`,
/// `TO_TIMESTAMP`, and `TO_DATETIME` take PostgreSQL template patterns
/// (`YYYY-MM-DD HH24:MI:SS`); a format containing `%` is already chrono/strftime
/// style and is used as written, as is every `STRFTIME`/`STRPTIME` format.
fn temporal_format_argument(func: &sqlparser::ast::Function, fallback_name: &str) -> Result<String> {
    let name = func.name.to_string().to_uppercase();
    let format = sql_string_literal(func, 1, if name.is_empty() { fallback_name } else { &name })?;
    if format.contains('%') || !matches!(name.as_str(), "TO_CHAR" | "TO_DATE" | "TO_TIMESTAMP" | "TO_DATETIME") {
        return Ok(format);
    }
    postgres_template_to_chrono(&format, &name)
}

/// Pure: a PostgreSQL date/time template as a chrono format. Unrecognized letters and
/// punctuation are copied, `"quoted"` text is literal, and `FM` drops the padding of
/// the next numeric field; templates chrono cannot express are refused.
pub(crate) fn postgres_template_to_chrono(template: &str, function_name: &str) -> Result<String> {
    // Longest patterns first so `YYYY` is not read as two `YY`.
    const PATTERNS: [(&str, &str, &str); 22] = [
        ("YYYY", "%Y", "%Y"),
        ("HH24", "%H", "%-H"),
        ("HH12", "%I", "%-I"),
        ("MONTH", "%B", "%B"),
        ("Month", "%B", "%B"),
        ("month", "%B", "%B"),
        ("DDD", "%j", "%-j"),
        ("Mon", "%b", "%b"),
        ("MON", "%b", "%b"),
        ("Day", "%A", "%A"),
        ("DAY", "%A", "%A"),
        ("YY", "%y", "%y"),
        ("MM", "%m", "%-m"),
        ("DD", "%d", "%-d"),
        ("HH", "%I", "%-I"),
        ("MI", "%M", "%-M"),
        ("SS", "%S", "%-S"),
        ("MS", "%3f", "%3f"),
        ("US", "%6f", "%6f"),
        ("Dy", "%a", "%a"),
        ("AM", "%p", "%p"),
        ("PM", "%p", "%p"),
    ];
    const UNSUPPORTED: [&str; 6] = ["TZ", "OF", "IW", "WW", "CC", "Q"];
    let mut output = String::with_capacity(template.len().saturating_mul(2));
    let mut rest = template;
    let mut fill_mode = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("FM") {
            fill_mode = true;
            rest = after;
            continue;
        }
        if let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or(quoted.len());
            output.push_str(&quoted[..end].replace('%', "%%"));
            rest = quoted.get(end.saturating_add(1)..).unwrap_or("");
            continue;
        }
        if let Some((pattern, padded, unpadded)) = PATTERNS.iter().find(|(pattern, _, _)| rest.starts_with(pattern)) {
            output.push_str(if fill_mode { unpadded } else { padded });
            fill_mode = false;
            rest = &rest[pattern.len()..];
            continue;
        }
        if let Some(pattern) = UNSUPPORTED.iter().find(|pattern| rest.starts_with(*pattern)) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{function_name} template pattern '{pattern}' is not supported; use YYYY, MM, DD, HH24, MI, SS, Mon, Month, Dy, Day, or a strftime format with %"
            )));
        }
        let mut characters = rest.chars();
        if let Some(character) = characters.next() {
            output.push(character);
        }
        rest = characters.as_str();
    }
    Ok(output)
}

/// The `k` of a ROUND/TRUNC call whose precision is the literal `-k`.
fn negative_round_places(func: &sqlparser::ast::Function) -> Option<u32> {
    match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => {
            crate::adapters::eval_negative_round_places(expr)
        }
        _ => None,
    }
}

/// `ROUND(x, -k)` / `TRUNC(x, -k)`: integers stay integers (rounded half away from zero to
/// a multiple of 10^k, failing when that overflows); floats round the same way.
fn round_to_tens(value: Expr, places: u32, truncate: bool) -> Expr {
    value.map(
        move |column| {
            let name = column.name().clone();
            if column.dtype().is_integer() {
                let values = column.cast(&DataType::Int64)?;
                let rounded = values
                    .i64()?
                    .iter()
                    .map(|value| {
                        value
                            .map(|value| {
                                crate::adapters::round_integer_to_tens(value, places, truncate).ok_or_else(|| {
                                    PolarsError::ComputeError("ROUND to a negative precision overflowed BIGINT".into())
                                })
                            })
                            .transpose()
                    })
                    .collect::<PolarsResult<Int64Chunked>>()?;
                return Ok(rounded.with_name(name).into_column());
            }
            let values = column.cast(&DataType::Float64)?;
            let rounded = values.f64()?.apply_values(|value| crate::adapters::round_float_to_tens(value, places, truncate));
            Ok(rounded.with_name(name).into_column())
        },
        |_, field| {
            let dtype = field.dtype().clone().materialize_unknown(false)?;
            Ok(Field::new(field.name().clone(), if dtype.is_integer() { DataType::Int64 } else { DataType::Float64 }))
        },
    )
}

/// True when the format has time fields but no date fields, which DuckDB
/// anchors to 1900-01-01 instead of chrono's year 1.
pub(crate) fn strptime_format_is_time_only(format: &str) -> bool {
    let mut has_time = false;
    let mut chars = format.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            continue;
        }
        match chars.next() {
            Some('H' | 'h' | 'I' | 'i' | 'M' | 's' | 'S' | 'T' | 'r' | 'f' | 'p' | 'n') => has_time = true,
            Some('Y' | 'y' | 'm' | 'c' | 'd' | 'e' | 'j' | 'b' | 'B' | 'a' | 'A' | 'W' | 'w' | 'U' | 'u' | 'G' | 'V' | 'x') => return false,
            _ => {}
        }
    }
    has_time
}

/// DuckDB's parse-time spellings for `%c`, `%x`, and `%n`; every other specifier
/// is passed through unchanged.
pub(crate) fn strptime_duckdb_format(format: &str) -> String {
    let mut out = String::with_capacity(format.len());
    let mut chars = format.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('c') => out.push_str("%Y-%m-%d %H:%M:%S"),
            Some('x') => out.push_str("%Y-%m-%d"),
            Some('n') => out.push_str("%9f"),
            Some('f') => {
                // DuckDB accepts one through nine fraction digits after a dot;
                // chrono's `%.f` does, while `%f` requires a fixed width.
                if out.ends_with('.') {
                    out.pop();
                    out.push_str("%.f");
                } else {
                    out.push_str("%6f");
                }
            }
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// `%f` is six digits of microseconds in C, Python, and DuckDB `STRFTIME`; chrono's `%f`
/// is nine digits of nanoseconds. Spell a bare `%f` as chrono's `%6f` (`%%f` stays text).
fn strftime_microseconds(format: &str) -> String {
    let mut out = String::with_capacity(format.len() + 2);
    let mut chars = format.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('f') => out.push_str("%6f"),
            // Naive timestamps are UTC: `%z` is `+00` and `%Z` is empty, as in DuckDB.
            Some('z') => out.push_str("+00"),
            Some('Z') => {}
            // DuckDB's `%c`/`%x` are ISO-like, not chrono's C-locale forms.
            Some('c') => out.push_str("%Y-%m-%d %H:%M:%S"),
            Some('x') => out.push_str("%Y-%m-%d"),
            // DuckDB's `%n` is nine digits of nanoseconds, not a newline.
            Some('n') => out.push_str("%9f"),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// STRFTIME where a DATE formats its time fields as midnight, as in DuckDB; Polars
/// refuses `%H` and similar on a Date column.
fn strftime_with_midnight(value: Expr, format: &str) -> Expr {
    let moment = DataType::Datetime(TimeUnit::Microseconds, None);
    let output = moment.clone();
    value
        .map(
            move |column| match column.dtype() {
                DataType::Date => column.cast(&moment),
                DataType::Datetime(_, _) | DataType::Time => Ok(column),
                other => Err(polars::error::PolarsError::ComputeError(
                    format!("STRFTIME/TO_CHAR expects a date, time, or timestamp, got {other}").into(),
                )),
            },
            move |_, field| {
                Ok(Field::new(
                    field.name().clone(),
                    match field.dtype() {
                        DataType::Date | DataType::Time => field.dtype().clone(),
                        _ => output.clone(),
                    },
                ))
            },
        )
        .dt()
        .strftime(&strftime_microseconds(format))
}
