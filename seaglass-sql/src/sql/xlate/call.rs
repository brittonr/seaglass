/// Translate a SQL function call to a Polars expression.
///
/// Maps standard SQL functions to their Polars equivalents. Functions that only
/// the autocomplete/registry catalog lists (SPLIT, ROW_NUMBER, ...) fail
/// closed with a "not supported by the current SQL engine" diagnostic.

fn translate_function(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if let Some(rewritten) = crate::function_rewrites::rewrite_function(func)? {
        return translate_inner(&rewritten, now_utc);
    }
    if let Some(applied) = translate_list_lambda(func, now_utc)? {
        return Ok(applied);
    }
    let raw_name = func.name.to_string().to_uppercase();
    let name = super::function_aliases::canonical_function_name(&raw_name).to_string();
    if name == "VERSION" {
        if !func.args.is_empty() {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.clone(),
                expected: 0,
                actual: func.args.len(),
            });
        }
        return Ok(lit(concat!("seaglass-sql ", env!("CARGO_PKG_VERSION"))));
    }
    if name == "IN_SEARCH_PATH" {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(&name, &args, 2)?;
        let catalog = args[0].clone().cast(DataType::String);
        let schema = args[1].clone().cast(DataType::String);
        return Ok(catalog
            .clone()
            .eq(lit("memory"))
            .or(catalog.eq(lit("")))
            .and(schema.eq(lit("main"))));
    }
    if name == "CURRENT_SCHEMAS" {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(&name, &args, 1)?;
        let flag = args[0].clone().cast(DataType::Boolean);
        let empty = string_list_literal(&[]);
        let all = string_list_literal(&["main", "main", "main", "pg_catalog"]);
        return Ok(when(flag.clone().is_null())
            .then(lit(NULL).cast(DataType::List(Box::new(DataType::String))))
            .when(flag)
            .then(all)
            .otherwise(empty));
    }
    if name == "CURRENT_ROLE" {
        if !func.args.is_empty() {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.clone(),
                expected: 0,
                actual: func.args.len(),
            });
        }
        return Ok(lit("duckdb"));
    }
    if matches!(name.as_str(), "CURRENT_USER" | "SESSION_USER" | "USER") {
        if !func.args.is_empty() {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.clone(),
                expected: 0,
                actual: func.args.len(),
            });
        }
        return Ok(lit("duckdb"));
    }
    if matches!(name.as_str(), "CURRENT_DATABASE" | "CURRENT_SCHEMA") {
        if !func.args.is_empty() {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.clone(),
                expected: 0,
                actual: func.args.len(),
            });
        }
        return Ok(lit(if name == "CURRENT_DATABASE" { "memory" } else { "main" }));
    }
    if let Some(metric) = list_metric_kind(&name) {
        return translate_list_metric(func, &name, metric, now_utc);
    }
    if name == "ARRAY_CROSS_PRODUCT" {
        return translate_cross_product(func, now_utc);
    }
    if func.args.iter().any(|arg| matches!(arg, sqlparser::ast::FunctionArg::Named { .. })) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "named arguments are not implemented; use positional arguments",
        }));
    }
    if func.distinct && !translate_function_is_aggregate(&name) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "DISTINCT arguments are only supported by aggregate functions",
        }));
    }
    if func.distinct
        && matches!(name.as_str(), "COUNT" | "COUNT_BIG")
        && func.args.iter().any(|arg| {
            matches!(arg, sqlparser::ast::FunctionArg::Unnamed(
                sqlparser::ast::FunctionArgExpr::Wildcard
            ))
        })
    {
        if func.args.len() != 1 {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.clone(),
                expected: 1,
                actual: func.args.len(),
            });
        }
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "DISTINCT * is not supported; name the DISTINCT columns explicitly",
        }));
    }
    if func.over.is_some()
        && matches!(name.as_str(), "ROW_NUMBER" | "RANK" | "DENSE_RANK" | "PERCENT_RANK" | "CUME_DIST")
        && !func.args.is_empty()
    {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.clone(),
            expected: 0,
            actual: func.args.len(),
        });
    }
    if func.args.iter().any(|arg| match arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
            !matches!(name.as_str(), "COUNT" | "COUNT_BIG")
        }
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::QualifiedWildcard(_)) => true,
        _ => false,
    }) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "wildcard arguments are only supported as unqualified COUNT(*) or COUNT_BIG(*)",
        }));
    }
    if func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls)
        && !matches!(name.as_str(), "FIRST_VALUE" | "LAST_VALUE" | "LAG" | "LEAD" | "NTH_VALUE")
    {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "IGNORE NULLS is not implemented",
        }));
    }
    if !func.order_by.is_empty()
        && !matches!(
            name.as_str(),
            "STRING_AGG" | "GROUP_CONCAT" | "LISTAGG" | "LIST" | "FIRST" | "LAST" | "SEAGLASS_LIST_FILTER"
        )
    {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: if translate_function_is_aggregate(&name) {
                "aggregate ORDER BY is only implemented for STRING_AGG, GROUP_CONCAT, ARRAY_AGG, LIST, FIRST, and LAST"
            } else {
                "internal ORDER BY is not supported for this function"
            },
        }));
    }
    // Skipping the window would evaluate `SUM(x) OVER (PARTITION BY y)` as the
    // whole-table `SUM(x)`, so an `OVER` clause fails closed like the
    // registry-only window helpers.
    if func.over.is_some() {
        match name.as_str() {
            "ROW_NUMBER" => return translate_function_row_number(func, now_utc),
            "NTILE" => return translate_function_ntile(func, now_utc),
            "CUM_SUM" | "CUM_MIN" | "CUM_MAX" | "CUM_COUNT" => {
                return translate_function_cumulative(func, &name, now_utc);
            }
            "LAG" | "LEAD" => return translate_function_lag_lead(func, &name, now_utc),
            "FIRST_VALUE" | "LAST_VALUE" => {
                return translate_function_edge_value(func, &name, now_utc);
            }
            "NTH_VALUE" => return translate_function_nth_value(func, now_utc),
            "RANK" | "DENSE_RANK" | "PERCENT_RANK" | "CUME_DIST" => {
                return translate_function_rank(func, &name, now_utc);
            }
            "BOOL_AND" | "BOOL_OR" | "EVERY" => return translate_boolean_window(func, &name, now_utc),
            "PRODUCT" | "ENTROPY" | "SKEWNESS" | "KURTOSIS" | "KURTOSIS_POP" | "MAD" | "FSUM" | "FAVG" | "QUANTILE" | "PERCENTILE_DISC" | "BIT_AND" | "BIT_OR" | "BIT_XOR" | "REGR_SLOPE" | "REGR_INTERCEPT" | "REGR_COUNT" | "REGR_R2" | "REGR_AVGX" | "REGR_AVGY" | "REGR_SXX" | "REGR_SYY" | "REGR_SXY" | "MAX_BY" | "MIN_BY" | "ARG_MAX" | "ARG_MIN" | "ARG_MAX_NULL" | "ARG_MIN_NULL" | "ARG_MAX_NULLS_LAST" | "ARG_MIN_NULLS_LAST" => {
                return translate_partition_aggregate(func, &name, now_utc);
            }
            "LIST" | "ARRAY_AGG" => return translate_list_window(func, &name, now_utc),
            "SUM" | "AVG" | "MIN" | "MAX" | "COUNT" | "COUNT_DISTINCT" | "MEDIAN"
            | "STDDEV" | "STDDEV_SAMP" | "STDDEV_POP" | "SEM" | "VARIANCE" | "VAR_SAMP" | "VAR_POP" | "COUNT_NULL"
            | "NULL_RATE" | "PERCENTILE" | "PERCENTILE_CONT" | "QUARTILE" | "MODE" | "CORR" | "COVAR"
            | "STRING_AGG" | "ANY_VALUE" | "FIRST" | "LAST" | "COUNT_STAR" | "COUNT_IF" => {
                if let Some(running) = translate_running_aggregate(func, &name, now_utc)? {
                    return Ok(running);
                }
                return translate_function_window_aggregate(func, &name, now_utc);
            }
            _ => {}
        }
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: &name,
            detail: "window functions (OVER) are not implemented in the Polars-backed expression translator yet",
        }));
    }
    if matches!(name.as_str(), "LIST_VALUE" | "LIST_PACK" | "ARRAY_VALUE" | "UNPIVOT_LIST") {
        // DuckDB's list/array constructor: one list per row from positional values.
        if name == "ARRAY_VALUE" && func.args.is_empty() {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name,
                expected: 1,
                actual: 0,
            });
        }
        if func.args.is_empty() {
            // `LIST_VALUE()` is one empty list per row.
            let empty = Series::new_empty(PlSmallStr::EMPTY, &DataType::Null);
            return Ok(lit(empty
                .implode()
                .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?
                .into_series())
            .first());
        }
        let mut elements = Vec::with_capacity(func.args.len());
        for arg in &func.args {
            let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) = arg else {
                return Err(ExpressionError::UnsupportedOperation(
                    "LIST_VALUE takes positional values".to_string(),
                ));
            };
            elements.push(nest_list_element(translate_inner(expr, now_utc)?));
        }
        return polars_lazy::dsl::concat_list(elements).map_err(|error| {
            ExpressionError::EvaluationError(format!("LIST_VALUE failed: {error}"))
        });
    }
    if name == "CONCAT_WS" {
        return translate_function_concat_ws(func, now_utc);
    }
    if name == "PRINTF" {
        return translate_function_printf(func, now_utc);
    }
    if name == "FORMAT" {
        return translate_function_format(func, now_utc);
    }
    if name == "ARROW_CAST" {
        // DataFusion's `ARROW_CAST(x, 'Int64')`: a strict cast to a named Arrow type.
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(&name, &args, 2)?;
        let type_name = sql_string_literal(func, 1, "ARROW_CAST")?;
        return Ok(args[0].clone().strict_cast(arrow_type_by_name(&type_name)?));
    }
    if name == "LPAD" || name == "RPAD" {
        return translate_function_pad(func, &name, now_utc);
    }
    if name == "MOD" {
        return translate_function_mod(func, now_utc);
    }
    if name == "DATE_PART" || name == "DATEPART" {
        return translate_function_date_part(func, now_utc);
    }
    if matches!(
        name.as_str(),
        "CURRENT_TIME" | "LOCALTIME" | "CURRENT_TIMESTAMP" | "LOCALTIMESTAMP"
    ) {
        return translate_current_time_function(func, &name, now_utc);
    }
    if (name == "TO_DATE" || name == "TO_DATETIME") && func.args.len() == 2 {
        let parsed = translate_function_strptime(func, now_utc)?;
        return if name == "TO_DATE" {
            Ok(parsed.dt().date())
        } else {
            Ok(parsed)
        };
    }
    if name == "TO_TIMESTAMP" && func.args.len() == 2 {
        return translate_function_strptime(func, now_utc);
    }
    // DuckDB's `DATE_DIFF(part, start, end)` is `DATEDIFF(part, start, end)`; the
    // two-argument MySQL form (`start - end` in days) stays below.
    if matches!(name.as_str(), "DATE_DIFF" | "DATESUB") && func.args.len() == 3 {
        // DuckDB counts unit boundaries: below a month it truncates both ends to the unit
        // first (23:30 to 01:15 the next day is 1 day, where DATEDIFF measures elapsed time),
        // and a week is the calendar-day difference / 7, truncated toward zero. Month,
        // quarter, and year already count boundaries.
        if let Some(unit) = datediff_sub_month_unit(func) {
            if matches!(unit, "hour" | "minute" | "second" | "millisecond" | "microsecond" | "nanosecond") {
                return translate_function_datediff(func, now_utc);
            }
            let truncate_to = if unit == "week" { "day" } else { unit };
            let truncated = |position: usize| -> Option<sqlparser::ast::FunctionArg> {
                let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(value)) = func.args.get(position)? else {
                    return None;
                };
                Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                    sqlparser::ast::Expr::Function(sqlparser::ast::Function {
                        name: sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new("DATE_TRUNC")]),
                        args: vec![
                            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                                sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(truncate_to.to_string())),
                            )),
                            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(value.clone())),
                        ],
                        over: None,
                        distinct: false,
                        special: false,
                        order_by: Vec::new(),
                        filter: None,
                        null_treatment: None,
                    }),
                )))
            };
            if let (Some(start), Some(end)) = (truncated(1), truncated(2)) {
                let mut boundaries = func.clone();
                boundaries.args = vec![
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(truncate_to.to_string())),
                    )),
                    start,
                    end,
                ];
                let counted = translate_function_datediff(&boundaries, now_utc)?;
                if unit != "week" {
                    return Ok(counted);
                }
                return Ok(when(counted.clone().gt_eq(lit(0_i64)))
                    .then(counted.clone() / lit(7_i64))
                    .otherwise(lit(0_i64) - (lit(0_i64) - counted) / lit(7_i64)));
            }
        }
        return translate_function_datediff(func, now_utc);
    }
    if name == "DATEDIFF" || name == "TIMESTAMPDIFF" {
        return translate_function_datediff(func, now_utc);
    }
    if name == "DATEADD" || name == "TIMESTAMPADD" {
        return translate_function_dateadd(func, now_utc);
    }
    if let ("DATE_ADD" | "DATE_SUB", [
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(value)),
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(interval @ sqlparser::ast::Expr::Interval(_))),
    ]) = (name.as_str(), func.args.as_slice())
    {
        let op = if name == "DATE_ADD" { sqlparser::ast::BinaryOperator::Plus } else { sqlparser::ast::BinaryOperator::Minus };
        return translate_binary_op(value, &op, interval, now_utc);
    }
    if name == "TIME_BUCKET" {
        // The bucket width is an INTERVAL literal that is not a standalone value, so
        // translate only the bucketed expression and optional origin; the date
        // translator parses the width from the function node.
        if func.args.len() != 2 && func.args.len() != 3 {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name,
                expected: 2,
                actual: func.args.len(),
            });
        }
        let Some(second) = function_argument_expr(func, 1) else {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name,
                expected: 2,
                actual: func.args.len(),
            });
        };
        let mut synthetic = vec![lit(NULL), translate_inner(second, now_utc)?];
        if let Some(origin) = function_argument_expr(func, 2) {
            synthetic.push(translate_inner(origin, now_utc)?);
        }
        return translate_function_date("TIME_BUCKET", &synthetic, now_utc, Some(func));
    }
    validate_literal_function_arguments(&name, func)?;
    let args = translate_function_extract_args(func, now_utc)?;

    match name.as_str() {
        // ROUND needs the original AST to read its literal precision.
        "ROUND" => translate_function_round(func, now_utc),
        "TRUNC" | "TRUNCATE" => translate_function_trunc(func, now_utc),
        // DATE_TRUNC and STRFTIME read literal unit/format arguments.
        "DATE_TRUNC" | "DATETRUNC" => translate_function_date_trunc(func, now_utc),
        "DATE_FORMAT" | "TIME_FORMAT" => translate_function_date_format(func, now_utc),
        "STRFTIME" | "TO_CHAR" => translate_function_strftime(func, now_utc),
        "STRPTIME" => translate_function_strptime(func, now_utc),
        "TRY_STRPTIME" => translate_function_try_strptime(func, now_utc),
        "STR_TO_DATE" => translate_function_str_to_date(func, now_utc),
        // Split-part helpers normalize dynamic one-based indices.
        "SPLIT_PART" => translate_function_split_part(func, &args, "SPLIT_PART", false),
        "REGEXP_SPLIT_PART" | "REGEX_SPLIT_PART" => {
            translate_function_split_part(func, &args, "REGEXP_SPLIT_PART", true)
        }
        "LIST_GET" | "ARRAY_GET" => translate_function_list_get(&name, &args),
        "GREATEST" | "LEAST" => {
            if args.len() < 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.clone(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let result = if name == "GREATEST" {
                polars_lazy::dsl::max_horizontal(&args)
            } else {
                polars_lazy::dsl::min_horizontal(&args)
            };
            result.map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} failed: {error}"))
            })
        }
        // Try aggregate functions first
        name if translate_function_is_aggregate(name) => {
            translate_function_aggregate(func, name, &args, now_utc)
        }
        // Try validation helpers
        name if translate_function_is_validation(name) => {
            translate_function_validation(name, &args)
        }
        // Try regex helpers
        name if translate_function_is_regex(name) => {
            translate_function_regex(func, name, &args)
        }
        // Try fuzzy/string-distance helpers
        name if translate_function_is_fuzzy(name) => translate_function_fuzzy(name, &args),
        // Try string functions
        name if translate_function_is_string(name) => {
            translate_function_string(name, &args, func)
        }
        // Try date functions
        name if translate_function_is_date(name) => translate_function_date(name, &args, now_utc, Some(func)),
        // Try math functions
        name if translate_function_is_math(name) => translate_function_math(
            name,
            &args,
            first_function_argument_is_literal(func),
        ),
        // Try null-test helpers
        name if translate_function_is_null_check(name) => {
            translate_function_null_check(name, &args)
        }
        // Try explicit conversion helpers
        name if translate_function_is_conversion(name) => {
            translate_function_conversion(name, &args)
        }
        // Try conditional functions
        name if translate_function_is_conditional(name) => {
            translate_function_conditional(name, &args)
        }
        // Try value-format checks
        name if translate_function_is_type_check(name) => {
            translate_function_type_check(name, &args)
        }
        _ => translate_unknown_or_registry_only_function(&name),
    }
}

/// SQL indexed list access with dynamic positive 1-based positions.
fn translate_function_list_get(
    name: &str,
    args: &[Expr],
) -> Result<Expr> {
    require_args(name, args, 2)?;
    let index = positive_one_based_index(args[1].clone());
    Ok(nullable_list_input(args[0].clone()).list().get(index, true))
}

/// SQL indexes are 1-based; Polars list indexes are 0-based. Non-positive or
/// null indexes become null instead of selecting from the end.
/// Validate authored literal bounds before translating runtime expressions.
fn validate_literal_function_arguments(
    name: &str,
    func: &sqlparser::ast::Function,
) -> Result<()> {
    match name {
        "ARRAY_RANGE" => {
            if let Some(step) = function_argument_i64(func, 2) {
                if step == 0 {
                    return Err(ExpressionError::UnsupportedOperation(
                        "ARRAY_RANGE step must not be zero".to_string(),
                    ));
                }
            }
        }
        "ARRAY_REPEAT" => {
            if let Some(count) = function_argument_i64(func, 1) {
                if count < 0 {
                    return Err(ExpressionError::UnsupportedOperation(
                        "ARRAY_REPEAT count must be zero or greater".to_string(),
                    ));
                }
            }
        }
        "ARRAY_INSERT" => {
            if let Some(position) = function_argument_i64(func, 1) {
                if position <= 0 {
                    return Err(ExpressionError::UnsupportedOperation(
                        "ARRAY_INSERT position must be a positive 1-based index".to_string(),
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn null_order_argument(func: &sqlparser::ast::Function, index: usize, name: &str) -> Result<bool> {
    let order = match function_argument_expr(func, index) {
        Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text))) => text.to_ascii_uppercase(),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} argument {} must be 'NULLS FIRST' or 'NULLS LAST'",
                index.saturating_add(1)
            )))
        }
    };
    match order.as_str() {
        "NULLS FIRST" => Ok(false),
        "NULLS LAST" => Ok(true),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "{name} null order must be 'NULLS FIRST' or 'NULLS LAST'"
        ))),
    }
}

fn translate_function_dateadd(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATEADD".to_string(),
            expected: 3,
            actual: func.args.len(),
        });
    }
    let unit = match function_argument_expr(func, 0) {
        Some(sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::SingleQuotedString(text),
        ))
        | Some(sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident { value: text, .. })) => {
            text.to_ascii_lowercase()
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "DATEADD unit must be a string or identifier literal".to_string(),
            ));
        }
    };
    let value_expr = function_argument_expr(func, 2)
        .ok_or_else(|| {
            ExpressionError::UnsupportedOperation("DATEADD value must be an expression".to_string())
        })?;
    if is_static_time_expression(value_expr) {
        let count = function_argument_expr(func, 1)
            .ok_or_else(|| {
                ExpressionError::UnsupportedOperation("DATEADD count must be an expression".to_string())
            })
            .and_then(|expr| translate_inner(expr, now_utc))?
            .cast(DataType::Int64);
        let nanos_per_unit: i64 = match unit.as_str() {
            "day" | "days" | "d" | "week" | "weeks" | "w" | "month" | "months" | "mon" | "m"
            | "quarter" | "quarters" | "year" | "years" | "yr" | "y" => 0,
            "hour" | "hours" | "hr" | "h" => 3_600_000_000_000,
            "minute" | "minutes" | "min" => 60_000_000_000,
            "second" | "seconds" | "sec" | "s" => 1_000_000_000,
            "millisecond" | "milliseconds" | "ms" | "msec" => 1_000_000,
            "microsecond" | "microseconds" | "us" | "usec" => 1_000,
            "nanosecond" | "nanoseconds" => 1,
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "DATEADD unit '{unit}' is not supported"
                )))
            }
        };
        let day = lit(86_400_000_000_000_i64);
        let offset = if matches!(unit.as_str(), "nanosecond" | "nanoseconds") {
            // TIME arithmetic is microsecond-precision; drop sub-microsecond digits.
            (count / lit(1_000_i64)) * lit(1_000_i64)
        } else {
            count * lit(nanos_per_unit)
        };
        let nanos = translate_inner(value_expr, now_utc)?.cast(DataType::Int64) + offset;
        return Ok((((nanos % day.clone()) + day.clone()) % day).cast(DataType::Time));
    }
    let value = translate_inner(value_expr, now_utc)?;
    if matches!(
        unit.as_str(),
        "month" | "months" | "mon" | "m" | "quarter" | "quarters" | "year" | "years" | "yr" | "y"
    ) {
        let count = function_argument_expr(func, 1)
            .ok_or_else(|| {
                ExpressionError::UnsupportedOperation(
                    "DATEADD count must be an expression".to_string(),
                )
            })
            .and_then(|expr| translate_inner(expr, now_utc))?
            .cast(DataType::Int64);
        let (count, suffix) = match unit.as_str() {
            "month" | "months" | "mon" | "m" => (count, "mo"),
            "quarter" | "quarters" => (count * lit(3_i64), "mo"),
            _ => (count, "y"),
        };
        let offset = polars_lazy::dsl::concat_str(
            [count.cast(DataType::String), lit(suffix)],
            "",
            false,
        );
        return Ok(value.dt().offset_by(offset));
    }
    let count = function_argument_expr(func, 1)
        .ok_or_else(|| {
            ExpressionError::UnsupportedOperation("DATEADD count must be an expression".to_string())
        })
        .and_then(|expr| translate_inner(expr, now_utc))?
        .cast(DataType::Int64);
    let (unit_size, time_unit) = match unit.as_str() {
        "day" | "days" | "d" => (86_400_000_000_i64, TimeUnit::Microseconds),
        "week" | "weeks" | "w" => (604_800_000_000_i64, TimeUnit::Microseconds),
        "hour" | "hours" | "hr" | "h" => (3_600_000_000_i64, TimeUnit::Microseconds),
        "minute" | "minutes" | "min" => (60_000_000_i64, TimeUnit::Microseconds),
        "second" | "seconds" | "sec" | "s" => (1_000_000_i64, TimeUnit::Microseconds),
        "millisecond" | "milliseconds" | "ms" | "msec" => (1_000_i64, TimeUnit::Microseconds),
        "microsecond" | "microseconds" | "us" | "usec" => (1, TimeUnit::Microseconds),
        "nanosecond" | "nanoseconds" => (1, TimeUnit::Nanoseconds),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DATEADD unit '{unit}' is not supported (expected day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year)"
            )));
        }
    };
    let duration = lit(unit_size).cast(DataType::Duration(time_unit)) * count;
    Ok(value + duration)
}

/// Count unit boundaries between two temporal values using Euclidean
/// division on nanosecond values, which also supports TIME inputs.
fn boundary_nanos(end: Expr, start: Expr, function: &str, unit_nanos: i64) -> Expr {
    let bucket = |value: Expr| {
        epoch_nanos_expr(value, function).map(
            move |column| {
                let name = column.name().clone();
                let values = column.i64()?.iter().map(|value| value.map(|value| value.div_euclid(unit_nanos))).collect::<Int64Chunked>();
                Ok(values.with_name(name).into_column())
            },
            |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
        )
    };
    bucket(end) - bucket(start)
}

fn translate_function_datediff(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATEDIFF".to_string(),
            expected: 3,
            actual: func.args.len(),
        });
    }
    let unit = match function_argument_expr(func, 0) {
        Some(sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::SingleQuotedString(text),
        ))
        | Some(sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident { value: text, .. })) => {
            text.to_ascii_lowercase()
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "DATEDIFF unit must be a string or identifier literal".to_string(),
            ));
        }
    };
    let start = function_argument_expr(func, 1)
        .ok_or_else(|| {
            ExpressionError::UnsupportedOperation("DATEDIFF start must be an expression".to_string())
        })
        .and_then(|expr| translate_inner(expr, now_utc))?;
    let end = function_argument_expr(func, 2)
        .ok_or_else(|| {
            ExpressionError::UnsupportedOperation("DATEDIFF end must be an expression".to_string())
        })
        .and_then(|expr| translate_inner(expr, now_utc))?;
    let difference = end.clone() - start.clone();
    Ok(match unit.as_str() {
        "day" | "days" | "d" => difference.dt().total_days(false),
        "week" | "weeks" | "w" => {
            let start_week = start.clone().dt().truncate(lit("1w"));
            let end_week = end.clone().dt().truncate(lit("1w"));
            (end_week - start_week).dt().total_days(false) / lit(7_i64)
        }
        "hour" | "hours" | "hr" | "h" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 3_600_000_000_000),
        "minute" | "minutes" | "min" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 60_000_000_000),
        "second" | "seconds" | "sec" | "s" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 1_000_000_000),
        "millisecond" | "milliseconds" | "ms" | "msec" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 1_000_000),
        "microsecond" | "microseconds" | "us" | "usec" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 1_000),
        "nanosecond" | "nanoseconds" => boundary_nanos(end.clone(), start.clone(), "DATEDIFF", 1),
        "month" | "months" | "mon" | "m" => {
            (end.clone().dt().year().cast(DataType::Int64) * lit(12_i64)
                + end.dt().month().cast(DataType::Int64))
                - (start.clone().dt().year().cast(DataType::Int64) * lit(12_i64)
                    + start.dt().month().cast(DataType::Int64))
        }
        "quarter" | "quarters" => {
            (end.clone().dt().year().cast(DataType::Int64) * lit(4_i64)
                + end.dt().quarter().cast(DataType::Int64))
                - (start.clone().dt().year().cast(DataType::Int64) * lit(4_i64)
                    + start.dt().quarter().cast(DataType::Int64))
        }
        "year" | "years" | "yr" | "y" => {
            end.dt().year().cast(DataType::Int64)
                - start.dt().year().cast(DataType::Int64)
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DATEDIFF unit '{unit}' is not supported (expected day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year)"
            )));
        }
    })
}

fn translate_function_mod(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    require_args("MOD", &args, 2)?;
    if function_argument_i64(func, 1) == Some(0) {
        return Err(ExpressionError::UnsupportedOperation(
            "Modulo by zero: MOD divides by the literal 0".to_string(),
        ));
    }
    let divisor = match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            right @ sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(_, _)),
        ))) => {
            reject_literal_zero_divisor(&sqlparser::ast::BinaryOperator::Modulo, right)?;
            args[1].clone()
        }
        _ => checked_sql_divisor(args[1].clone(), "Modulo"),
    };
    Ok(args[0].clone() % divisor)
}

/// `RANGE`/`GENERATE_SERIES` for a computed step. Polars' `int_ranges` errors on a
/// zero step, while DuckDB returns an empty list, so rows are generated directly when
/// the step is not a literal.
fn int_at(series: &polars::prelude::Series, index: usize) -> Option<i64> {
    match series.get(if series.len() == 1 { 0 } else { index }).ok()? {
        polars::prelude::AnyValue::Int64(value) => Some(value),
        _ => None,
    }
}

fn sql_int_ranges_allowing_zero_step(start: Expr, end: Expr, step: Expr, inclusive: bool) -> Expr {
    polars_lazy::dsl::as_struct(vec![
        start.cast(DataType::Int64).alias("start"),
        end.cast(DataType::Int64).alias("end"),
        step.cast(DataType::Int64).alias("step"),
    ])
    .map(
        move |column| {
            let name = column.name().clone();
            let row = column.struct_()?;
            let starts = row.field_by_name("start")?;
            let ends = row.field_by_name("end")?;
            let steps = row.field_by_name("step")?;
            let widths = [starts.len(), ends.len(), steps.len()];
            let rows = widths.iter().copied().filter(|width| *width > 1).max().unwrap_or(1);
            let mut lists: Vec<Option<Series>> = Vec::with_capacity(rows);
            for index in 0..rows {
                let (Some(mut current), Some(stop), Some(step)) =
                    (int_at(&starts, index), int_at(&ends, index), int_at(&steps, index))
                else {
                    lists.push(None);
                    continue;
                };
                if step == 0 {
                    lists.push(Some(Series::new_empty(name.clone(), &DataType::Int64)));
                    continue;
                }
                let mut values = Vec::new();
                loop {
                    let within = if step > 0 {
                        if inclusive { current <= stop } else { current < stop }
                    } else if inclusive {
                        current >= stop
                    } else {
                        current > stop
                    };
                    if !within {
                        break;
                    }
                    values.push(current);
                    match current.checked_add(step) {
                        Some(next) if next != current => current = next,
                        _ => break,
                    }
                }
                lists.push(Some(Series::new(name.clone(), values)));
            }
            Ok(ListChunked::from_iter(lists).with_name(name).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::List(Box::new(DataType::Int64)))),
    )
}

fn is_untyped_empty_array(func: &sqlparser::ast::Function, index: usize) -> bool {
    fn empty(expr: &sqlparser::ast::Expr) -> bool {
        match expr {
            sqlparser::ast::Expr::Array(elements) => elements.elem.is_empty(),
            sqlparser::ast::Expr::Nested(inner) => empty(inner),
            _ => false,
        }
    }
    function_argument_expr(func, index).is_some_and(empty)
}

fn append_element_dtype(inner: &DataType, value: &DataType, function: &str) -> PolarsResult<DataType> {
    if let DataType::List(value_inner) = value {
        return match inner {
            DataType::List(existing_inner) => Ok(DataType::List(Box::new(
                polars_core::utils::try_get_supertype(existing_inner, value_inner)?,
            ))),
            DataType::Null => Ok(value.clone()),
            _ => Err(PolarsError::SchemaMismatch(
                format!("{function} cannot append a list to a scalar-element list; cast the target list to a list of lists")
                    .into(),
            )),
        };
    }
    if inner == &DataType::Null {
        return Ok(value.clone());
    }
    polars_core::utils::try_get_supertype(inner, value)
}

fn sql_list_append(name: &str, list: Expr, value: Expr, prepend: bool) -> Expr {
    use polars_core::utils::arrow::array::ValueSize;
    let function = name.to_string();
    let schema_function = function.clone();
    nullable_list_input(list).map_many(
        move |columns| {
            let lists = columns[0].list()?;
            let values = &columns[1];
            let inner = lists.inner_dtype().clone();
            let element = append_element_dtype(&inner, values.dtype(), &function)?;
            let mut rows = lists.len();
            if values.len() > 1 {
                if rows > 1 && rows != values.len() {
                    return Err(PolarsError::ShapeMismatch(
                        format!("{function} arguments must have matching lengths or be scalar").into(),
                    ));
                }
                rows = values.len();
            }
            if lists.is_empty() || values.is_empty() {
                rows = 0;
            }
            let name = columns[0].name().clone();
            let capacity = lists.get_values_size().max(rows);
            let mut builder = polars_core::chunked_array::builder::get_list_builder(
                &element,
                capacity,
                rows,
                name.clone(),
            );
            let list_scalar = lists.len() == 1;
            let value_scalar = values.len() == 1;
            for index in 0..rows {
                let existing = if list_scalar {
                    lists.get_as_series(0)
                } else {
                    lists.get_as_series(index)
                }
                .map(|series| series.cast(&element))
                .transpose()?
                .unwrap_or_else(|| Series::new_empty(name.clone(), &element));
                let element_value = if value_scalar {
                    values.as_materialized_series().clone()
                } else {
                    let offset = i64::try_from(index)
                        .map_err(|_| PolarsError::ComputeError("list append row is too large".into()))?;
                    values.as_materialized_series().slice(offset, 1)
                }
                .cast(&element)?;
                let (mut combined, tail) = if prepend {
                    (element_value, existing)
                } else {
                    (existing, element_value)
                };
                combined.append(&tail)?;
                builder.append_opt_series(Some(&combined))?;
            }
            Ok(builder.finish().into_column())
        },
        &[value],
        move |_, fields| {
            let list = fields[0].dtype().clone().materialize_unknown(false)?;
            let value = fields[1].dtype().clone().materialize_unknown(false)?;
            let DataType::List(inner) = &list else {
                return Err(PolarsError::SchemaMismatch(
                    format!("{schema_function} requires a list argument").into(),
                ));
            };
            let element = append_element_dtype(inner, &value, &schema_function)?;
            Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(element))))
        },
    )
}

fn is_literal_scalar(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(_) => true,
        sqlparser::ast::Expr::Nested(inner) => is_literal_scalar(inner),
        sqlparser::ast::Expr::Cast { expr, .. } => is_literal_scalar(expr),
        sqlparser::ast::Expr::UnaryOp { expr, .. } => is_literal_scalar(expr),
        _ => false,
    }
}

fn translate_function_pad(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() < 2 || args.len() > 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    // PostgreSQL/DuckDB repeat a multi-character fill and cut it at the width; a NULL
    // fill makes the whole result NULL.
    let fill = if args.len() == 3 {
        if matches!(
            func.args.get(2),
            Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null)
            )))
        ) {
            return Ok(lit(NULL).cast(DataType::String));
        }
        sql_string_literal(func, 2, name)?
    } else {
        " ".to_string()
    };
    // Negative widths give an empty string, as DuckDB does.
    let length = args[1].clone().cast(DataType::Int64).map(
        |column| {
            let name = column.name().clone();
            let widths = column.i64()?.iter().map(|width| width.map(|width| width.max(0)));
            Ok(Int64Chunked::from_iter_options(name, widths).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
    );
    Ok(sql_pad(args[0].clone(), length, fill, name == "LPAD"))
}

fn translate_function_date_part(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATE_PART".to_string(),
            expected: 2,
            actual: func.args.len(),
        });
    }
    let part = match function_argument_expr(func, 0) {
        Some(sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::SingleQuotedString(text),
        ))
        | Some(sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident { value: text, .. })) => {
            text.to_ascii_lowercase()
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "DATE_PART part must be a string or identifier literal".to_string(),
            ));
        }
    };
    let function = match part.as_str() {
        "year" | "yr" | "y" => "YEAR",
        "isoyear" => "ISOYEAR",
        "month" | "mon" => "MONTH",
        "week" | "isoweek" | "weekofyear" | "w" => "WEEK",
        "day" | "dayofmonth" | "d" => "DAY",
        "dow" => "DOW",
        "dayofweek" => "DAYOFWEEK",
        "isodow" | "isoweekday" => "ISODOW",
        "weekday" => "WEEKDAY",
        "doy" | "dayofyear" => "DAYOFYEAR",
        "hour" | "hr" | "h" => "HOUR",
        "minute" | "min" | "m" => "MINUTE",
        "second" | "sec" | "s" => "SECOND",
        "millisecond" | "milliseconds" | "msec" | "ms" => "MILLISECOND",
        "microsecond" | "microseconds" | "usec" | "us" => "MICROSECOND",
        "quarter" => "QUARTER",
        "epoch" => "EPOCH",
        "century" => "CENTURY",
        "decade" => "DECADE",
        "millennium" | "millennia" => "MILLENNIUM",
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DATE_PART part '{part}' is not supported"
            )));
        }
    };
    let value = function_argument_expr(func, 1).ok_or_else(|| {
        ExpressionError::UnsupportedOperation("DATE_PART value must be an expression".to_string())
    })?;
    let value = translate_inner(value, now_utc)?;
    translate_function_date(function, &[value], now_utc, None)
}

fn function_argument_expr(
    func: &sqlparser::ast::Function,
    index: usize,
) -> Option<&sqlparser::ast::Expr> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) =
        func.args.get(index)?
    else {
        return None;
    };
    Some(expr)
}

fn function_argument_i64(func: &sqlparser::ast::Function, index: usize) -> Option<i64> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) =
        func.args.get(index)?
    else {
        return None;
    };
    crate::adapters::literal_signed_i64(expr)
}

fn positive_one_based_index(index: Expr) -> Expr {
    let index = index.cast(DataType::Int64);
    when(index.clone().gt(0))
        .then(index - lit(1_i64))
        .otherwise(lit(NULL))
}

/// SQL split-part helpers: dynamic one-based indices, with invalid positions yielding NULL.
fn translate_function_split_part(
    _func: &sqlparser::ast::Function,
    args: &[Expr],
    name: &str,
    regex: bool,
) -> Result<Expr> {
    require_args(name, args, 3)?;
    let index = args[2].clone().cast(DataType::Int64);
    if regex {
        let text = string_pattern_input(args[0].clone());
        let delimiter = string_pattern_input(args[1].clone());
        let parts = text.str().split_regex(delimiter, true);
        let length = parts.clone().list().len().cast(DataType::Int64);
        let position = when(index.clone().gt(0))
            .then(index.clone() - lit(1_i64))
            .when(index.clone().lt(0).and(index.clone().gt_eq(-length.clone())))
            .then(length + index)
            .otherwise(lit(NULL));
        Ok(parts.list().get(position, true))
    } else {
        Ok(sql_split_part(args[0].clone(), args[1].clone(), index))
    }
}

/// SQL `ROW_NUMBER()` with optional partitions and one ordering key.
fn translate_function_row_number(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, "ROW_NUMBER")?;
    let partition_by: Vec<Expr> = spec
        .partition_by
        .iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect::<Result<_>>()?;
    if !spec.order_by.is_empty() {
        let (operand, descending) = composite_rank_key(&spec.order_by, now_utc)?;
        let numbered = operand
            .rank(
                RankOptions {
                    method: RankMethod::Ordinal,
                    descending,
                },
                None,
            )
            .cast(DataType::Int64);
        if partition_by.is_empty() {
            return Ok(numbered);
        }
        return numbered.over(partition_by).map_err(|error| {
            ExpressionError::EvaluationError(format!("ROW_NUMBER window failed: {error}"))
        });
    }
    let row_number = polars_lazy::dsl::int_range(
        lit(1_i64),
        len().cast(DataType::Int64) + lit(1_i64),
        1,
        DataType::Int64,
    );
    if partition_by.is_empty() {
        return Ok(row_number);
    }
    row_number.over(partition_by).map_err(|error| {
        ExpressionError::EvaluationError(format!("ROW_NUMBER window failed: {error}"))
    })
}

/// Evaluate row-wise window helpers in stable key order, mapping back to input rows.
fn apply_row_ordered_window(
    expr: Expr,
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    if name.starts_with("CUM_") && spec.window_frame.is_some() {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "row-wise windows do not take an explicit frame",
        }));
    }
    let partition_by = spec.partition_by.iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect::<Result<Vec<_>>>()?;
    let order_by = if spec.order_by.len() > 1 {
        // One sort direction applies to every key here, so order by the struct of
        // per-key dense ranks, each already in its own direction.
        let (key, _) = composite_rank_key(&spec.order_by, now_utc)?;
        Some((vec![key], polars::prelude::SortOptions { maintain_order: true, ..Default::default() }))
    } else {
        spec.order_by.first().map(|order| -> Result<_> {
        let operand = translate_inner(&order.expr, now_utc)?;
        let operand = if expression_is_constant(&order.expr) {
            polars_lazy::dsl::repeat(
                operand.map(Ok, |_, field| materialized_output_field(field)), len(),
            )
        } else {
            operand
        };
        Ok((vec![operand], polars::prelude::SortOptions {
            descending: !order.asc.unwrap_or(true),
            nulls_last: order.nulls_first != Some(true),
            maintain_order: true,
            ..Default::default()
        }))
        }).transpose()?
    };
    if partition_by.is_empty() && order_by.is_none() {
        return Ok(expr);
    }
    expr.over_with_options(
        (!partition_by.is_empty()).then_some(partition_by), order_by, Default::default(),
    ).map_err(|error| {
        ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
    })
}

/// The first N % buckets tiles contain one extra row; empty trailing tiles
/// are omitted when there are more buckets than rows.
fn translate_function_ntile(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 1 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "NTILE".to_string(), expected: 1, actual: func.args.len(),
        });
    }
    let buckets = function_argument_i64(func, 0).filter(|value| *value > 0)
        .ok_or_else(|| ExpressionError::UnsupportedOperation(
            "NTILE bucket count must be a positive literal integer".to_string(),
        ))?;
    let rows = len().cast(DataType::Int64);
    let position = polars_lazy::dsl::int_range(lit(0_i64), rows.clone(), 1, DataType::Int64);
    let small_size = rows.clone() / lit(buckets);
    let large_count = rows % lit(buckets);
    let large_size = small_size.clone() + lit(1_i64);
    let cutoff = large_count.clone() * large_size.clone();
    let bucket = when(position.clone().lt(cutoff.clone()))
        .then(position.clone() / large_size + lit(1_i64))
        // The unused tail must not divide by zero when buckets > rows.
        .otherwise((position - cutoff) / small_size.clip_min(lit(1_i64)) + large_count + lit(1_i64))
        .cast(DataType::Int64);
    apply_row_ordered_window(bucket, func, "NTILE", now_utc)
}

/// SQL cumulative window helpers with optional partitions and one ordering key.
fn translate_function_cumulative(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    require_args(name, &args, 1)?;
    let operand = if first_argument_is_constant_expression(func) {
        polars_lazy::dsl::repeat(
            args[0].clone().map(Ok, |_, field| materialized_output_field(field)),
            len(),
        )
    } else {
        args[0].clone()
    };
    let expr = match name {
        "CUM_SUM" => narrow_sum_result(widen_integer_sum(operand).cum_sum(false)),
        "CUM_MIN" => operand.cum_min(false),
        "CUM_MAX" => operand.cum_max(false),
        "CUM_COUNT" => operand.cum_count(false).cast(DataType::Int64),
        _ => return Err(ExpressionError::UnknownFunction(name.to_string())),
    };
    apply_row_ordered_window(expr, func, name, now_utc)
}

/// SQL `LAG`/`LEAD` with optional partitions and one ordering key.
/// The non-negative literal offset selects rows in window order, not output order.
fn translate_function_lag_lead(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.is_empty() || args.len() > 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 3,
            actual: args.len(),
        });
    }
    let offset = match func.args.get(1) {
        None => 1,
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)),
        ))) => text
            .parse::<i64>()
            .ok()
            .filter(|offset| *offset >= 0)
            .ok_or_else(|| {
                ExpressionError::UnsupportedOperation(format!(
                    "{name} offset must be a literal non-negative integer"
                ))
            })?,
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(_)))
            if func.null_treatment != Some(sqlparser::ast::NullTreatment::IgnoreNulls)
                && !first_argument_is_constant_expression(func) =>
        {
            // A per-row offset: read the window-ordered value at position -/+ offset.
            // A NULL offset reads NULL; a target outside the partition, the default.
            let rows = len().cast(DataType::Int64);
            let position = polars_lazy::dsl::int_range(lit(0_i64), rows.clone(), 1, DataType::Int64);
            let offset = args[1].clone().strict_cast(DataType::Int64);
            let target = if name == "LEAD" { position + offset.clone() } else { position - offset.clone() };
            let fallback = args.get(2).cloned().unwrap_or_else(|| lit(NULL));
            let expr = when(offset.is_null())
                .then(lit(NULL))
                .when(target.clone().gt_eq(lit(0_i64)).and(target.clone().lt(rows)))
                .then(args[0].clone().implode(true).list().get(target, true))
                .otherwise(fallback);
            return apply_row_ordered_window(expr, func, name, now_utc);
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} offset must be a literal non-negative integer"
            )));
        }
    };
    if func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls) {
        return lag_lead_ignoring_nulls(func, name, offset, &args, now_utc);
    }
    let shift = if name == "LEAD" { -offset } else { offset };
    let constant = first_argument_is_constant_expression(func);
    let row_default = func.args.get(2).is_some_and(|arg| !function_arg_is_constant(arg));
    let expr = if constant || row_default {
        let rows = len().cast(DataType::Int64);
        let position = polars_lazy::dsl::int_range(lit(0_i64), rows.clone(), 1, DataType::Int64);
        let in_range = if name == "LEAD" {
            position.lt(rows - lit(offset))
        } else {
            position.gt_eq(lit(offset))
        };
        let value = if constant {
            args[0].clone().map(Ok, |_, field| materialized_output_field(field))
        } else {
            args[0].clone().shift(lit(shift))
        };
        let fallback = args.get(2).cloned().unwrap_or_else(|| lit(NULL));
        when(in_range).then(value).otherwise(fallback)
    } else if args.len() == 3 {
        args[0]
            .clone()
            .shift_and_fill(lit(shift), args[2].clone())
    } else {
        args[0].clone().shift(lit(shift))
    };
    apply_row_ordered_window(expr, func, name, now_utc)
}

/// SQL `FIRST_VALUE`/`LAST_VALUE` over an empty, partition-only, or
/// `FIRST_VALUE` window with one ORDER BY expression.
fn translate_function_edge_value(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    // FIRST_VALUE reads the same row from any frame that starts at the partition
    // start; LAST_VALUE with an ORDER BY needs the frame to reach the partition
    // end, because the default frame stops at the current row's peers.
    let whole_partition = spec.window_frame.as_ref().is_some_and(frame_is_whole_partition);
    let frame_supported = match &spec.window_frame {
        None => name == "FIRST_VALUE" || spec.order_by.is_empty(),
        Some(frame) => {
            whole_partition
                || (name == "FIRST_VALUE"
                    && matches!(frame.start_bound, sqlparser::ast::WindowFrameBound::Preceding(None)))
        }
    };
    if !frame_supported {
        if matches!(name, "LAST_VALUE" | "FIRST_VALUE") {
            // Frames ending at the current row, or finite ROWS bounds: the last row of the current row's
            // peers, which the running-window path computes.
            if let Some(value) = translate_running_aggregate(func, name, now_utc)? {
                return Ok(value);
            }
        }
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "FIRST_VALUE needs a frame starting at UNBOUNDED PRECEDING",
        }));
    }
    let partition_by = spec
        .partition_by
        .iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect::<Result<Vec<_>>>()?;
    let args = translate_function_extract_args(func, now_utc)?;
    require_args(name, &args, 1)?;
    // IGNORE NULLS skips NULL values. Only frames that are the whole partition
    // give every row the same answer; growing frames are not implemented.
    let ignore_nulls = func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls);
    if ignore_nulls && !spec.order_by.is_empty() && !whole_partition {
        // A growing frame: the running-window path skips NULLs row by row.
        if let Some(value) = translate_running_aggregate(func, name, now_utc)? {
            return Ok(value);
        }
    }
    let edge = |values: Expr| {
        let values = if ignore_nulls { values.drop_nulls() } else { values };
        if name == "FIRST_VALUE" { values.first() } else { values.last() }
    };
    let value = if spec.order_by.is_empty() {
        edge(args[0].clone())
    } else {
        let order = &spec.order_by[0];
        if first_argument_is_constant_expression(func) && spec.order_by.len() == 1 && !ignore_nulls {
            if let Some(value) = constant_ordered_first_value(func, &args[0], &partition_by, now_utc)? {
                return Ok(value);
            }
            let order_expr = translate_inner(&order.expr, now_utc)?;
            // Identical values need no sorting; keep the ordering expression
            // evaluated through an opaque struct map so dependencies/errors remain.
            polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("value"),
                order_expr.count().alias("order_count"),
            ])
            .map(Ok, |_, field| materialized_output_field(field))
            .struct_()
            .field_by_name("value")
        } else {
            let keys = spec
                .order_by
                .iter()
                .map(|order| translate_inner(&order.expr, now_utc))
                .collect::<Result<Vec<_>>>()?;
            let descending: Vec<bool> =
                spec.order_by.iter().map(|order| !order.asc.unwrap_or(true)).collect();
            let nulls_last: Vec<bool> = spec
                .order_by
                .iter()
                .map(|order| order.nulls_first != Some(true))
                .collect();
            let options = SortMultipleOptions::default()
                .with_order_descending_multi(descending)
                .with_nulls_last_multi(nulls_last)
                .with_maintain_order(true);
            let sorted = args[0].clone().sort_by(keys, options);
            edge(sorted)
        }
    };
    let partition_by = if partition_by.is_empty() {
        vec![lit(1_i64)]
    } else {
        partition_by
    };
    value.over(partition_by).map_err(|error| {
        ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
    })
}

/// Identical row-independent values need neither sorting nor window groups.
fn constant_ordered_first_value(
    func: &sqlparser::ast::Function,
    value: &Expr,
    partition_by: &[Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<Expr>> {
    let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(operand))) = func.args.first() else {
        return Ok(None);
    };
    if crate::engine::statement_translator::expr_contains_aggregate(operand) {
        return Ok(None);
    }
    let spec = window_spec(func, "FIRST_VALUE")?;
    let Some(order) = spec.order_by.first() else { return Ok(None); };
    if crate::engine::statement_translator::expr_contains_aggregate(&order.expr) {
        return Ok(None);
    }
    let mut dependencies = Vec::with_capacity(2 + partition_by.len());
    // A scalar-backed NULL column anchors the input height without a row-sized buffer.
    dependencies.push(polars_lazy::dsl::repeat(lit(NULL), len()));
    dependencies.push(translate_inner(&order.expr, now_utc)?);
    dependencies.extend_from_slice(partition_by);
    Ok(Some(value.clone().map_many(
        |columns| Ok(columns[0].new_from_index(0, columns[1].len())),
        &dependencies,
        |_, fields| materialized_output_field(&fields[0]),
    )))
}

/// `LAG/LEAD(v, k, default) IGNORE NULLS`: the k-th non-NULL value before
/// (after) the current row in window order, looked up by position in the
/// partition's list of non-NULL values; the default fills only rows whose
/// target is out of range (skipped NULLs never land there).
fn lag_lead_ignoring_nulls(
    func: &sqlparser::ast::Function,
    name: &str,
    offset: i64,
    args: &[Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    let value = args[0].clone();
    if offset == 0 {
        // Offset zero names the current row itself, NULL or not.
        return Ok(value);
    }
    let ordered = !spec.order_by.is_empty();
    let (keys, sort) = if ordered { running_sort(spec, now_utc)? } else { (Vec::new(), SortMultipleOptions::default()) };
    let sorted = |expr: Expr| if ordered { expr.sort_by(keys.clone(), sort.clone()) } else { expr };
    let present = sorted(value.clone()).is_not_null().cast(DataType::Int64);
    let through_row = present.clone().cum_sum(false);
    // 0-based position of the target among the non-NULL values.
    let target = if name == "LEAD" {
        through_row + lit(offset) - lit(1_i64)
    } else {
        through_row - present - lit(offset)
    };
    let picked = when(target.clone().gt_eq(lit(0_i64)))
        .then(sorted(value).drop_nulls().implode(true).list().get(target, true))
        .otherwise(lit(NULL));
    let picked = if ordered {
        let positions = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64)
            .sort_by(keys, sort)
            .arg_sort(false, false);
        picked.gather(positions, false)
    } else {
        picked
    };
    let partition_by = spec.partition_by.iter().map(|expr| translate_partition_key(expr, now_utc)).collect::<Result<Vec<_>>>()?;
    let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
    let picked = picked.over(partition_by).map_err(|error| {
        ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
    })?;
    Ok(match args.get(2) {
        Some(default) => picked.fill_null(default.clone()),
        None => picked,
    })
}

/// `NTH_VALUE(v, n) IGNORE NULLS`: the n-th non-NULL value in window order. A
/// whole-partition frame (or no ORDER BY) gives every row the same value; the
/// default or `ROWS ... CURRENT ROW` frame gives it once the frame has seen n
/// non-NULL values (with the default frame, tied rows share their last peer's).
fn nth_value_ignoring_nulls(func: &sqlparser::ast::Function, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    let name = "NTH_VALUE";
    let spec = window_spec(func, name)?;
    let args = translate_function_extract_args(func, now_utc)?;
    require_args(name, &args, 2)?;
    let index = nth_value_index(func)?;
    let whole = spec.order_by.is_empty() || spec.window_frame.as_ref().is_some_and(frame_is_whole_partition);
    let partition_by = spec.partition_by.iter().map(|expr| translate_partition_key(expr, now_utc)).collect::<Result<Vec<_>>>()?;
    let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
    if whole {
        let ordered = if spec.order_by.is_empty() {
            args[0].clone()
        } else {
            let (keys, sort) = running_sort(spec, now_utc)?;
            args[0].clone().sort_by(keys, sort)
        };
        return ordered
            .drop_nulls()
            .implode(true)
            .list()
            .get(lit(index - 1), true)
            .over(partition_by)
            .map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")));
    }
    translate_running_aggregate(func, name, now_utc)?.ok_or_else(|| {
        unsupported_feature(UnsupportedFeature { function_name: name, detail: "IGNORE NULLS needs a window ORDER BY or no frame" })
    })
}

/// The literal positive `n` of `NTH_VALUE(expr, n)`.
fn nth_value_index(func: &sqlparser::ast::Function) -> Result<i64> {
    match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)),
        ))) => text.parse::<i64>().ok().filter(|index| *index > 0),
        _ => None,
    }
    .ok_or_else(|| {
        ExpressionError::UnsupportedOperation(
            "NTH_VALUE index must be a literal positive integer".to_string(),
        )
    })
}

/// SQL `NTH_VALUE(expr, n)` over an empty or partition-only window.
fn translate_function_nth_value(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls) {
        return nth_value_ignoring_nulls(func, now_utc);
    }
    if !window_spec(func, "NTH_VALUE")?.order_by.is_empty() {
        if let Some(value) = translate_running_aggregate(func, "NTH_VALUE", now_utc)? {
            return Ok(value);
        }
    }
    let partition_by = window_partition_by(func, "NTH_VALUE", now_utc)?;
    let args = translate_function_extract_args(func, now_utc)?;
    require_args("NTH_VALUE", &args, 2)?;
    let index = nth_value_index(func)?;
    let constant = first_argument_is_constant_expression(func);
    if constant {
        if let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(value))) = func.args.first() {
            if !crate::engine::statement_translator::expr_contains_aggregate(value) {
                let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
                let rows = len().cast(DataType::Int64).over(partition_by).map_err(|error| {
                    ExpressionError::EvaluationError(format!("NTH_VALUE window failed: {error}"))
                })?;
                // Keep fallible constant evaluation outside groups, including when there are none.
                return Ok(when(rows.gt_eq(lit(index)))
                    .then(args[0].clone().map(Ok, |_, field| materialized_output_field(field)))
                    .otherwise(lit(NULL)));
            }
        }
    }
    let nth = if constant {
        when(len().cast(DataType::Int64).gt_eq(lit(index)))
            .then(args[0].clone().map(Ok, |_, field| materialized_output_field(field)))
            .otherwise(lit(NULL))
    } else {
        args[0].clone().implode(true).list().get(lit(index - 1), true)
    };
    let partition_by = if partition_by.is_empty() {
        vec![lit(1_i64)]
    } else {
        partition_by
    };
    nth.over(partition_by).map_err(|error| {
        ExpressionError::EvaluationError(format!("NTH_VALUE window failed: {error}"))
    })
}

/// Sort an aggregate operand by its ORDER BY expressions.
fn sort_by_order_by(
    expr: Expr,
    order_by: &[sqlparser::ast::OrderByExpr],
    now_utc: Option<&DateTimeUtc>,
    filter: Option<&Expr>,
) -> Result<Expr> {
    if order_by.is_empty() {
        return Ok(expr);
    }
    let by = order_by
        .iter()
        .map(|order| {
            let operand = translate_inner(&order.expr, now_utc)?;
            // Broadcast against the value column, not a grouped repeat(len()), so
            // every sort key retains the same row/group layout. Keep this opaque
            // to prevent projection pushdown from discarding the length anchor.
            Ok(if expression_is_constant(&order.expr) {
                polars_lazy::dsl::as_struct(vec![
                    expr.clone().alias("value"), operand.alias("order_key"),
                ])
                .map(Ok, |_, field| materialized_output_field(field))
                .struct_()
                .field_by_name("order_key")
            } else {
                operand
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let by = if let Some(condition) = filter {
        // The value column is already filtered; sort keys carry one row per input row,
        // so they need the same row filter to stay the same length.
        by.into_iter()
            .map(|key| key.filter(condition.clone()))
            .collect()
    } else {
        by
    };
    let mut options = polars::prelude::SortMultipleOptions::default();
    options.descending = order_by
        .iter()
        .map(|order| !order.asc.unwrap_or(true))
        .collect();
    options.nulls_last = order_by
        .iter()
        .map(|order| {
            order.nulls_first != Some(true)
        })
        .collect();
    Ok(expr.sort_by(by, options))
}

/// Translate sqlparser's special `ARRAY_AGG` expression (it is not a normal
/// Function node because of the optional WITHIN GROUP/ORDER BY syntax).
fn translate_array_agg(
    array_agg: &sqlparser::ast::ArrayAgg,
    filter: Option<&sqlparser::ast::Expr>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let condition = filter
        .map(|condition| translate_inner(condition, now_utc))
        .transpose()?;
    let mut operand = translate_inner(&array_agg.expr, now_utc)?;
    if let Some(condition) = &condition {
        // FILTER drops rows; for an aggregate that keeps NULL elements, the generic
        // `CASE WHEN cond THEN arg END` rewrite would keep the filtered rows as NULLs.
        operand = operand.filter(condition.clone());
    }
    let limit = if let Some(limit) = &array_agg.limit {
        let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = limit.as_ref()
        else {
            return Err(ExpressionError::UnsupportedOperation(
                "ARRAY_AGG LIMIT must be a literal integer".to_string(),
            ));
        };
        let take = text.parse::<i64>().map_err(|_| {
            ExpressionError::UnsupportedOperation(
                "ARRAY_AGG LIMIT must be a literal integer".to_string(),
            )
        })?;
        if take < 0 {
            return Err(ExpressionError::UnsupportedOperation(
                "ARRAY_AGG LIMIT must not be negative".to_string(),
            ));
        }
        Some(take)
    } else {
        None
    };
    let order_by = array_agg.order_by.as_deref().unwrap_or(&[]);
    let list = if condition.is_none() && expression_is_constant(&array_agg.expr) {
        let count = if array_agg.distinct {
            len().clip_max(lit(polars::prelude::IdxSize::from(1_u8)))
        } else {
            len()
        };
        let count = if let Some(limit) = limit {
            let limit = polars::prelude::IdxSize::try_from(limit)
                .unwrap_or(polars::prelude::IdxSize::MAX);
            count.clip_max(lit(limit))
        } else {
            count
        };
        let repeated = operand
            .map(Ok, |_, field| materialized_output_field(field))
            .repeat_by(count);
        if order_by.is_empty() {
            repeated
        } else {
            // Identical elements need no sorting, but ordering expressions must
            // still bind/evaluate. The opaque identity map prevents field pruning.
            let mut fields = Vec::with_capacity(order_by.len() + 1);
            fields.push(repeated.alias("values"));
            for (index, order) in order_by.iter().enumerate() {
                fields.push(
                    translate_inner(&order.expr, now_utc)?
                        .count()
                        .alias(format!("order_{index}")),
                );
            }
            polars_lazy::dsl::as_struct(fields)
                .map(Ok, |_, field| materialized_output_field(field))
                .struct_()
                .field_by_name("values")
        }
    } else {
        let operand = sort_by_order_by(operand, order_by, now_utc, condition.as_ref())?;
        // ARRAY_AGG keeps NULL elements; DISTINCT removes duplicate nulls only.
        let operand = if !array_agg.distinct {
            operand
        } else if order_by.is_empty() {
            operand.unique()
        } else {
            operand.unique_stable()
        };
        let list = operand.implode(true);
        if let Some(limit) = limit {
            list.list().head(lit(limit))
        } else {
            list
        }
    };
    // A group with no rows (or no row passing FILTER) gives NULL, not an empty list.
    let empty = match &condition {
        Some(condition) => condition.clone().cast(DataType::Int64).sum().eq(0),
        None => len().eq(0),
    };
    Ok(when(empty).then(lit(NULL)).otherwise(list))
}

/// Extract STRING_AGG's literal separator; `None` means a literal NULL.
fn string_agg_separator(func: &sqlparser::ast::Function) -> Result<Option<String>> {
    match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)),
        ))) => Ok(Some(text.clone())),
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null),
        ))) => Ok(None),
        _ => Err(ExpressionError::UnsupportedOperation(
            "STRING_AGG separator must be a string literal".to_string(),
        )),
    }
}

/// Keep values aligned with ordering keys until sorting is complete.
fn string_aggregate_operand(
    func: &sqlparser::ast::Function,
    operand: Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let operand = sort_by_order_by(operand, &func.order_by, now_utc, None)?;
    Ok(if !func.distinct {
        operand
    } else if func.order_by.is_empty() {
        operand.drop_nulls().unique()
    } else {
        operand.drop_nulls().unique_stable()
    })
}

/// A NULL separator still binds/evaluates values and ordering keys, without sorting or joining them.
fn null_string_aggregate(
    func: &sqlparser::ast::Function,
    value: &Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    // Keep fallible value casts opaque to aggregate-count optimization.
    let value = string_pattern_input(value.clone().cast(DataType::String));
    let mut fields = if first_argument_is_constant_expression(func) {
        vec![value.alias("value"), len().alias("rows")]
    } else {
        vec![value.count().alias("value")]
    };
    for (index, order) in func.order_by.iter().enumerate() {
        fields.push(translate_inner(&order.expr, now_utc)?
            .map(Ok, |_, field| materialized_output_field(field))
            .count().alias(format!("order_{index}")));
    }
    Ok(polars_lazy::dsl::as_struct(fields).map(
        |column| Ok(Column::full_null("literal".into(), column.len(), &DataType::String)),
        |_, _| Ok(Field::new("literal".into(), DataType::String)),
    ))
}

/// NULL window results are elementwise, so validation also runs when there are no groups.
fn null_string_window(
    func: &sqlparser::ast::Function,
    value: &Expr,
    partition_by: &[Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let mut fields = Vec::with_capacity(1 + func.order_by.len() + partition_by.len());
    fields.push(value.clone().cast(DataType::String).alias("value"));
    for (index, order) in func.order_by.iter().enumerate() {
        fields.push(translate_inner(&order.expr, now_utc)?.alias(format!("order_{index}")));
    }
    for (index, partition) in partition_by.iter().enumerate() {
        fields.push(partition.clone().alias(format!("partition_{index}")));
    }
    Ok(polars_lazy::dsl::as_struct(fields).map(
        |column| Ok(Column::full_null("literal".into(), column.len(), &DataType::String)),
        |_, _| Ok(Field::new("literal".into(), DataType::String)),
    ))
}

/// Join a scalar once per input row without materializing repeated input strings.
fn constant_string_aggregate(
    func: &sqlparser::ast::Function,
    value: &Expr,
    separator: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<Expr>> {
    if !first_argument_is_constant_expression(func) {
        return Ok(None);
    }
    let mut fields = vec![
        value.clone().alias("value"),
        len().cast(DataType::UInt64).alias("rows"),
    ];
    // Ordering identical values cannot change the result. Still bind/evaluate
    // ORDER BY expressions so invalid references and runtime errors are not hidden.
    for (index, order) in func.order_by.iter().enumerate() {
        fields.push(
            translate_inner(&order.expr, now_utc)?
                .count()
                .alias(format!("order_{index}")),
        );
    }
    let separator = separator.to_owned();
    let distinct = func.distinct;
    Ok(Some(polars_lazy::dsl::as_struct(fields).map(
        move |column| {
            let record = column.struct_()?;
            let values = record.field_by_name("value")?;
            if values.dtype() == &DataType::Null {
                return Ok(
                    StringChunked::full_null(column.name().clone(), column.len()).into_column()
                );
            }
            let counts = record.field_by_name("rows")?;
            let joined: StringChunked = values
                .str()?
                .iter()
                .zip(counts.u64()?.iter())
                .map(|(value, count)| {
                    let (Some(value), Some(count)) = (value, count) else {
                        return Ok(None);
                    };
                    if count == 0 {
                        return Ok(None);
                    }
                    let count = if distinct { 1 } else { count };
                    let capacity_error = || {
                        PolarsError::ComputeError(
                            "string aggregate result exceeds maximum string capacity".into(),
                        )
                    };
                    let count = usize::try_from(count).map_err(|_| capacity_error())?;
                    let capacity = value
                        .len()
                        .checked_mul(count)
                        .and_then(|bytes| {
                            separator.len().checked_mul(count - 1)
                                .and_then(|separators| bytes.checked_add(separators))
                        })
                        .filter(|bytes| isize::try_from(*bytes).is_ok() && u32::try_from(*bytes).is_ok())
                        .ok_or_else(capacity_error)?;
                    let mut result = String::new();
                    result.try_reserve_exact(capacity).map_err(|_| {
                        PolarsError::ComputeError("cannot allocate string aggregate result".into())
                    })?;
                    if capacity != 0 {
                        result.push_str(value);
                        for _ in 1..count {
                            result.push_str(&separator);
                            result.push_str(value);
                        }
                    }
                    Ok(Some(result))
                })
                .collect::<polars::prelude::PolarsResult<StringChunked>>()?;
            Ok(joined.into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    )))
}

/// `SUM/COUNT/MIN/MAX/AVG(x) OVER (PARTITION BY p ORDER BY k)`: a running
/// aggregate over the rows up to the current one. SQL's default frame (RANGE
/// UNBOUNDED PRECEDING to CURRENT ROW) includes the current row's peers, rows
/// with the same `k`, so peers share a value; `ROWS BETWEEN UNBOUNDED
/// PRECEDING AND CURRENT ROW` stops at the row itself. Other frames are refused.
/// `None` when the window has no ORDER BY.
fn translate_running_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<Expr>> {
    let spec = window_spec(func, name)?;
    if spec.order_by.is_empty() {
        return Ok(None);
    }
    if name == "NTH_VALUE" && spec.window_frame.as_ref().is_some_and(frame_is_whole_partition) {
        // Every row's frame is the whole partition: the n-th row in sort order.
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 2)?;
        let index = nth_value_index(func)?;
        let (keys, sort) = running_sort(spec, now_utc)?;
        let nth = args[0].clone().sort_by(keys, sort).implode(true).list().get(lit(index - 1), true);
        let partition_by = spec.partition_by.iter().map(|expr| translate_partition_key(expr, now_utc)).collect::<Result<Vec<_>>>()?;
        let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
        return nth.over(partition_by).map(Some).map_err(|error| {
            ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
        });
    }
    if spec.window_frame.as_ref().is_some_and(frame_is_whole_partition) {
        // The frame is the whole partition, so the ordering cannot change the value.
        let mut whole = func.clone();
        if let Some(sqlparser::ast::WindowType::WindowSpec(spec)) = &mut whole.over {
            spec.order_by.clear();
            spec.window_frame = None;
        }
        return translate_function_window_aggregate(&whole, name, now_utc).map(Some);
    }
    let refuse = |detail: &'static str| {
        Err(unsupported_feature(UnsupportedFeature { function_name: name, detail }))
    };
    let spread = matches!(
        name,
        "STDDEV" | "STDDEV_SAMP" | "STDDEV_POP" | "VARIANCE" | "VAR_SAMP" | "VAR_POP"
    );
    if !spread && !matches!(name, "SUM" | "COUNT" | "COUNT_STAR" | "COUNT_IF" | "MIN" | "MAX" | "AVG" | "LAST_VALUE" | "NTH_VALUE" | "FIRST_VALUE") {
        return refuse("window ORDER BY is supported for SUM, COUNT, COUNT_STAR, COUNT_IF, MIN, MAX, AVG, STDDEV, and VARIANCE");
    }
    if func.distinct && matches!(name, "MIN" | "MAX") {
        // DISTINCT cannot change a minimum or maximum.
        let mut plain = func.clone();
        plain.distinct = false;
        return translate_running_aggregate(&plain, name, now_utc);
    }
    if func.distinct {
        return refuse(
            "DISTINCT window aggregates with an ORDER BY are not supported reliably; remove DISTINCT or use a grouped aggregate",
        );
    }
    // A ROWS frame runs from `preceding` rows before the current one (None: the
    // partition start) to `following` rows after it (None: the partition end;
    // Some(0): the current row). The default and RANGE frames end at the current
    // row's last peer instead.
    let unsupported = "supported window frames are ROWS BETWEEN {UNBOUNDED | n} PRECEDING or CURRENT ROW AND {CURRENT ROW | n | UNBOUNDED} FOLLOWING, and RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW";
    let mut offset_frame: Option<(Option<i64>, Option<i64>)> = None;
    let mut groups_frame: Option<(Option<i64>, Option<i64>)> = None;
    // RANGE frames with value offsets: (start, end) relative to the row's key; None is unbounded.
    let mut range_frame: Option<(Option<f64>, Option<f64>)> = None;
    // Whether the RANGE offsets are INTERVALs, measured in microseconds of a timestamp key.
    let mut range_on_time = false;
    let (peers_share, preceding, following) = match &spec.window_frame {
        None => (true, None, Some(0)),
        Some(frame) => match frame.units {
            sqlparser::ast::WindowFrameUnits::Groups => {
                if !spread && !matches!(name, "SUM" | "COUNT" | "COUNT_STAR" | "COUNT_IF" | "AVG") {
                    return refuse("GROUPS frames support SUM, COUNT, COUNT_STAR, COUNT_IF, AVG, STDDEV, and VARIANCE");
                }
                let signed = |count: &sqlparser::ast::Expr, sign: i64| -> Result<i64> {
                    Ok(i64::try_from(frame_row_count(count, name)?).unwrap_or(i64::MAX).saturating_mul(sign))
                };
                let start = match &frame.start_bound {
                    sqlparser::ast::WindowFrameBound::Preceding(None) => None,
                    sqlparser::ast::WindowFrameBound::Preceding(Some(count)) => Some(signed(count, -1)?),
                    sqlparser::ast::WindowFrameBound::CurrentRow => Some(0),
                    sqlparser::ast::WindowFrameBound::Following(Some(count)) => Some(signed(count, 1)?),
                    sqlparser::ast::WindowFrameBound::Following(None) => return refuse(unsupported),
                };
                let end = match &frame.end_bound {
                    None | Some(sqlparser::ast::WindowFrameBound::CurrentRow) => Some(0),
                    Some(sqlparser::ast::WindowFrameBound::Following(None)) => None,
                    Some(sqlparser::ast::WindowFrameBound::Following(Some(count))) => Some(signed(count, 1)?),
                    Some(sqlparser::ast::WindowFrameBound::Preceding(Some(count))) => Some(signed(count, -1)?),
                    Some(sqlparser::ast::WindowFrameBound::Preceding(None)) => return refuse(unsupported),
                };
                groups_frame = Some((start, end));
                (false, None, Some(0))
            }
            sqlparser::ast::WindowFrameUnits::Range => {
                let ends_current = matches!(
                    frame.end_bound,
                    None | Some(sqlparser::ast::WindowFrameBound::CurrentRow)
                );
                if matches!(frame.start_bound, sqlparser::ast::WindowFrameBound::Preceding(None)) && ends_current {
                    (true, None, Some(0))
                } else {
                    let summing = matches!(name, "SUM" | "COUNT" | "COUNT_STAR" | "COUNT_IF" | "AVG" | "MIN" | "MAX" | "FIRST_VALUE" | "LAST_VALUE" | "NTH_VALUE")
                        || matches!(name, "STDDEV" | "STDDEV_SAMP" | "STDDEV_POP" | "VARIANCE" | "VAR_SAMP" | "VAR_POP");
                    if !summing {
                        return refuse("RANGE frames with offsets support SUM, COUNT, AVG, MIN, MAX, STDDEV, VARIANCE, FIRST_VALUE, LAST_VALUE, and NTH_VALUE");
                    }
                    if spec.order_by.len() != 1 {
                        return refuse("RANGE frames with offsets need exactly one ORDER BY key");
                    }
                    let start = match &frame.start_bound {
                        sqlparser::ast::WindowFrameBound::Preceding(None) => None,
                        sqlparser::ast::WindowFrameBound::Preceding(Some(offset)) => Some(-range_offset(offset)?),
                        sqlparser::ast::WindowFrameBound::CurrentRow => Some(0.0),
                        sqlparser::ast::WindowFrameBound::Following(Some(offset)) => Some(range_offset(offset)?),
                        sqlparser::ast::WindowFrameBound::Following(None) => return refuse(unsupported),
                    };
                    let end = match &frame.end_bound {
                        None | Some(sqlparser::ast::WindowFrameBound::CurrentRow) => Some(0.0),
                        Some(sqlparser::ast::WindowFrameBound::Following(None)) => None,
                        Some(sqlparser::ast::WindowFrameBound::Following(Some(offset))) => Some(range_offset(offset)?),
                        Some(sqlparser::ast::WindowFrameBound::Preceding(Some(offset))) => Some(-range_offset(offset)?),
                        Some(sqlparser::ast::WindowFrameBound::Preceding(None)) => return refuse(unsupported),
                    };
                    range_on_time = [&frame.start_bound]
                        .into_iter()
                        .chain(frame.end_bound.as_ref())
                        .any(|bound| matches!(bound,
                            sqlparser::ast::WindowFrameBound::Preceding(Some(offset))
                            | sqlparser::ast::WindowFrameBound::Following(Some(offset))
                            if matches!(offset.as_ref(), sqlparser::ast::Expr::Interval(_))));
                    range_frame = Some((start, end));
                    (false, None, Some(0))
                }
            }
            sqlparser::ast::WindowFrameUnits::Rows => {
                let signed = |count: &sqlparser::ast::Expr, sign: i64| -> Result<i64> {
                    Ok(i64::try_from(frame_row_count(count, name)?).unwrap_or(i64::MAX).saturating_mul(sign))
                };
                let start = match &frame.start_bound {
                    sqlparser::ast::WindowFrameBound::Preceding(None) => None,
                    sqlparser::ast::WindowFrameBound::Preceding(Some(count)) => Some(signed(count, -1)?),
                    sqlparser::ast::WindowFrameBound::CurrentRow => Some(0),
                    sqlparser::ast::WindowFrameBound::Following(Some(count)) => Some(signed(count, 1)?),
                    sqlparser::ast::WindowFrameBound::Following(None) => return refuse(unsupported),
                };
                let end = match &frame.end_bound {
                    None | Some(sqlparser::ast::WindowFrameBound::CurrentRow) => Some(0),
                    Some(sqlparser::ast::WindowFrameBound::Following(None)) => None,
                    Some(sqlparser::ast::WindowFrameBound::Following(Some(count))) => Some(signed(count, 1)?),
                    Some(sqlparser::ast::WindowFrameBound::Preceding(Some(count))) => Some(signed(count, -1)?),
                    Some(sqlparser::ast::WindowFrameBound::Preceding(None)) => return refuse(unsupported),
                };
                if start.is_some_and(|start| start > 0) || end.is_some_and(|end| end < 0) {
                    // A frame entirely before or after the current row.
                    offset_frame = Some((start, end));
                    (false, None, Some(0))
                } else {
                    let preceding = start.map(|start| start.unsigned_abs());
                    let following = end.map(i64::unsigned_abs);
                    (false, preceding, following)
                }
            }
        },
    };
    // Only SUM/COUNT/AVG work as differences of running sums; the others need the
    // frame to start at the partition start and end at the current row.
    let anchored = offset_frame.is_none()
        && groups_frame.is_none()
        && range_frame.is_none()
        && preceding.is_none()
        && following == Some(0);
    // FIRST/LAST/NTH_VALUE over any frame not anchored at the partition start
    // read one row of it: signed (start, end) offsets, None reaching the edge.
    let framed_value = (!anchored && matches!(name, "FIRST_VALUE" | "LAST_VALUE" | "NTH_VALUE")).then(|| {
        offset_frame.unwrap_or((
            preceding.map(|rows| i64::try_from(rows).map_or(i64::MIN, |rows| -rows)),
            following.map(|rows| i64::try_from(rows).unwrap_or(i64::MAX)),
        ))
    });
    // MIN/MAX frames wider than the shifted-column limit, as signed offsets.
    let mut wide_extreme: Option<(i64, i64)> = None;
    // MIN/MAX over such a frame: the extreme of the rows at each offset in it.
    let offset_extreme = match offset_frame {
        Some((start, end)) if matches!(name, "MIN" | "MAX") => {
            let (Some(start), Some(end)) = (start, end) else {
                return refuse("MIN and MAX over a frame before or after the current row need both bounds");
            };
            if end.saturating_sub(start).saturating_add(1) > i64::try_from(MAX_SLIDING_EXTREME_ROWS).unwrap_or(i64::MAX) {
                wide_extreme = Some((start, end));
                None
            } else {
                // shift(k) reads row i - k, so the row at offset o is shift(-o).
                Some((start..=end).map(|offset| -offset).collect::<Vec<i64>>())
            }
        }
        _ => None,
    };
    // A finite ROWS frame for MIN/MAX: the extreme of the column shifted by each
    // offset in the frame (NULLs, and offsets past the partition, are skipped).
    let sliding_extreme_offsets = match (preceding, following) {
        _ if offset_extreme.is_some() => offset_extreme.clone(),
        (Some(before), Some(after)) if !anchored && matches!(name, "MIN" | "MAX") => {
            let width = before.saturating_add(after).saturating_add(1);
            let before = i64::try_from(before).unwrap_or(i64::MAX);
            let after = i64::try_from(after).unwrap_or(i64::MAX);
            if width > MAX_SLIDING_EXTREME_ROWS {
                wide_extreme = Some((before.saturating_neg(), after));
                None
            } else {
                Some((-after..=before).collect::<Vec<i64>>())
            }
        }
        _ => None,
    };
    // A frame open on one side for MIN/MAX: a prefix or suffix extreme, read
    // `n` rows away. `(rows, true)` is `n PRECEDING`/`CURRENT ROW` to
    // UNBOUNDED FOLLOWING; `(rows, false)` is UNBOUNDED PRECEDING to `n FOLLOWING`.
    let open_extreme = match (preceding, following) {
        (Some(before), None) if matches!(name, "MIN" | "MAX") => Some((before, true)),
        (None, Some(after)) if after > 0 && matches!(name, "MIN" | "MAX") => Some((after, false)),
        _ => None,
    };
    if !anchored
        && framed_value.is_none()
        && sliding_extreme_offsets.is_none()
        && wide_extreme.is_none()
        && !(range_frame.is_some() && matches!(name, "MIN" | "MAX"))
        && open_extreme.is_none()
        && matches!(name, "MIN" | "MAX" | "NTH_VALUE" | "FIRST_VALUE")
    {
        return refuse("MIN, MAX, and NTH_VALUE support only frames from UNBOUNDED PRECEDING to CURRENT ROW");
    }
    if following != Some(0) && name == "LAST_VALUE" && framed_value.is_none() {
        return refuse("LAST_VALUE supports frames ending at CURRENT ROW or UNBOUNDED FOLLOWING with UNBOUNDED PRECEDING");
    }
    let (keys, sort) = running_sort(spec, now_utc)?;
    // In sorted order a frame's sum is C(end) - C(start - 1), where C is the
    // running sum: C past the partition end is the total, before its start 0.
    // RANGE frames: each row's first and last sorted position whose key lies within
    // [key + start, key + end] (mirrored for DESC): binary-search the sorted non-NULL
    // keys; a NULL key's frame is the block of NULL keys (its peers).
    let range_positions = |start: Option<f64>, end: Option<f64>| -> (Expr, Expr) {
        let descending = spec.order_by.first().is_some_and(|order| order.asc == Some(false));
        let nulls_last = spec.order_by.first().is_none_or(|order| order.nulls_first != Some(true));
        let key = keys[0].clone().sort_by(keys.clone(), sort.clone());
        // INTERVAL offsets are microseconds; a DATE key reads as midnight.
        let key = if range_on_time {
            key.cast(DataType::Datetime(TimeUnit::Microseconds, None)).cast(DataType::Int64).cast(DataType::Float64)
        } else {
            key.cast(DataType::Float64)
        };
        let rows = len().cast(DataType::Int64);
        let nulls = key.clone().null_count().cast(DataType::Int64);
        let present = key.clone().drop_nulls();
        // Positions inside `present` shift by the NULL block when NULLs sort first.
        let shift = if nulls_last { lit(0_i64) } else { nulls.clone() };
        let bound = |offset: f64| if descending { key.clone() - lit(offset) } else { key.clone() + lit(offset) };
        let first = match start {
            Some(offset) => present
                .clone()
                .search_sorted(bound(offset), SearchSortedSide::Left, descending)
                .cast(DataType::Int64)
                + shift.clone(),
            None => lit(0_i64),
        };
        let last = match end {
            Some(offset) => present
                .clone()
                .search_sorted(bound(offset), SearchSortedSide::Right, descending)
                .cast(DataType::Int64)
                + shift.clone()
                - lit(1_i64),
            None => rows.clone() - lit(1_i64),
        };
        // A NULL key's frame is the block of NULL keys (its peers).
        let (null_first, null_last) = if nulls_last {
            (rows.clone() - nulls.clone(), rows.clone() - lit(1_i64))
        } else {
            (lit(0_i64), nulls.clone() - lit(1_i64))
        };
        let first = when(key.clone().is_null()).then(null_first).otherwise(first);
        let last = when(key.is_null()).then(null_last).otherwise(last);
        (first, last)
    };
    let slide = |running: Expr| {
        if anchored {
            return running;
        }
        if let Some((start, end)) = range_frame {
            // Rows whose key lies within [key + start, key + end] (mirrored for DESC):
            // binary-search the sorted non-NULL keys for the frame's first and last
            // positions, then take C(last) - C(first - 1) from the running values.
            let (first, last) = range_positions(start, end);
            let totals = running.clone().implode(true);
            let through_last = when(last.clone().lt(lit(0_i64)))
                .then(lit(0))
                .otherwise(totals.clone().list().get(last.clone(), true));
            let before_first = when(first.clone().lt_eq(lit(0_i64)))
                .then(lit(0))
                .otherwise(totals.list().get(first.clone() - lit(1_i64), true));
            return when(last.lt(first)).then(lit(0)).otherwise(through_last - before_first);
        }
        if let Some((start, end)) = groups_frame {
            // Peer groups in sorted order: g is the row's group number, and
            // `ends` holds the running sum at each group's last row.
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            let changes = |step: i64| {
                keys.iter()
                    .map(|key| {
                        let key = key.clone().sort_by(keys.clone(), sort.clone());
                        key.clone().neq_missing(key.shift(lit(step)))
                    })
                    .reduce(|left, right| left.or(right))
                    .unwrap_or_else(|| lit(false))
            };
            let first_of_group = changes(1).or(position.clone().eq(lit(0_i64)));
            let last_of_group =
                changes(-1).or(position.eq(len().cast(DataType::Int64) - lit(1_i64)));
            let group = first_of_group.cast(DataType::Int64).cum_sum(false) - lit(1_i64);
            let ends = running.clone().filter(last_of_group).implode(true);
            let groups = group.clone().max() + lit(1_i64);
            let at = |offset: i64| {
                let index = group.clone() + lit(offset);
                when(index.clone().lt(lit(0_i64)))
                    .then(lit(0_i64))
                    .when(index.clone().gt_eq(groups.clone()))
                    .then(running.clone().last())
                    .otherwise(ends.clone().list().get(index, true))
            };
            let through_end = match end {
                Some(end) => at(end),
                None => running.clone().last(),
            };
            let before_start = match start {
                Some(start) => at(start.saturating_sub(1)),
                None => lit(0_i64),
            };
            return through_end - before_start;
        }
        if let Some((start, end)) = offset_frame {
            // C(i + end) - C(i + start - 1), with C before the partition 0 and past it the total.
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            let rows = len().cast(DataType::Int64);
            let at = |offset: i64| {
                let index = position.clone() + lit(offset);
                when(index.clone().lt(lit(0_i64)))
                    .then(lit(0_i64))
                    .when(index.gt_eq(rows.clone()))
                    .then(running.clone().last())
                    .otherwise(running.clone().shift(lit(-offset)))
            };
            let through_end = match end {
                Some(end) => at(end),
                None => running.clone().last(),
            };
            let before_start = match start {
                Some(start) => at(start.saturating_sub(1)),
                None => lit(0_i64),
            };
            return through_end - before_start;
        }
        let through_end = match following {
            Some(0) => running.clone(),
            Some(rows) => {
                let ahead = i64::try_from(rows).unwrap_or(i64::MAX);
                running.clone().shift(lit(-ahead)).fill_null(running.clone().last())
            }
            None => running.clone().last(),
        };
        let before_start = match preceding {
            None => lit(0_i64),
            Some(rows) => {
                let back = i64::try_from(rows).unwrap_or(i64::MAX).saturating_add(1);
                running.shift(lit(back)).fill_null(lit(0_i64))
            }
        };
        through_end - before_start
    };

    let count_star = name == "COUNT_STAR"
        || (name == "COUNT"
            && matches!(
                func.args.as_slice(),
                [sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard)]
            ));
    let mut value = if count_star {
        // One per row, at the partition's length (a bare literal has length one).
        polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64) * lit(0_i64) + lit(1_i64)
    } else {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, if name == "NTH_VALUE" { 2 } else { 1 })?;
        if name == "COUNT_IF" {
            boolean_predicate_input(args[0].clone()).cast(DataType::Int64)
        } else {
            args[0].clone()
        }
    };
    if !count_star && first_argument_is_constant_expression(func) {
        value = polars_lazy::dsl::repeat(value, len());
    }
    let sorted = |expr: Expr| expr.sort_by(keys.clone(), sort.clone());
    // Running values in sorted order.
    let present = slide(sorted(value.clone()).is_not_null().cast(DataType::Int64).cum_sum(false));
    let running = match name {
        "COUNT" | "COUNT_STAR" if count_star => slide(sorted(value).cast(DataType::Int64).cum_sum(false)),
        "COUNT_IF" => {
            let total = slide(sorted(value).fill_null(lit(0)).cum_sum(false));
            when(present.clone().gt(lit(0_i64))).then(total).otherwise(lit(NULL))
        }
        "COUNT" => present,
        "SUM" | "AVG" => {
            let total = slide(sorted(value).fill_null(lit(0)).cum_sum(false));
            let total = when(present.clone().gt(lit(0_i64))).then(total).otherwise(lit(NULL));
            if name == "AVG" {
                total.cast(DataType::Float64) / present.cast(DataType::Float64)
            } else {
                total
            }
        }
        _ if spread => {
            // From frame sums of x and x^2 over n non-NULL rows. Shifting by the
            // partition's first value keeps large magnitudes from cancelling.
            let x = sorted(value).cast(DataType::Float64);
            let x = x.clone() - x.drop_nulls().first();
            let sum = slide(x.clone().fill_null(lit(0.0)).cum_sum(false));
            let squares = slide((x.clone() * x).fill_null(lit(0.0)).cum_sum(false));
            let n = present.cast(DataType::Float64);
            let deviation = squares - sum.clone() * sum / n.clone();
            // Rounding can push an all-equal frame a hair below zero.
            let deviation = when(deviation.clone().lt(lit(0.0))).then(lit(0.0)).otherwise(deviation);
            let population = name.ends_with("_POP");
            let divisor = if population { n.clone() } else { n.clone() - lit(1.0) };
            let variance = when(divisor.clone().gt(lit(0.0))).then(deviation / divisor).otherwise(lit(NULL));
            if name.starts_with("STDDEV") { variance.sqrt() } else { variance }
        }
        "FIRST_VALUE" | "LAST_VALUE" | "NTH_VALUE" if framed_value.is_some() => {
            let (start, end) = framed_value.unwrap_or((Some(0), Some(0)));
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            let last = len().cast(DataType::Int64) - lit(1_i64);
            // RANGE frames find their bounds by key value; ROWS frames clamp row offsets.
            let range_bounds = range_frame.map(|(low, high)| range_positions(low, high));
            let start = if let Some((first, _)) = &range_bounds {
                first.clone()
            } else {
                match start {
                Some(start) => {
                    let raw = position.clone() + lit(start);
                    when(raw.clone().lt(lit(0_i64))).then(lit(0_i64)).otherwise(raw)
                }
                None => lit(0_i64),
                }
            };
            let end = if let Some((_, final_position)) = range_bounds {
                final_position
            } else {
                match end {
                    Some(end) => {
                        let raw = position + lit(end);
                        when(raw.clone().gt(last.clone())).then(last).otherwise(raw)
                    }
                    None => last,
                }
            };
            // Counted rows: non-NULL ones under IGNORE NULLS, else all. `counts[i]`
            // is how many counted rows end at i, so the frame's k-th counted value
            // is entry counts[start - 1] + k - 1 of the counted values.
            let ignore = func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls);
            let counted = sorted(value.clone()).is_not_null().or(lit(!ignore));
            let counts = counted.clone().cast(DataType::Int64).cum_sum(false).implode(true);
            let before = when(start.clone().gt(lit(0_i64)))
                .then(counts.clone().list().get(start.clone() - lit(1_i64), true))
                .otherwise(lit(0_i64));
            let through_end = counts.list().get(end.clone(), true);
            let target = match name {
                "FIRST_VALUE" => before.clone(),
                "LAST_VALUE" => through_end.clone() - lit(1_i64),
                _ => before.clone() + lit(nth_value_index(func)? - 1),
            };
            // An empty frame, or one with too few counted rows, reads NULL.
            when(start.lt_eq(end).and(target.clone().gt_eq(before)).and(target.clone().lt(through_end)))
                .then(sorted(value).filter(counted).implode(true).list().get(target, true))
                .otherwise(lit(NULL))
        }
        // The frame ends at the current row (or its last peer), so that row's value.
        // IGNORE NULLS: the last non-NULL value so far; otherwise the row's own.
        "LAST_VALUE" if func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls) => {
            sorted(value).fill_null_with_strategy(FillNullStrategy::Forward(None))
        }
        "LAST_VALUE" => sorted(value),
        // Reached only with IGNORE NULLS: the partition's first non-NULL value,
        // once the frame has seen one.
        "FIRST_VALUE" => when(present.clone().gt(lit(0_i64)))
            .then(sorted(value).drop_nulls().first())
            .otherwise(lit(NULL)),
        // Rows whose frame reaches sorted position n - 1 read that row's value.
        "NTH_VALUE" if func.null_treatment == Some(sqlparser::ast::NullTreatment::IgnoreNulls) => {
            let index = nth_value_index(func)?;
            when(present.clone().gt_eq(lit(index)))
                .then(sorted(value).drop_nulls().implode(true).list().get(lit(index - 1), true))
                .otherwise(lit(NULL))
        }
        "NTH_VALUE" => {
            let index = nth_value_index(func)?;
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            when(position.gt_eq(lit(index - 1)))
                .then(sorted(value).implode(true).list().get(lit(index - 1), true))
                .otherwise(lit(NULL))
        }
        "MIN" | "MAX" if open_extreme.is_some() => {
            let (rows, to_end) = open_extreme.unwrap_or((0, true));
            let rows = i64::try_from(rows).unwrap_or(i64::MAX);
            let extreme = |values: Expr| {
                let running = running_extreme(values, name == "MIN");
                running.fill_null_with_strategy(FillNullStrategy::Forward(None))
            };
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            if to_end {
                // suffix[i]: extreme of rows i..end; the frame starts `rows` back.
                let suffix = extreme(sorted(value).reverse()).reverse();
                when(position.gt_eq(lit(rows)))
                    .then(suffix.clone().shift(lit(rows)))
                    .otherwise(suffix.first())
            } else {
                // prefix[i]: extreme of rows 0..=i; the frame ends `rows` ahead.
                let prefix = extreme(sorted(value));
                when((position + lit(rows)).lt(len().cast(DataType::Int64)))
                    .then(prefix.clone().shift(lit(-rows)))
                    .otherwise(prefix.last())
            }
        }
        "MIN" | "MAX" if range_frame.is_some() => {
            let (start, end) = range_frame.unwrap_or((Some(0.0), Some(0.0)));
            let (first, last) = range_positions(start, end);
            let minimum = name == "MIN";
            // Once per partition: a sparse table of extreme positions answers each row's
            // [first, last] in O(1) after an O(n log n) build, for any comparable type.
            polars_lazy::dsl::as_struct(vec![sorted(value).alias("v"), first.alias("first"), last.alias("last")]).apply(
                move |column| {
                    let row_struct = column.struct_()?;
                    let values = row_struct.field_by_name("v")?;
                    let bounds = (row_struct.field_by_name("first")?, row_struct.field_by_name("last")?);
                    let positions = range_extreme_positions(&values, bounds.0.i64()?, bounds.1.i64()?, minimum)?;
                    let picks: IdxCa = positions
                        .into_iter()
                        .map(|position| position.and_then(|position| IdxSize::try_from(position).ok()))
                        .collect();
                    Ok(values.take(&picks)?.with_name(column.name().clone()).into_column())
                },
                |_, field| {
                    let DataType::Struct(fields) = field.dtype() else { return Ok(field.clone()) };
                    Ok(fields.first().map_or_else(|| field.clone(), |value| Field::new(field.name().clone(), value.dtype().clone())))
                },
            )
        }
        "MIN" | "MAX" if wide_extreme.is_some() => {
            let (start, end) = wide_extreme.unwrap_or((0, 0));
            let pick = |values: Vec<Expr>| {
                let picked = if name == "MIN" {
                    polars_lazy::dsl::min_horizontal(&values)
                } else {
                    polars_lazy::dsl::max_horizontal(&values)
                };
                picked.map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
            };
            // levels[k][t]: the extreme of rows t .. t + 2^k - 1 (rows past the
            // partition end are NULL shifts, which the horizontal extreme skips).
            let width = end.saturating_sub(start).saturating_add(1);
            let mut levels = vec![sorted(value)];
            while 1_i64 << levels.len() <= width {
                let last = levels[levels.len() - 1].clone();
                let step = 1_i64 << (levels.len() - 1);
                levels.push(pick(vec![last.clone(), last.shift(lit(-step))])?);
            }
            let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
            let final_row = len().cast(DataType::Int64) - lit(1_i64);
            let raw_start = position.clone() + lit(start);
            let raw_end = position + lit(end);
            let first = when(raw_start.clone().lt(lit(0_i64))).then(lit(0_i64)).otherwise(raw_start);
            let last = when(raw_end.clone().gt(final_row.clone())).then(final_row).otherwise(raw_end);
            let rows = last.clone() - first.clone() + lit(1_i64);
            // Two overlapping blocks of the largest power of two within the frame.
            let mut result = lit(NULL);
            for (level, table) in levels.into_iter().enumerate() {
                let block = 1_i64 << level;
                let table = table.implode(true);
                let candidate = pick(vec![
                    table.clone().list().get(first.clone(), true),
                    table.list().get(last.clone() - lit(block - 1), true),
                ])?;
                result = when(rows.clone().gt_eq(lit(block))).then(candidate).otherwise(result);
            }
            result
        }
        "MIN" | "MAX" if sliding_extreme_offsets.is_some() => {
            let shifted: Vec<Expr> = sliding_extreme_offsets
                .iter()
                .flatten()
                .map(|offset| sorted(value.clone()).shift(lit(*offset)))
                .collect();
            if name == "MIN" {
                polars_lazy::dsl::min_horizontal(&shifted).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
                })?
            } else {
                polars_lazy::dsl::max_horizontal(&shifted).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
                })?
            }
        }
        "MIN" => running_extreme(sorted(value), true).fill_null_with_strategy(FillNullStrategy::Forward(None)),
        _ => running_extreme(sorted(value), false).fill_null_with_strategy(FillNullStrategy::Forward(None)),
    };
    // Peers take the value at the last row of their run of equal keys.
    let running = if peers_share {
        let last_peer = keys
            .iter()
            .map(|key| {
                let key = sorted(key.clone());
                key.clone().neq_missing(key.shift(lit(-1)))
            })
            .reduce(|left, right| left.or(right))
            .unwrap_or_else(|| lit(true));
        // The shifted-in value past the end is NULL, which `neq_missing` treats as
        // equal to a NULL key, so mark the final position explicitly.
        let is_final = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64)
            .eq(len().cast(DataType::Int64) - lit(1_i64));
        let last_peer = last_peer.or(is_final);
        // Fill positions, not values: a running value can itself be NULL.
        let peer_end = when(last_peer)
            .then(polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64))
            .otherwise(lit(NULL))
            .reverse()
            .fill_null_with_strategy(FillNullStrategy::Forward(None))
            .reverse();
        running.gather(peer_end, false)
    } else {
        running
    };
    // Scatter back to the input order: rank `i` row reads sorted position `i`.
    let positions = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64)
        .sort_by(keys.clone(), sort.clone())
        .arg_sort(false, false);
    let partition_by = spec
        .partition_by
        .iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect::<Result<Vec<_>>>()?;
    let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
    running
        .gather(positions, false)
        .over(partition_by)
        .map(Some)
        .map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
}

/// Sort keys and options for a window ORDER BY, with PostgreSQL NULL placement.
fn running_sort(
    spec: &sqlparser::ast::WindowSpec,
    now_utc: Option<&DateTimeUtc>,
) -> Result<(Vec<Expr>, SortMultipleOptions)> {
    let keys = spec
        .order_by
        .iter()
        .map(|order| -> Result<Expr> {
            let operand = translate_inner(&order.expr, now_utc)?;
            // A constant key must be a real per-group column: `shift` on a literal saw
            // every position as a peer boundary, so `ORDER BY 1` produced a running sum
            // instead of one value per peer group (and two keys failed with a length
            // mismatch in `sort_by`).
            Ok(if expression_is_constant(&order.expr) {
                polars_lazy::dsl::repeat(
                    operand.map(Ok, |_, field| materialized_output_field(field)),
                    len(),
                )
            } else {
                operand
            })
        })
        .collect::<Result<Vec<_>>>()?;
    // PostgreSQL order: ASC puts NULLs last and DESC first unless written.
    let descending: Vec<bool> = spec.order_by.iter().map(|order| order.asc == Some(false)).collect();
    let nulls_last: Vec<bool> = spec
        .order_by
        .iter()
        .zip(&descending)
        .map(|(order, _)| order.nulls_first != Some(true))
        .collect();
    let sort = SortMultipleOptions::default()
        .with_order_descending_multi(descending)
        .with_nulls_last_multi(nulls_last)
        .with_maintain_order(true);
    Ok((keys, sort))
}

/// Widest sliding MIN/MAX frame, in rows.
const MAX_SLIDING_EXTREME_ROWS: u64 = 100;

/// `ROWS` / `RANGE BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING`.
fn frame_is_whole_partition(frame: &sqlparser::ast::WindowFrame) -> bool {
    frame.units != sqlparser::ast::WindowFrameUnits::Groups
        && matches!(frame.start_bound, sqlparser::ast::WindowFrameBound::Preceding(None))
        && matches!(frame.end_bound, Some(sqlparser::ast::WindowFrameBound::Following(None)))
}

/// The `n` of `ROWS n PRECEDING`: a non-negative integer literal.
fn frame_row_count(count: &sqlparser::ast::Expr, name: &str) -> Result<u64> {
    match count {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            text.parse::<u64>().map_err(|_| {
                ExpressionError::UnsupportedOperation(format!(
                    "{name} window frame row count must be a non-negative integer, got {text}"
                ))
            })
        }
        other => Err(ExpressionError::UnsupportedOperation(format!(
            "{name} window frame row count must be an integer literal, got {other}"
        ))),
    }
}

/// SQL aggregates over an empty or partition-only window.
fn translate_function_window_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let partition_by = window_partition_by(func, name, now_utc)?;
    let partition_by = if partition_by.is_empty() {
        vec![lit(1_i64)]
    } else {
        partition_by
    };
    if name == "COUNT_IF" && first_argument_is_constant_expression(func) {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 1)?;
        let rows = len()
            .cast(DataType::Int64)
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
        return Ok(boolean_predicate_input(args[0].clone()).cast(DataType::Int64) * rows);
    }
    if name == "COUNT"
        && func.args.iter().any(|arg| {
            matches!(
                arg,
                sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard)
            )
        })
    {
        if func.args.len() != 1 {
            return Err(ExpressionError::InvalidArgumentCount {
                function: name.to_string(),
                expected: 1,
                actual: func.args.len(),
            });
        }
        return len()
            .cast(DataType::Int64)
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
    }
    if func.distinct && matches!(name, "MIN" | "MAX") {
        // DISTINCT cannot change a minimum or maximum.
        let mut plain = func.clone();
        plain.distinct = false;
        return translate_function_window_aggregate(&plain, name, now_utc);
    }
    if func.distinct {
        if matches!(name, "SUM" | "AVG") {
            // Each distinct non-NULL value of the partition counts once.
            let args = translate_function_extract_args(func, now_utc)?;
            require_args(name, &args, 1)?;
            let unique = args[0].clone().drop_nulls().unique_stable();
            let aggregated = if name == "SUM" { unique.sum() } else { unique.mean() };
            // SUM over no values is NULL, as for the plain window SUM.
            let aggregated = when(args[0].clone().drop_nulls().count().gt(lit(0)))
                .then(aggregated)
                .otherwise(lit(NULL));
            return aggregated.over(partition_by).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
        }
        if name != "COUNT" {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DISTINCT is not implemented for {name} window aggregates"
            )));
        }
        let args = translate_function_extract_args(func, now_utc)?;
        if args.len() > 1 {
            return multi_column_distinct_count(&args)
                .over(partition_by)
                .map_err(|error| {
                    ExpressionError::EvaluationError(format!(
                        "{name} window failed: {error}"
                    ))
                });
        }
        require_args(name, &args, 1)?;
        if first_argument_is_constant_expression(func) {
            let present = args[0].clone().is_not_null();
            let one = lit(1_i64)
                .cast(DataType::Int64)
                .over(partition_by)
                .map_err(|error| {
                    ExpressionError::EvaluationError(format!(
                        "{name} window failed: {error}"
                    ))
                })?;
            return Ok(when(present)
                .then(one)
                .otherwise(lit(0_i64))
                .cast(DataType::Int64));
        }
        return args[0]
            .clone()
            .drop_nulls()
            .n_unique()
            .cast(DataType::Int64)
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
    }
    if name == "STRING_AGG" {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 2)?;
        let Some(separator) = string_agg_separator(func)? else {
            return null_string_window(func, &args[0], &partition_by, now_utc);
        };
        if let Some(joined) = constant_string_aggregate(func, &args[0], &separator, now_utc)? {
            return joined.over(partition_by).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
        }
        let operand = sort_by_order_by(args[0].clone(), &func.order_by, now_utc, None)?;
        let joined = operand
            .clone()
            .str()
            .join(&separator, true)
            .over(partition_by.clone())
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
        let non_null = operand.count().over(partition_by).map_err(|error| {
            ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
        })?;
        return Ok(when(non_null.eq(0)).then(lit(NULL)).otherwise(joined));
    }
    if name == "COUNT" && first_argument_is_constant_expression(func) {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 1)?;
        let present = args[0].clone().is_not_null();
        let rows = len()
            .cast(DataType::Int64)
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
        return Ok(when(present)
            .then(rows)
            .otherwise(lit(0_i64))
            .cast(DataType::Int64));
    }
    if matches!(name, "STDDEV" | "VARIANCE") && first_argument_is_constant_expression(func) {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 1)?;
        return translate_function_aggregate(func, name, &args, now_utc)?
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
    }
    if matches!(name, "COUNT_NULL" | "NULL_RATE") && first_argument_is_constant_expression(func) {
        let args = translate_function_extract_args(func, now_utc)?;
        require_args(name, &args, 1)?;
        let present = args[0].clone().is_not_null();
        let rows = len()
            .cast(DataType::Int64)
            .over(partition_by)
            .map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
        let result = if name == "COUNT_NULL" {
            when(present).then(lit(0_i64)).otherwise(rows).cast(DataType::Int64)
        } else {
            when(present)
                .then(lit(0.0))
                .otherwise(lit(1.0))
                .cast(DataType::Float64)
        };
        return Ok(result);
    }
    let args = translate_function_extract_args(func, now_utc)?;
    let result = match name {
        "COUNT_STAR" => {
            require_args(name, &args, 0)?;
            len().cast(DataType::Int64)
        }
        "COUNT_IF" => {
            require_args(name, &args, 1)?;
            let predicate = boolean_predicate_input(args[0].clone());
            let count = predicate.clone().count();
            let sum = predicate.cast(DataType::Int64).sum();
            when(count.eq(0)).then(lit(NULL).cast(DataType::Int64)).otherwise(sum)
        }
        "COUNT" => {
            require_args(name, &args, 1)?;
            args[0].clone().count().cast(DataType::Int64)
        }
        "COUNT_DISTINCT" => {
            if args.len() > 1 {
                return multi_column_distinct_count(&args)
                    .over(partition_by)
                    .map_err(|error| {
                        ExpressionError::EvaluationError(format!(
                            "{name} window failed: {error}"
                        ))
                    });
            }
            require_args(name, &args, 1)?;
            if first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                let one = lit(1_i64)
                    .cast(DataType::Int64)
                    .over(partition_by.clone())
                    .map_err(|error| {
                        ExpressionError::EvaluationError(format!(
                            "{name} window failed: {error}"
                        ))
                    })?;
                return Ok(when(present)
                    .then(one)
                    .otherwise(lit(0_i64))
                    .cast(DataType::Int64));
            }
            args[0]
                .clone()
                .drop_nulls()
                .n_unique()
                .cast(DataType::Int64)
        }
        "AVG" => {
            require_args(name, &args, 1)?;
            args[0].clone().mean()
        }
        "SEM" => {
            require_args(name, &args, 1)?;
            let count = args[0].clone().count().cast(DataType::Float64);
            args[0].clone().std(0) / count.sqrt()
        }
        "ANY_VALUE" => {
            require_args(name, &args, 1)?;
            args[0].clone().drop_nulls().first()
        }
        "FIRST" | "LAST" => {
            require_args(name, &args, 1)?;
            let operand = sort_by_order_by(args[0].clone(), &func.order_by, now_utc, None)?;
            if name == "FIRST" { operand.first() } else { operand.last() }
        }
        "MIN" => {
            require_args(name, &args, 1)?;
            args[0].clone().min()
        }
        "MAX" => {
            require_args(name, &args, 1)?;
            args[0].clone().max()
        }
        "MEDIAN" => {
            require_args(name, &args, 1)?;
            args[0].clone().median()
        }
        "STDDEV" => {
            require_args(name, &args, 1)?;
            args[0].clone().std(1)
        }
        "STDDEV_POP" => {
            require_args(name, &args, 1)?;
            args[0].clone().std(0)
        }
        "VARIANCE" => {
            require_args(name, &args, 1)?;
            args[0].clone().var(1)
        }
        "VAR_POP" => {
            require_args(name, &args, 1)?;
            args[0].clone().var(0)
        }
        "COUNT_NULL" => {
            require_args(name, &args, 1)?;
            args[0].clone().null_count().cast(DataType::Int64)
        }
        "NULL_RATE" => {
            require_args(name, &args, 1)?;
            let nulls = args[0].clone().null_count().cast(DataType::Float64);
            let rows = len().cast(DataType::Float64);
            when(rows.clone().eq(0))
                .then(lit(NULL))
                .otherwise(nulls / rows)
        }
        "MODE" => {
            require_args(name, &args, 1)?;
            // NULLs are not candidates, as in DuckDB and PostgreSQL.
            args[0].clone().drop_nulls().mode(true).first()
        }
        "CORR" => translate_function_aggregate(func, name, &args, now_utc)?,
        "COVAR" => translate_covariance(func, &args)?,
        "PERCENTILE" | "PERCENTILE_CONT" => {
            require_args(name, &args, 2)?;
            args[0]
                .clone()
                .quantile(args[1].clone(), QuantileMethod::Linear)
        }
        "QUARTILE" => {
            require_args(name, &args, 2)?;
            let probability = args[1].clone().cast(DataType::Float64) / lit(4.0);
            args[0]
                .clone()
                .quantile(probability, QuantileMethod::Linear)
        }
        "SUM" => {
            require_args(name, &args, 1)?;
            if first_argument_is_constant_expression(func) {
                let rows = len()
                    .cast(DataType::Int64)
                    .over(partition_by.clone())
                    .map_err(|error| {
                        ExpressionError::EvaluationError(format!(
                            "{name} window failed: {error}"
                        ))
                    })?;
                return Ok(narrow_sum_result(widen_integer_sum(args[0].clone()) * rows));
            }
            let operand = args[0].clone();
            let count = operand.clone().count();
            let total = widen_integer_sum(operand).sum();
            let total = total.over(partition_by.clone()).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
            let count = count.over(partition_by).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            })?;
            return Ok(narrow_sum_result(when(count.eq(0)).then(lit(NULL)).otherwise(total)));
        }
        _ => return Err(ExpressionError::UnknownFunction(name.to_string())),
    };
    result.over(partition_by).map_err(|error| {
        ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
    })
}

/// Non-null ranking keys keep NULL peers in the ranking and broadcast constants.
fn translate_window_rank_key(
    order: &sqlparser::ast::OrderByExpr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let operand = translate_inner(&order.expr, now_utc)?;
    let operand = if expression_is_constant(&order.expr) {
        polars_lazy::dsl::repeat(
            operand.map(Ok, |_, field| materialized_output_field(field)), len(),
        )
    } else {
        operand
    };
    // The rank direction reverses both struct fields. Invert only the NULL
    // discriminator when explicit placement differs from that default.
    let descending = !order.asc.unwrap_or(true);
    // NULLs sort last unless NULLS FIRST, in either direction (as in query ORDER BY).
    let null_key = if order.nulls_first.unwrap_or(false) == descending {
        operand.clone().is_null()
    } else {
        operand.clone().is_not_null()
    };
    Ok(polars_lazy::dsl::as_struct(vec![
        null_key.alias("null_key"),
        operand.alias("value"),
    ]))
}

/// The ranking operand and direction for a window ORDER BY. One key ranks as
/// itself; several keys, each with its own direction and NULL placement, become
/// a struct of per-key dense ranks ranked ascending, which orders rows
/// lexicographically and keeps rows tied only when every key ties.
fn composite_rank_key(
    order_by: &[sqlparser::ast::OrderByExpr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<(Expr, bool)> {
    if let [order] = order_by {
        return Ok((translate_window_rank_key(order, now_utc)?, !order.asc.unwrap_or(true)));
    }
    let fields = order_by
        .iter()
        .enumerate()
        .map(|(index, order)| {
            let key = translate_window_rank_key(order, now_utc)?;
            Ok(key
                .rank(
                    RankOptions { method: RankMethod::Dense, descending: !order.asc.unwrap_or(true) },
                    None,
                )
                .alias(format!("key_{index}")))
        })
        .collect::<Result<Vec<_>>>()?;
    // Polars caches a window's sort order under the Debug text of its order key,
    // which omits rank directions: `d, v DESC` and `d DESC, v` would share one
    // cached order. A constant field holding the ordering text keeps them apart
    // without changing the sort.
    let ordering = order_by.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    let mut fields = fields;
    fields.push(lit(ordering).alias("ordering"));
    Ok((polars_lazy::dsl::as_struct(fields), false))
}

/// Peer-ranking and distribution windows with optional partitions and one
/// ordering key. Distribution denominators count rows, including NULL peers.
fn translate_function_rank(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    let partition_by: Vec<Expr> = spec
        .partition_by
        .iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect::<Result<_>>()?;
    if spec.order_by.is_empty() {
        let value = match name {
            "PERCENT_RANK" => lit(0.0_f64).cast(DataType::Float64),
            "CUME_DIST" => lit(1.0_f64).cast(DataType::Float64),
            _ => lit(1_i64).cast(DataType::Int64),
        };
        let ranked = polars_lazy::dsl::repeat(value, len());
        if partition_by.is_empty() {
            return Ok(ranked);
        }
        return ranked.over(partition_by).map_err(|error| {
            ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
        });
    }
    let (operand, descending) = composite_rank_key(&spec.order_by, now_utc)?;
    let method = match name {
        "DENSE_RANK" => RankMethod::Dense,
        "CUME_DIST" => RankMethod::Max,
        _ => RankMethod::Min,
    };
    let ranked = operand
        .rank(
            RankOptions {
                method,
                descending,
            },
            None,
        );
    // Clamping handles singleton and empty windows without a zero divisor.
    let (numerator, denominator) = match name {
        "PERCENT_RANK" => (
            ranked.cast(DataType::Float64) - lit(1.0_f64),
            (len().cast(DataType::Float64) - lit(1.0_f64)).clip_min(lit(1.0_f64)),
        ),
        "CUME_DIST" => (ranked.cast(DataType::Float64), len().cast(DataType::Float64).clip_min(lit(1.0_f64))),
        _ => {
            let ranked = ranked.cast(DataType::Int64);
            if partition_by.is_empty() {
                return Ok(ranked);
            }
            return ranked.over(partition_by).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
            });
        }
    };
    // Divide outside the window: Polars divides by a per-partition scalar as a multiply by
    // its reciprocal, so 3 / 5 came out 0.6000000000000001.
    if partition_by.is_empty() {
        return Ok(correctly_rounded_scalar_division(numerator.clone() / denominator.clone(), numerator, denominator));
    }
    let over = |expr: Expr| {
        expr.over(partition_by.clone()).map_err(|error| {
            ExpressionError::EvaluationError(format!("{name} window failed: {error}"))
        })
    };
    Ok(over(numerator)? / over(denominator)?)
}

/// Translate the partition columns of an empty or partition-only window.
/// A partition key: SQL equality ignores the sign of zero, but Polars hashes the bits,
/// so `PARTITION BY v` split `-0.0` from `0.0` while `GROUP BY v` merged them.
fn translate_partition_key(expr: &sqlparser::ast::Expr, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    Ok(canonicalize_float_partition_key(translate_inner(expr, now_utc)?))
}

fn canonicalize_float_partition_key(expr: Expr) -> Expr {
    expr.map(
        |column| match column.dtype() {
            DataType::Float32 => {
                let values = column.as_materialized_series().f32()?;
                Ok(Float32Chunked::from_iter_options(
                    column.name().clone(),
                    values.iter().map(|value| value.map(|value| if value == 0.0 { 0.0 } else { value })),
                )
                .into_series()
                .into_column())
            }
            DataType::Float64 => {
                let values = column.as_materialized_series().f64()?;
                Ok(Float64Chunked::from_iter_options(
                    column.name().clone(),
                    values.iter().map(|value| value.map(|value| if value == 0.0 { 0.0 } else { value })),
                )
                .into_series()
                .into_column())
            }
            _ => Ok(column.clone()),
        },
        |_, field| Ok(field.clone()),
    )
}

fn window_partition_by(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Vec<Expr>> {
    let spec = window_spec(func, name)?;
    if !spec.order_by.is_empty() || spec.window_frame.is_some() {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "window ORDER BY and frames are not implemented yet; only OVER () and OVER (PARTITION BY ...) are supported",
        }));
    }
    spec.partition_by
        .iter()
        .map(|expr| translate_partition_key(expr, now_utc))
        .collect()
}

fn window_spec<'a>(
    func: &'a sqlparser::ast::Function,
    name: &str,
) -> Result<&'a sqlparser::ast::WindowSpec> {
    let sqlparser::ast::WindowType::WindowSpec(spec) = func.over.as_ref().ok_or_else(|| {
        ExpressionError::UnsupportedOperation(format!("{name} requires an OVER window"))
    })?
    else {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "named windows are not implemented in the Polars-backed expression translator yet",
        }));
    };
    Ok(spec)
}

fn translate_unknown_or_registry_only_function(name: &str) -> Result<Expr> {
    // Window-only functions are implemented; they just need a window.
    if matches!(
        name,
        "ROW_NUMBER" | "RANK" | "DENSE_RANK" | "PERCENT_RANK" | "CUME_DIST" | "NTILE" | "LAG" | "LEAD"
            | "FIRST_VALUE" | "LAST_VALUE" | "NTH_VALUE" | "CUM_SUM" | "CUM_MIN" | "CUM_MAX" | "CUM_COUNT"
    ) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "this is a window function; add an OVER clause, e.g. OVER (PARTITION BY g ORDER BY d)",
        }));
    }
    if matches!(name, "GROUPING" | "GROUPING_ID") {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "GROUPING/GROUPING_ID needs GROUP BY ROLLUP, CUBE, or GROUPING SETS",
        }));
    }
    let registry_key = name.to_ascii_lowercase();
    if crate::engine::function_registry::all_functions().contains_key(&registry_key) {
        return Err(unsupported_feature(UnsupportedFeature {
            function_name: name,
            detail: "this registry/autocomplete function is not implemented in the Polars-backed expression translator yet",
        }));
    }

    Err(ExpressionError::UnknownFunction(name.to_string()))
}

/// Extract function arguments as translated polars expressions
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "argument translation allocates Polars expressions through external APIs"
    )
)]
fn translate_function_extract_args(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Vec<Expr>> {
    func.args
        .iter()
        .filter_map(|arg| match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                Some(translate_inner(e, now_utc))
            }
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
                Some(Ok(lit(1)))
            }
            _ => None,
        })
        .collect()
}

/// CONCAT_WS requires a literal separator, but NULL must not bypass operand validation.
fn translate_function_concat_ws(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let Some(separator_arg) = func.args.first() else {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "CONCAT_WS".to_string(),
            expected: 2,
            actual: 0,
        });
    };
    let separator = match separator_arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(separator)),
        )) => Some(separator.clone()),
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null),
        )) => None,
        _ => {
            return Err(ExpressionError::TypeMismatch(
                "CONCAT_WS separator must be a string literal".to_string(),
            ));
        }
    };
    let mut values = Vec::with_capacity(func.args.len().saturating_sub(1));
    for arg in func.args.iter().skip(1) {
        let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) = arg
        else {
            return Err(ExpressionError::TypeMismatch(
                "CONCAT_WS arguments must be expressions".to_string(),
            ));
        };
        values.push(cast_to_string_preserving_time(translate_inner(expr, now_utc)?));
    }
    let Some(separator) = separator else {
        if values.is_empty() {
            return Ok(lit(NULL).cast(DataType::String));
        }
        // Keep every operand in the plan, including its native string coercion, without concatenating.
        let fields = values.into_iter().enumerate().map(|(index, value)| {
            value.cast(DataType::String).alias(format!("concat_ws_value_{index}"))
        }).collect();
        return Ok(polars_lazy::dsl::as_struct(fields).map(
            |column| Ok(Column::full_null("literal".into(), column.len(), &DataType::String)),
            |_, _| Ok(Field::new("literal".into(), DataType::String)),
        ));
    };
    if values.is_empty() {
        return Ok(lit(""));
    }
    Ok(polars_lazy::dsl::concat_str(values, &separator, true))
}

/// Runtime aggregate names shared by expression lowering and statement classification.
pub(super) fn translate_function_is_aggregate(name: &str) -> bool {
    let name = super::function_aliases::canonical_function_name(name);
    matches!(
        name,
        "COUNT"
            | "COUNT_BIG"
            | "COUNT_STAR"
            | "COUNT_DISTINCT"
            | "APPROX_COUNT_DISTINCT"
            | "MODE"
            | "PERCENTILE"
            | "PERCENTILE_CONT"
            | "PERCENTILE_DISC"
            | "QUARTILE"
            | "QUANTILE"
            | "COUNT_NULL"
            | "NULL_RATE"
            | "CORR"
            | "COVAR"
            | "SUM"
            | "FSUM"
            | "FAVG"
            | "AVG"
            | "MIN"
            | "MAX"
            | "STDDEV"
            | "STDDEV_SAMP"
            | "STDDEV_POP"
            | "SEM"
            | "MAD"
            | "VARIANCE"
            | "VAR_SAMP"
            | "VAR_POP"
            | "MEDIAN"
            | "PRODUCT"
            | "ENTROPY"
            | "REGR_SLOPE"
            | "REGR_INTERCEPT"
            | "REGR_COUNT"
            | "REGR_R2"
            | "REGR_AVGX"
            | "REGR_AVGY"
            | "REGR_SXX"
            | "REGR_SYY"
            | "REGR_SXY"
            | "BIT_AND"
            | "BIT_OR"
            | "BIT_XOR"
            | "SKEWNESS"
            | "KURTOSIS"
            | "KURTOSIS_POP"
            | "STRING_AGG"
            | "ANY_VALUE"
            | "FIRST"
            | "LAST"
            | "COVAR_POP"
            | "GROUP_CONCAT"
            | "LISTAGG"
            | "BOOL_AND"
            | "EVERY"
            | "BOOL_OR"
            | "COUNT_IF"
            | "MAX_BY"
            | "MIN_BY"
            | "LIST"
            | "JSON_GROUP_ARRAY"
            | "JSON_GROUP_OBJECT"
            | "SEAGLASS_LIST_FILTER"
            | "ARG_MAX"
            | "ARG_MIN"
            | "ARG_MAX_NULL"
            | "ARG_MIN_NULL"
            | "ARG_MAX_NULLS_LAST"
            | "ARG_MIN_NULLS_LAST"
    )
}

/// Single operand of an aggregate call. SQL `DISTINCT` aggregates ignore NULLs
/// and collapse duplicate values before aggregating.
fn translate_aggregate_operand(
    func: &sqlparser::ast::Function,
    name: &str,
    args: &[Expr],
) -> Result<Expr> {
    require_args(name, args, 1)?;
    let operand = args[0].clone();
    Ok(if func.distinct {
        operand.drop_nulls().unique()
    } else {
        operand
    })
}

/// A literal NULL (optionally nested in casts) counts every row as null; a
/// scalar-null expression otherwise reports a length of one.
fn first_argument_is_null_literal(func: &sqlparser::ast::Function) -> bool {
    func.args.first().is_some_and(|arg| match arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) => {
            expression_is_null_literal(expr)
        }
        _ => false,
    })
}

fn first_argument_is_constant_expression(func: &sqlparser::ast::Function) -> bool {
    func.args.first().is_some_and(|arg| match arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) => {
            expression_is_constant(expr)
        }
        _ => false,
    })
}

/// Follow every supported scalar child so column references cannot enter constant fast paths.
pub(crate) fn expression_is_constant(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(_) | sqlparser::ast::Expr::TypedString { .. } => true,
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::Cast { expr: inner, .. }
        | sqlparser::ast::Expr::TryCast { expr: inner, .. }
        | sqlparser::ast::Expr::Extract { expr: inner, .. }
        | sqlparser::ast::Expr::IsNull(inner)
        | sqlparser::ast::Expr::IsNotNull(inner)
        | sqlparser::ast::Expr::IsTrue(inner)
        | sqlparser::ast::Expr::IsNotTrue(inner)
        | sqlparser::ast::Expr::IsFalse(inner)
        | sqlparser::ast::Expr::IsNotFalse(inner)
        | sqlparser::ast::Expr::IsUnknown(inner)
        | sqlparser::ast::Expr::IsNotUnknown(inner)
        | sqlparser::ast::Expr::UnaryOp { expr: inner, .. } => expression_is_constant(inner),
        sqlparser::ast::Expr::BinaryOp { left, right, .. }
        | sqlparser::ast::Expr::IsDistinctFrom(left, right)
        | sqlparser::ast::Expr::IsNotDistinctFrom(left, right)
        | sqlparser::ast::Expr::Position { expr: left, r#in: right } => {
            expression_is_constant(left) && expression_is_constant(right)
        }
        sqlparser::ast::Expr::Between { expr, low, high, .. } => {
            expression_is_constant(expr) && expression_is_constant(low) && expression_is_constant(high)
        }
        sqlparser::ast::Expr::InList { expr, list, .. } => {
            expression_is_constant(expr) && list.iter().all(expression_is_constant)
        }
        sqlparser::ast::Expr::Like { expr, pattern, .. }
        | sqlparser::ast::Expr::ILike { expr, pattern, .. }
        | sqlparser::ast::Expr::SimilarTo { expr, pattern, .. } => {
            expression_is_constant(expr) && expression_is_constant(pattern)
        }
        sqlparser::ast::Expr::Array(array) => array.elem.iter().all(expression_is_constant),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            optional_expression_is_constant(operand)
                && conditions.iter().all(expression_is_constant)
                && results.iter().all(expression_is_constant)
                && optional_expression_is_constant(else_result)
        }
        sqlparser::ast::Expr::Function(func) => {
            func.over.is_none()
                && !matches!(
                    func.name.to_string().to_uppercase().as_str(),
                    "NOW" | "CURRENT_DATE" | "CURRENT_TIMESTAMP" | "TODAY" | "RANDOM"
                )
                && func.args.iter().all(function_arg_is_constant)
        }
        _ => special_scalar_expression_is_constant(expr),
    }
}

fn optional_expression_is_constant(expr: &Option<Box<sqlparser::ast::Expr>>) -> bool {
    expr.as_deref().is_none_or(expression_is_constant)
}

fn special_scalar_expression_is_constant(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Ceil { expr, .. } | sqlparser::ast::Expr::Floor { expr, .. } => {
            expression_is_constant(expr)
        }
        sqlparser::ast::Expr::Substring { expr, substring_from, substring_for, .. } => {
            expression_is_constant(expr)
                && optional_expression_is_constant(substring_from)
                && optional_expression_is_constant(substring_for)
        }
        sqlparser::ast::Expr::Trim { expr, trim_what, trim_characters, .. } => {
            expression_is_constant(expr)
                && optional_expression_is_constant(trim_what)
                && trim_characters.as_ref().is_none_or(|characters| characters.iter().all(expression_is_constant))
        }
        sqlparser::ast::Expr::Overlay { expr, overlay_what, overlay_from, overlay_for } => {
            expression_is_constant(expr)
                && expression_is_constant(overlay_what)
                && expression_is_constant(overlay_from)
                && optional_expression_is_constant(overlay_for)
        }
        _ => false,
    }
}

fn function_arg_is_constant(arg: &sqlparser::ast::FunctionArg) -> bool {
    match arg {
        sqlparser::ast::FunctionArg::Unnamed(
            sqlparser::ast::FunctionArgExpr::Expr(expr),
        ) => expression_is_constant(expr),
        sqlparser::ast::FunctionArg::Named {
            arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
            ..
        } => expression_is_constant(expr),
        _ => false,
    }
}

/// Numeric type of a literal argument, used to keep SUM(DISTINCT literal)
/// aligned with the aggregate's SQL result type.
fn first_argument_numeric_literal_dtype(func: &sqlparser::ast::Function) -> Option<DataType> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) =
        func.args.first()?
    else {
        return None;
    };
    expression_numeric_literal_dtype(expr)
}

fn expression_numeric_literal_dtype(expr: &sqlparser::ast::Expr) -> Option<DataType> {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            if text.contains(['.', 'e', 'E']) {
                Some(DataType::Float64)
            } else {
                Some(DataType::Int64)
            }
        }
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::UnaryOp { expr: inner, .. } => {
            expression_numeric_literal_dtype(inner)
        }
        _ => None,
    }
}

fn first_argument_is_non_null_constant(func: &sqlparser::ast::Function) -> bool {
    func.args.first().is_some_and(|arg| match arg {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) => {
            expression_is_non_null_constant(expr)
        }
        _ => false,
    })
}

fn expression_is_non_null_constant(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null) => false,
        sqlparser::ast::Expr::Value(_) | sqlparser::ast::Expr::TypedString { .. } => true,
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::Cast { expr: inner, .. }
        | sqlparser::ast::Expr::UnaryOp { expr: inner, .. } => {
            expression_is_non_null_constant(inner)
        }
        sqlparser::ast::Expr::BinaryOp { left, right, .. } => {
            expression_is_non_null_constant(left) && expression_is_non_null_constant(right)
        }
        _ => false,
    }
}

fn expression_is_null_literal(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null) => true,
        sqlparser::ast::Expr::Nested(inner) => expression_is_null_literal(inner),
        sqlparser::ast::Expr::Cast { expr, .. } => expression_is_null_literal(expr),
        _ => false,
    }
}

/// Handle aggregate function translation
fn translate_function_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    args: &[Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match name {
        "COUNT_STAR" => {
            require_args(name, args, 0)?;
            Ok(len().cast(DataType::Int64))
        }
        "COUNT" | "COUNT_BIG" => {
            let wildcard = func.args.iter().any(|a| {
                matches!(
                    a,
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard)
                )
            });
            if !func.distinct || wildcard {
                require_args(name, args, 1)?;
            }
            if wildcard {
                // `len()` over a concat plan failed to collect (it tried to cast UInt32 to
                // UInt128); an explicit integer type also matches SQL's BIGINT count.
                Ok(len().cast(DataType::Int64))
            } else if func.distinct && args.len() > 1 {
                Ok(multi_column_distinct_count(args))
            } else if func.distinct && first_argument_is_non_null_constant(func) {
                // DISTINCT of a non-null constant is 1 when at least one row exists.
                Ok(when(len().eq(0))
                    .then(lit(0_i64))
                    .otherwise(lit(1_i64))
                    .cast(DataType::Int64))
            } else if !func.distinct && first_argument_is_non_null_constant(func) {
                // A non-null constant expression exists on every row; Polars counts
                // the scalar once. SQL counts rows.
                Ok(len().cast(DataType::Int64))
            } else if func.distinct && first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                Ok(when(present.and(len().gt(0)))
                    .then(lit(1_i64))
                    .otherwise(lit(0_i64))
                    .cast(DataType::Int64))
            } else if !func.distinct && first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                Ok(when(present)
                    .then(len().cast(DataType::Int64))
                    .otherwise(lit(0_i64))
                    .cast(DataType::Int64))
            } else if first_argument_is_null_literal(func) {
                Ok(lit(0_i64).cast(DataType::Int64))
            } else {
                // Non-wildcard COUNT also uses SQL's BIGINT type; Polars' `count()`
                // returns UInt32.
                Ok(translate_aggregate_operand(func, name, args)?
                    .count()
                    .cast(DataType::Int64))
            }
        }
        "COUNT_DISTINCT" | "APPROX_COUNT_DISTINCT" => {
            if args.len() > 1 {
                return Ok(multi_column_distinct_count(args));
            }
            if first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                return Ok(when(present.and(len().gt(0)))
                    .then(lit(1_i64))
                    .otherwise(lit(0_i64))
                    .cast(DataType::Int64));
            }
            Ok(translate_aggregate_operand(func, name, args)?
                .drop_nulls()
                .n_unique()
                .cast(DataType::Int64))
        }
        "PERCENTILE_DISC" => {
            // The first value whose cumulative share reaches p: the ceil(p * n)-th
            // smallest non-NULL value (the smallest when p is 0).
            // An optional third argument TRUE reads the values in descending order.
            let descending = match func.args.get(2) {
                None => false,
                Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                    sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean(flag)),
                ))) if func.args.len() == 3 => *flag,
                Some(_) => {
                    return Err(ExpressionError::InvalidArgumentCount {
                        function: name.to_string(),
                        expected: 2,
                        actual: args.len(),
                    });
                }
            };
            let order = SortOptions::default().with_order_descending(descending);
            let values = translate_aggregate_operand(func, name, &args[..1])?.drop_nulls().sort(order);
            let count = values.clone().count().cast(DataType::Float64);
            let rank = (args[1].clone().cast(DataType::Float64) * count.clone()).ceil() - lit(1.0);
            let index = when(rank.clone().lt(lit(0.0)))
                .then(lit(0.0))
                .when(rank.clone().gt(count.clone() - lit(1.0)))
                .then(count.clone() - lit(1.0))
                .otherwise(rank)
                .cast(DataType::Int64);
            // An empty group has no index to read; list access yields NULL there.
            Ok(values.implode(true).list().get(index, true))
        }
        "QUANTILE" => {
            require_args(name, args, 2)?;
            let literal_position = match function_argument_expr(func, 1) {
                Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _))) => text.parse::<f64>().ok(),
                Some(sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Minus, expr }) => {
                    match expr.as_ref() {
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
                            text.parse::<f64>().ok().map(|position| -position)
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(position) = literal_position {
                if !(-1.0..=1.0).contains(&position) {
                    return Err(ExpressionError::UnsupportedOperation(
                        "QUANTILE parameter must be between -1 and 1".to_string(),
                    ));
                }
            }
            let values = translate_aggregate_operand(func, name, &args[..1])?.drop_nulls();
            let count = values.clone().count().cast(DataType::Float64);
            let position = args[1].clone().cast(DataType::Float64);
            let negative = position.clone().lt(lit(0.0));
            let magnitude = when(negative.clone())
                .then(-position.clone())
                .otherwise(position.clone());
            let ascending = (magnitude.clone() * count.clone()).ceil() - lit(1.0);
            let descending = count.clone() - (magnitude * count.clone()).ceil();
            let rank = when(negative).then(descending).otherwise(ascending);
            let index = when(rank.clone().lt(lit(0.0)))
                .then(lit(0.0))
                .when(rank.clone().gt(count.clone() - lit(1.0)))
                .then(count.clone() - lit(1.0))
                .otherwise(rank)
                .cast(DataType::Int64);
            Ok(values.sort(SortOptions::default()).implode(true).list().get(index, true))
        }
        "PERCENTILE" | "PERCENTILE_CONT" => {
            require_args(name, args, 2)?;
            let operand = translate_aggregate_operand(func, name, &args[..1])?;
            let result = operand.quantile(args[1].clone(), QuantileMethod::Linear);
            if first_argument_is_constant_expression(func) {
                return Ok(when(len().eq(0)).then(lit(NULL)).otherwise(result));
            }
            Ok(result)
        }
        "QUARTILE" => {
            require_args(name, args, 2)?;
            // QUARTILE.INC convention: 0 = minimum, 1 = Q1, 2 = median,
            // 3 = Q3, 4 = maximum.
            let probability = args[1].clone().cast(DataType::Float64) / lit(4.0);
            let operand = translate_aggregate_operand(func, name, &args[..1])?;
            let result = operand.quantile(probability, QuantileMethod::Linear);
            if first_argument_is_constant_expression(func) {
                return Ok(when(len().eq(0)).then(lit(NULL)).otherwise(result));
            }
            Ok(result)
        }
        "COUNT_NULL" => {
            require_args(name, args, 1)?;
            if first_argument_is_null_literal(func) {
                return Ok(len().cast(DataType::Int64));
            }
            if first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                return Ok(when(present)
                    .then(lit(0_i64))
                    .otherwise(len().cast(DataType::Int64))
                    .cast(DataType::Int64));
            }
            Ok(translate_aggregate_operand(func, name, args)?
                .null_count()
                .cast(DataType::Int64))
        }
        "NULL_RATE" => {
            require_args(name, args, 1)?;
            if first_argument_is_null_literal(func) {
                let row_count = len().cast(DataType::Float64);
                return Ok(when(row_count.eq(0.0))
                    .then(lit(NULL))
                    .otherwise(lit(1.0)));
            }
            if first_argument_is_constant_expression(func) {
                let present = args[0].clone().is_not_null();
                let rows = len().cast(DataType::Float64);
                return Ok(when(rows.eq(0.0))
                    .then(lit(NULL))
                    .otherwise(when(present).then(lit(0.0)).otherwise(lit(1.0))));
            }
            let null_count = translate_aggregate_operand(func, name, args)?
                .null_count()
                .cast(DataType::Float64);
            let row_count = len().cast(DataType::Float64);
            Ok(when(row_count.clone().eq(0.0))
                .then(lit(NULL))
                .otherwise(null_count / row_count))
        }
        "CORR" => {
            require_args(name, args, 2)?;
            let distinct_args = if func.distinct {
                let pairs = non_null_argument_tuples(args).unique_stable();
                Some([
                    pairs.clone().struct_().field_by_name("v0"),
                    pairs.struct_().field_by_name("v1"),
                ])
            } else {
                None
            };
            let args = distinct_args.as_ref().map_or(args, |pairs| pairs.as_slice());
            let valid_pairs = paired_value_count(args)?;
            let paired_left = when(args[1].clone().is_not_null())
                .then(args[0].clone()).otherwise(lit(NULL));
            let paired_right = when(args[0].clone().is_not_null())
                .then(args[1].clone()).otherwise(lit(NULL));
            let zero_variance = paired_left.std(1).fill_null(0.0).eq(0.0)
                .or(paired_right.std(1).fill_null(0.0).eq(0.0));
            Ok(when(valid_pairs.lt(2).or(zero_variance))
                .then(lit(NULL))
                .otherwise(polars_lazy::dsl::pearson_corr(
                    args[0].clone(),
                    args[1].clone(),
                )))
        }
        "COVAR" => translate_covariance(func, args),
        "STRING_AGG" => {
            require_args(name, args, 2)?;
            let Some(separator) = string_agg_separator(func)? else {
                return null_string_aggregate(func, &args[0], now_utc);
            };
            if let Some(joined) = constant_string_aggregate(func, &args[0], &separator, now_utc)? {
                return Ok(joined);
            }
            let operand = string_aggregate_operand(func, args[0].clone(), now_utc)?;
            let joined = operand.clone().str().join(&separator, true);
            Ok(when(operand.count().eq(0))
                .then(lit(NULL))
                .otherwise(joined))
        }
        "ANY_VALUE" => {
            // Some non-NULL value of the group, as in PostgreSQL 16, DuckDB, and BigQuery;
            // NULL only when every value is NULL.
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(when(len().eq(0))
                .then(lit(NULL))
                .otherwise(operand.drop_nulls().first()))
        }
        // DuckDB's FIRST / LAST: the group's first or last value in input order, or in
        // `FIRST(x ORDER BY k)` order, NULL included.
        "FIRST" | "LAST" => {
            require_args(name, args, 1)?;
            let operand = sort_by_order_by(translate_aggregate_operand(func, name, args)?, &func.order_by, now_utc, None)?;
            let value = if name == "FIRST" { operand.first() } else { operand.last() };
            Ok(when(len().eq(0)).then(lit(NULL)).otherwise(value))
        }
        // Population covariance over complete pairs: the sum of deviation products over n.
        "COVAR_POP" => {
            require_args(name, args, 2)?;
            let products = regression_aggregate("REGR_SXY", args[0].clone(), args[1].clone());
            let pairs = regression_aggregate("REGR_COUNT", args[0].clone(), args[1].clone());
            Ok(when(pairs.clone().eq(lit(0_i64))).then(lit(NULL).cast(DataType::Float64)).otherwise(products / pairs.cast(DataType::Float64)))
        }
        "GROUP_CONCAT" | "LISTAGG" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let separator = if func.args.len() == 1 {
                Some(",".to_string())
            } else {
                string_agg_separator(func)?
            };
            let Some(separator) = separator else {
                return null_string_aggregate(func, &args[0], now_utc);
            };
            if let Some(joined) = constant_string_aggregate(func, &args[0], &separator, now_utc)? {
                return Ok(joined);
            }
            let operand = string_aggregate_operand(func, args[0].clone(), now_utc)?;
            let joined = operand.clone().str().join(&separator, true);
            Ok(when(operand.count().eq(0)).then(lit(NULL)).otherwise(joined))
        }
        "LIST" => translate_array_agg(&list_call_as_array_agg(func, name)?, None, now_utc),
        "JSON_GROUP_ARRAY" => {
            let list = translate_array_agg(&list_call_as_array_agg(func, name)?, None, now_utc)?;
            Ok(list.map(
                |column| Ok(list_to_json(column.as_materialized_series())?.into_column()),
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "JSON_GROUP_OBJECT" => {
            require_args(name, args, 2)?;
            let pair = polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("k"),
                args[1].clone().alias("v"),
            ]);
            let pairs = pair.implode(true);
            Ok(pairs.map(
                |column| Ok(list_of_pairs_to_json(column.as_materialized_series())?.into_column()),
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        // `ARRAY_AGG(...) FILTER (...)` after the normalizer rewrite: the condition comes
        // first, then the aggregated operand; the filter drops rows instead of nulling them.
        "SEAGLASS_LIST_FILTER" => {
            let condition = function_argument_expr(func, 0).cloned().ok_or_else(|| {
                ExpressionError::UnsupportedOperation(
                    "ARRAY_AGG FILTER needs a filtering condition".to_string(),
                )
            })?;
            let operand = function_argument_expr(func, 1).cloned().ok_or_else(|| {
                ExpressionError::InvalidArgumentCount {
                    function: "ARRAY_AGG".to_string(),
                    expected: 1,
                    actual: 0,
                }
            })?;
            let array_agg = sqlparser::ast::ArrayAgg {
                distinct: func.distinct,
                expr: Box::new(operand),
                order_by: (!func.order_by.is_empty()).then(|| func.order_by.clone()),
                limit: None,
                within_group: false,
            };
            translate_array_agg(&array_agg, Some(&condition), now_utc)
        }
        "MAX_BY" | "MIN_BY" | "ARG_MAX" | "ARG_MIN" => {
            // The value from the row with the largest (smallest) key; rows with a
            // NULL key or a NULL value are skipped, as in DuckDB, and no such row gives NULL.
            require_args(name, args, 2)?;
            let (value, key) = (args[0].clone(), args[1].clone());
            let keyed = key.clone().is_not_null().and(value.clone().is_not_null());
            let key = key.filter(keyed.clone());
            let at = if matches!(name, "MAX_BY" | "ARG_MAX") { key.arg_max() } else { key.arg_min() };
            Ok(when(keyed.clone().sum().gt(lit(0)))
                .then(value.filter(keyed).gather(at, false).first())
                .otherwise(lit(NULL)))
        }
        "ARG_MAX_NULL" | "ARG_MIN_NULL" | "ARG_MAX_NULLS_LAST" | "ARG_MIN_NULLS_LAST" => {
            // These allow a NULL argument value, but still order by the key. The
            // nulls-last forms fall back to the first input value when every key is NULL.
            require_args(name, args, 2)?;
            let (value, key) = (args[0].clone(), args[1].clone());
            let keyed = key.clone().is_not_null();
            let order_key = key.filter(keyed.clone());
            let at = if matches!(name, "ARG_MAX_NULL" | "ARG_MAX_NULLS_LAST") {
                order_key.arg_max()
            } else {
                order_key.arg_min()
            };
            let selected = when(keyed.clone().sum().gt(lit(0)))
                .then(value.clone().filter(keyed.clone()).gather(at, false).first())
                .otherwise(lit(NULL));
            Ok(if matches!(name, "ARG_MAX_NULLS_LAST" | "ARG_MIN_NULLS_LAST") {
                when(keyed.sum().gt(lit(0)))
                    .then(selected)
                    .otherwise(when(len().gt(0)).then(value.first()).otherwise(lit(NULL)))
            } else {
                selected
            })
        }
        "BOOL_AND" | "EVERY" | "BOOL_OR" => {
            require_args(name, args, 1)?;
            let operand = args[0].clone().drop_nulls();
            let result = if name == "BOOL_AND" || name == "EVERY" { operand.clone().all(true) }
                else { operand.clone().any(true) };
            // A scalar operand can have count one even when FROM supplies no rows.
            Ok(when(operand.count().eq(0).or(len().eq(0)))
                .then(lit(NULL))
                .otherwise(result))
        }
        "COUNT_IF" => {
            require_args(name, args, 1)?;
            let predicate = boolean_predicate_input(args[0].clone());
            if first_argument_is_constant_expression(func) {
                return Ok(when(len().eq(0))
                    .then(lit(NULL).cast(DataType::Int64))
                    .otherwise(predicate.cast(DataType::Int64) * len().cast(DataType::Int64)));
            }
            let count = predicate.clone().count();
            let sum = predicate.cast(DataType::Int64).sum();
            Ok(when(count.eq(0))
                .then(lit(NULL).cast(DataType::Int64))
                .otherwise(sum))
        }
        "SUM" => {
            require_args(name, args, 1)?;
            // A non-null constant exists on every row; multiplying by the row count
            // avoids Polars' scalar sum path, which panics for a constant operand.
            if func.distinct && first_argument_is_constant_expression(func) {
                let value = match first_argument_numeric_literal_dtype(func) {
                    Some(dtype) => args[0].clone().cast(dtype),
                    None => args[0].clone(),
                };
                let value = narrow_sum_result(widen_integer_sum(value));
                return Ok(when(len().eq(0)).then(lit(NULL)).otherwise(value));
            }
            if !func.distinct && first_argument_is_constant_expression(func) {
                let total = widen_integer_sum(args[0].clone()) * len().cast(DataType::Int64);
                return Ok(when(len().eq(0)).then(lit(NULL)).otherwise(narrow_sum_result(total)));
            }
            // Polars returns 0 for SUM over no rows (or only nulls); SQL returns NULL.
            // Narrow integer summands are accumulated in Int128 so an i64 sum cannot
            // wrap, then narrowed back to BIGINT with an explicit overflow error.
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(when(operand.clone().count().eq(0))
                .then(lit(NULL))
                .otherwise(narrow_sum_result(widen_integer_sum(operand).sum())))
        }
        "PRODUCT" => {
            // A DOUBLE result, as in DuckDB, so large integer products cannot wrap.
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?.cast(DataType::Float64);
            Ok(when(operand.clone().count().eq(0)).then(lit(NULL)).otherwise(operand.product()))
        }
        "REGR_SLOPE" | "REGR_INTERCEPT" | "REGR_COUNT" | "REGR_R2" | "REGR_AVGX" | "REGR_AVGY" | "REGR_SXX" | "REGR_SYY" | "REGR_SXY" => {
            require_args(name, args, 2)?;
            Ok(regression_aggregate(name, args[0].clone(), args[1].clone()))
        }
        "BIT_AND" | "BIT_OR" | "BIT_XOR" => {
            // Over the non-NULL integers; NULL when there are none.
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?.drop_nulls();
            let folded = match name {
                "BIT_AND" => operand.clone().bitwise_and(),
                "BIT_OR" => operand.clone().bitwise_or(),
                _ => operand.clone().bitwise_xor(),
            };
            Ok(when(operand.count().eq(0)).then(lit(NULL)).otherwise(folded))
        }
        "ENTROPY" => {
            // Shannon entropy in bits of the non-NULL values' distribution, as DuckDB's
            // ENTROPY: -sum(p * log2(p)) over each distinct value's share p.
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?.drop_nulls();
            let counts = operand.clone().unique_counts().cast(DataType::Float64);
            let share = counts.clone() / counts.sum();
            // -p * log2(p) per distinct value; Polars' `log` needs a feature this crate omits.
            let term = share.map(
                |column| Ok(column.f64()?.apply_values(|p| -p * p.log2()).into_column()),
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            );
            let entropy = term.sum();
            // No values: DuckDB returns 0.
            Ok(when(operand.count().eq(0)).then(lit(0.0)).otherwise(entropy))
        }
        "SKEWNESS" | "KURTOSIS" => {
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?.cast(DataType::Float64);
            Ok(sample_moment_statistic(operand, name == "KURTOSIS"))
        }
        "KURTOSIS_POP" => {
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?.cast(DataType::Float64);
            Ok(population_kurtosis(operand))
        }
        "AVG" | "MIN" | "MAX" | "MEDIAN" | "MODE" => {
            require_args(name, args, 1)?;
            if first_argument_is_constant_expression(func) {
                let value = match name {
                    "AVG" => args[0].clone().mean(),
                    "MEDIAN" => args[0].clone().median(),
                    _ => args[0].clone(),
                };
                return Ok(when(len().eq(0))
                    .then(lit(NULL))
                    .otherwise(value));
            }
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(match name {
                "AVG" => operand.mean(),
                "MIN" => operand.min(),
                "MAX" => operand.max(),
                "MEDIAN" => operand.median(),
                "MODE" => operand.drop_nulls().mode(true).first(),
                _ => return Err(ExpressionError::UnknownFunction(name.to_string())),
            })
        }
        // `STDDEV` and `VARIANCE` are the sample statistics; the `_POP` forms
        // divide by the row count instead of the row count minus one.
        "STDDEV" | "STDDEV_SAMP" | "VARIANCE" | "VAR_SAMP" => {
            require_args(name, args, 1)?;
            if first_argument_is_constant_expression(func) {
                // DISTINCT leaves at most one value, regardless of input rows.
                let count = if func.distinct {
                    len().clip_max(lit(1_u32))
                } else {
                    len()
                };
                // Two representatives preserve native dtype and NaN/infinity behavior
                // without expanding a scalar to the input/group row count.
                let operand = args[0].clone().map(Ok, |_, field| materialized_output_field(field));
                let operand = operand.clone().append(operand, false);
                let result = if matches!(name, "STDDEV" | "STDDEV_SAMP") {
                    operand.std(1)
                } else {
                    operand.var(1)
                };
                return Ok(when(args[0].clone().is_not_null().and(count.gt(1)))
                    .then(result)
                    .otherwise(lit(NULL)));
            }
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(if matches!(name, "STDDEV" | "STDDEV_SAMP") {
                operand.std(1)
            } else {
                operand.var(1)
            })
        }
        "STDDEV_POP" | "VAR_POP" => {
            require_args(name, args, 1)?;
            if first_argument_is_constant_expression(func) {
                let result = if name == "STDDEV_POP" {
                    args[0].clone().std(0)
                } else {
                    args[0].clone().var(0)
                };
                return Ok(when(args[0].clone().is_not_null().and(len().gt(0)))
                    .then(result)
                    .otherwise(lit(NULL)));
            }
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(if name == "STDDEV_POP" {
                operand.std(0)
            } else {
                operand.var(0)
            })
        }
        "SEM" => {
            require_args(name, args, 1)?;
            if first_argument_is_constant_expression(func) {
                let count = if func.distinct {
                    len().clip_max(lit(1_u32))
                } else {
                    len()
                };
                return Ok(when(args[0].clone().is_not_null().and(count.gt(0)))
                    .then(lit(0.0))
                    .otherwise(lit(NULL).cast(DataType::Float64)));
            }
            let operand = translate_aggregate_operand(func, name, args)?;
            let count = operand.clone().count().cast(DataType::Float64);
            Ok(when(count.clone().eq(0.0))
                .then(lit(NULL).cast(DataType::Float64))
                .otherwise(operand.std(0) / count.sqrt()))
        }
        "MAD" => {
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?;
            Ok(operand.drop_nulls().implode(true).map(
                mad_column,
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "FSUM" | "FAVG" => {
            require_args(name, args, 1)?;
            let operand = translate_aggregate_operand(func, name, args)?;
            let mean = name == "FAVG";
            Ok(operand.drop_nulls().implode(true).map(
                move |column| compensated_column(column, mean),
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Form argument tuples, excluding a row when any argument is NULL.
fn non_null_argument_tuples(args: &[Expr]) -> Expr {
    let valid = args.iter()
        .map(|expr| expr.clone().is_not_null())
        .reduce(|left, right| left.and(right))
        .unwrap_or_else(|| lit(true));
    let key = polars_lazy::dsl::as_struct(
        args.iter().enumerate()
            .map(|(index, expr)| expr.clone().alias(format!("v{index}")))
            .collect(),
    );
    key.filter(valid)
}

/// Count distinct argument tuples only when every argument value is non-NULL.
fn multi_column_distinct_count(args: &[Expr]) -> Expr {
    // A struct made entirely from scalars can still have length one on empty FROM.
    when(len().eq(0))
        .then(lit(0_i64))
        .otherwise(non_null_argument_tuples(args).n_unique().cast(DataType::Int64))
}

/// Number of rows where both aggregate operands are non-null.
fn paired_value_count(args: &[Expr]) -> Result<Expr> {
    require_args("paired aggregate", args, 2)?;
    Ok(args[0]
        .clone()
        .is_not_null()
        .and(args[1].clone().is_not_null())
        .cast(DataType::Int64)
        .sum())
}

/// Sample covariance needs two actual pairs, even when both operands are scalars.
fn translate_covariance(func: &sqlparser::ast::Function, args: &[Expr]) -> Result<Expr> {
    require_args("COVAR", args, 2)?;
    let constant = func.args.iter().all(function_arg_is_constant);
    if func.distinct && !constant {
        let pairs = non_null_argument_tuples(args).unique_stable();
        let valid_pairs = pairs.clone().len();
        let left = pairs.clone().struct_().field_by_name("v0");
        let right = pairs.struct_().field_by_name("v1");
        return Ok(when(valid_pairs.lt(2))
            .then(lit(NULL))
            .otherwise(polars_lazy::dsl::cov(left, right, 1)));
    }
    let valid_pairs = if constant {
        let rows = if func.distinct {
            len().clip_max(lit(1_u32))
        } else {
            len()
        };
        let present = args[0].clone().is_not_null().and(args[1].clone().is_not_null());
        when(present).then(rows.cast(DataType::Int64)).otherwise(lit(0_i64))
    } else {
        paired_value_count(args)?
    };
    // Two representative pairs preserve the native sample kernel's casts,
    // output dtype and non-finite handling without expanding to the input size.
    let (left, right) = if constant {
        let left = args[0].clone().map(Ok, |_, field| materialized_output_field(field));
        let right = args[1].clone().map(Ok, |_, field| materialized_output_field(field));
        (left.clone().append(left, false), right.clone().append(right, false))
    } else {
        (args[0].clone(), args[1].clone())
    };
    Ok(when(valid_pairs.lt(2))
        .then(lit(NULL))
        .otherwise(polars_lazy::dsl::cov(left, right, 1)))
}


/// Check if function name is a string-distance helper.
fn translate_function_is_fuzzy(name: &str) -> bool {
    matches!(
        name,
        "LEVENSHTEIN" | "EDITDIST3" | "SIMILARITY_SCORE" | "FUZZY_MATCH" | "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY" | "DAMERAU_LEVENSHTEIN"
            | "HAMMING" | "MISMATCHES" | "JACCARD"
    )
}

/// Handle string-distance helpers. Pair values through a struct so both
/// columns are read row by row without concatenating them through a delimiter.
fn translate_function_fuzzy(name: &str, args: &[Expr]) -> Result<Expr> {
    match name {
        "LEVENSHTEIN" => {
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("left"),
                args[1].clone().alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let struct_chunked = column.struct_()?;
                    let left = struct_chunked.field_by_name("left")?;
                    let right = struct_chunked.field_by_name("right")?;
                    if !left.dtype().is_string() || !right.dtype().is_string() {
                        return Ok(
                            Int64Chunked::full_null(name, column.len()).into_column()
                        );
                    }
                    let left = left.str()?;
                    let right = right.str()?;
                    let values = left
                        .iter()
                        .zip(right.iter())
                        .map(|(left, right)| match (left, right) {
                            (Some(left), Some(right)) => Some(levenshtein(left, right)),
                            _ => None,
                        });
                    Ok(Int64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "EDITDIST3" => {
            // DuckDB's editdist3 measures Levenshtein distance over UTF-8 bytes, so a
            // multibyte character costs its byte length.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("left"),
                args[1].clone().alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let left = pair.field_by_name("left")?;
                    let right = pair.field_by_name("right")?;
                    if !left.dtype().is_string() || !right.dtype().is_string() {
                        return Ok(Int64Chunked::full_null(name, column.len()).into_column());
                    }
                    let values = left.str()?.iter().zip(right.str()?.iter()).map(|pair| match pair {
                        (Some(left), Some(right)) => Some(levenshtein_bytes(left, right)),
                        _ => None,
                    });
                    Ok(Int64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "DAMERAU_LEVENSHTEIN" => {
            // Unrestricted Damerau-Levenshtein, as DuckDB; NULL when either side is NULL.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().cast(DataType::String).alias("left"),
                args[1].clone().cast(DataType::String).alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let left = pair.field_by_name("left")?;
                    let right = pair.field_by_name("right")?;
                    let values = left.str()?.iter().zip(right.str()?.iter()).map(|pair| match pair {
                        (Some(left), Some(right)) => i64::try_from(strsim::damerau_levenshtein(left, right)).ok(),
                        _ => None,
                    });
                    Ok(Int64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "HAMMING" | "MISMATCHES" => {
            // Byte-wise Hamming distance; both strings must be non-empty and the same
            // byte length (DuckDB's rule), NULL when either side is NULL.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().cast(DataType::String).alias("left"),
                args[1].clone().cast(DataType::String).alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let left = pair.field_by_name("left")?;
                    let right = pair.field_by_name("right")?;
                    let mut out: Vec<Option<i64>> = Vec::with_capacity(column.len());
                    for (left, right) in left.str()?.iter().zip(right.str()?.iter()) {
                        match (left, right) {
                            (Some(left), Some(right)) => {
                                if left.is_empty() || right.is_empty() {
                                    return Err(PolarsError::ComputeError(
                                        "Mismatch Function: Strings must be of length > 0!".into(),
                                    ));
                                }
                                if left.len() != right.len() {
                                    return Err(PolarsError::ComputeError(
                                        "Mismatch Function: Strings must be of equal length!".into(),
                                    ));
                                }
                                out.push(Some(
                                    left.bytes().zip(right.bytes()).filter(|(left, right)| left != right).count()
                                        as i64,
                                ));
                            }
                            _ => out.push(None),
                        }
                    }
                    Ok(Int64Chunked::from_iter_options(name, out.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "JACCARD" => {
            // Jaccard similarity of the strings' distinct character sets; an empty
            // argument is refused, NULL when either side is NULL.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().cast(DataType::String).alias("left"),
                args[1].clone().cast(DataType::String).alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let left = pair.field_by_name("left")?;
                    let right = pair.field_by_name("right")?;
                    let mut out: Vec<Option<f64>> = Vec::with_capacity(column.len());
                    for (left, right) in left.str()?.iter().zip(right.str()?.iter()) {
                        match (left, right) {
                            (Some(left), Some(right)) => {
                                if left.is_empty() || right.is_empty() {
                                    return Err(PolarsError::ComputeError(
                                        "Jaccard Function: An argument too short!".into(),
                                    ));
                                }
                                let left: std::collections::HashSet<char> = left.chars().collect();
                                let right: std::collections::HashSet<char> = right.chars().collect();
                                let intersection = left.intersection(&right).count() as f64;
                                let union = left.union(&right).count() as f64;
                                out.push(Some(intersection / union));
                            }
                            _ => out.push(None),
                        }
                    }
                    Ok(Float64Chunked::from_iter_options(name, out.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY" => {
            // Jaro(-Winkler) similarity in [0, 1]; NULL when either side is NULL.
            require_args(name, args, 2)?;
            let winkler = name == "JARO_WINKLER_SIMILARITY";
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().cast(DataType::String).alias("left"),
                args[1].clone().cast(DataType::String).alias("right"),
            ])
            .map(
                move |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let left = pair.field_by_name("left")?;
                    let right = pair.field_by_name("right")?;
                    let values = left.str()?.iter().zip(right.str()?.iter()).map(|pair| match pair {
                        (Some(left), Some(right)) => {
                            Some(crate::adapters::jaro_similarity(left, right, winkler))
                        }
                        _ => None,
                    });
                    Ok(Float64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "SIMILARITY_SCORE" => {
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("left"),
                args[1].clone().alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let struct_chunked = column.struct_()?;
                    let left = struct_chunked.field_by_name("left")?;
                    let right = struct_chunked.field_by_name("right")?;
                    if !left.dtype().is_string() || !right.dtype().is_string() {
                        return Ok(
                            Float64Chunked::full_null(name, column.len()).into_column()
                        );
                    }
                    let left = left.str()?;
                    let right = right.str()?;
                    let values = left
                        .iter()
                        .zip(right.iter())
                        .map(|(left, right)| match (left, right) {
                            (Some(left), Some(right)) => {
                                let longest = left.chars().count().max(right.chars().count());
                                Some(if longest == 0 {
                                    1.0
                                } else {
                                    1.0 - levenshtein(left, right) as f64 / longest as f64
                                })
                            }
                            _ => None,
                        });
                    Ok(Float64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "FUZZY_MATCH" => {
            const MIN_SIMILARITY: f64 = 0.8;
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().alias("left"),
                args[1].clone().alias("right"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let struct_chunked = column.struct_()?;
                    let left = struct_chunked.field_by_name("left")?;
                    let right = struct_chunked.field_by_name("right")?;
                    if !left.dtype().is_string() || !right.dtype().is_string() {
                        return Ok(BooleanChunked::from_iter_options(
                            name,
                            std::iter::repeat_n(Some(false), column.len()),
                        )
                        .into_column());
                    }
                    let left = left.str()?;
                    let right = right.str()?;
                    let values = left
                        .iter()
                        .zip(right.iter())
                        .map(|(left, right)| match (left, right) {
                            (Some(left), Some(right)) => {
                                let left_len = left.chars().count();
                                let right_len = right.chars().count();
                                let longest = left_len.max(right_len);
                                Some(if longest == 0 {
                                    true
                                } else if left_len != right_len
                                    // Every excess character requires an edit, even in the best alignment.
                                    && (1.0 - left_len.abs_diff(right_len) as f64 / longest as f64) < MIN_SIMILARITY
                                {
                                    false
                                } else {
                                    1.0 - levenshtein(left, right) as f64 / longest as f64 >= MIN_SIMILARITY
                                })
                            }
                            _ => Some(false),
                        });
                    Ok(BooleanChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
            ))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Character-level Levenshtein distance, trimming equal affixes before sizing the shorter row.
/// DuckDB's `LIST_SELECT` (indices) and `LIST_WHERE` (Boolean mask): the second
/// list is applied position by position; out-of-range SELECT indices become NULL.
fn list_select_or_where(values: Expr, other: Expr, by_mask: bool) -> Expr {
    let other = nullable_list_input(other)
        .list()
        .eval(polars_lazy::dsl::element().cast(if by_mask { DataType::Boolean } else { DataType::Int64 }));
    nullable_list_input(values).map_many(
        move |columns| {
            use polars_core::utils::arrow::array::ValueSize;
            let lists = columns[0].list()?;
            let others = columns[1].list()?;
            let length = if lists.len() == 1 { others.len() } else { lists.len() };
            if others.len() != length && others.len() != 1 {
                return Err(PolarsError::ShapeMismatch(
                    "LIST_SELECT/LIST_WHERE arguments must have matching lengths or be scalar".into(),
                ));
            }
            let inner = lists.inner_dtype().clone();
            if lists.null_count() == lists.len() || others.null_count() == others.len() {
                return Ok(Column::new_scalar(
                    lists.name().clone(),
                    Scalar::null(DataType::List(Box::new(inner))),
                    length,
                ));
            }
            let name = lists.name().clone();
            let mut output = polars_core::chunked_array::builder::get_list_builder(
                &inner,
                lists.get_values_size().max(length),
                length,
                name.clone(),
            );
            let list_scalar = lists.len() == 1;
            let other_scalar = others.len() == 1;
            for index in 0..length {
                let list = if list_scalar { lists.get_as_series(0) } else { lists.get_as_series(index) };
                let other = if other_scalar { others.get_as_series(0) } else { others.get_as_series(index) };
                let (Some(list), Some(other)) = (list, other) else {
                    output.append_null();
                    continue;
                };
                let mut selected = Vec::new();
                if by_mask {
                    for (position, flag) in other.bool()?.iter().enumerate() {
                        let Some(flag) = flag else {
                            return Err(PolarsError::ComputeError(
                                "NULLs are not allowed as list elements in the second input parameter.".into(),
                            ));
                        };
                        if flag && position < list.len() {
                            selected.push(list.get(position)?);
                        }
                    }
                } else {
                    for index in other.i64()?.iter() {
                        let Some(index) = index else {
                            return Err(PolarsError::ComputeError(
                                "NULLs are not allowed as list elements in the second input parameter.".into(),
                            ));
                        };
                        let position = usize::try_from(index).ok().and_then(|index| index.checked_sub(1));
                        match position {
                            Some(position) if position < list.len() => selected.push(list.get(position)?),
                            _ => selected.push(AnyValue::Null),
                        }
                    }
                }
                let selected = if selected.is_empty() {
                    Series::new_empty(PlSmallStr::EMPTY, &inner)
                } else {
                    Series::from_any_values(PlSmallStr::EMPTY, &selected, true)?.cast(&inner)?
                };
                output.append_opt_series(Some(&selected))?;
            }
            Ok(output.finish().into_column())
        },
        &[other],
        |_, fields| {
            let inner = match fields[0].dtype() {
                DataType::List(inner) => inner.as_ref().clone(),
                other => other.clone(),
            };
            Ok(Field::new(
                fields[0].name().clone(),
                DataType::List(Box::new(inner)),
            ))
        },
    )
}

pub(crate) const DUCKDB_NULL_HASH: u64 = 0xbf58476d1ce4e5b9;

fn duckdb_murmur64(mut value: u64) -> u64 {
    value ^= value >> 32;
    value = value.wrapping_mul(0xd6e8feb86659fd93);
    value ^= value >> 32;
    value = value.wrapping_mul(0xd6e8feb86659fd93);
    value ^= value >> 32;
    value
}

pub(crate) fn duckdb_combine_hash(left: u64, right: u64) -> u64 {
    let mixed = left ^ (left >> 32);
    mixed.wrapping_mul(0xd6e8feb86659fd93) ^ right
}

fn duckdb_hash_bytes(bytes: &[u8]) -> u64 {
    let length = bytes.len() as u64;
    let mut hash = 0xe17a1465_u64 ^ length.wrapping_mul(0xc6a4a7935bd1e995);
    let remainder = bytes.len() & 7;
    let (chunks, _) = bytes[..bytes.len() - remainder].as_chunks::<8>();
    for chunk in chunks {
        hash ^= u64::from_le_bytes(*chunk);
        hash = hash.wrapping_mul(0xd6e8feb86659fd93);
    }
    if remainder != 0 {
        let mut tail = [0_u8; 8];
        tail[..remainder].copy_from_slice(&bytes[bytes.len() - remainder..]);
        hash ^= u64::from_le_bytes(tail);
        hash = hash.wrapping_mul(0xd6e8feb86659fd93);
    }
    duckdb_murmur64(hash)
}

fn duckdb_hash_u128(bits: u128) -> u64 {
    duckdb_murmur64(bits as u64) ^ duckdb_murmur64((bits >> 64) as u64)
}

pub(crate) fn duckdb_hash_value(value: &AnyValue<'_>) -> PolarsResult<u64> {
    Ok(match value {
        AnyValue::Null => DUCKDB_NULL_HASH,
        AnyValue::Boolean(value) => duckdb_murmur64(u64::from(*value)),
        AnyValue::Int8(value) => duckdb_murmur64(u64::from(*value as u8)),
        AnyValue::Int16(value) => duckdb_murmur64(u64::from(*value as u16)),
        AnyValue::Int32(value) => duckdb_murmur64(u64::from(*value as u32)),
        AnyValue::Int64(value) => duckdb_murmur64(*value as u64),
        AnyValue::UInt8(value) => duckdb_murmur64(u64::from(*value)),
        AnyValue::UInt16(value) => duckdb_murmur64(u64::from(*value)),
        AnyValue::UInt32(value) => duckdb_murmur64(u64::from(*value)),
        AnyValue::UInt64(value) => duckdb_murmur64(*value),
        AnyValue::Int128(value) => duckdb_hash_u128(*value as u128),
        AnyValue::UInt128(value) => duckdb_hash_u128(*value),
        AnyValue::Float32(value) => {
            let value = if *value == 0.0 { 0.0 } else if value.is_nan() { f32::NAN } else { *value };
            duckdb_murmur64(u64::from(value.to_bits()))
        }
        AnyValue::Float64(value) => {
            let value = if *value == 0.0 { 0.0 } else if value.is_nan() { f64::NAN } else { *value };
            duckdb_murmur64(value.to_bits())
        }
        AnyValue::String(value) => duckdb_hash_bytes(value.as_bytes()),
        AnyValue::StringOwned(value) => duckdb_hash_bytes(value.as_str().as_bytes()),
        AnyValue::Binary(value) => duckdb_hash_bytes(value),
        AnyValue::BinaryOwned(value) => duckdb_hash_bytes(value),
        AnyValue::Date(days) => duckdb_murmur64(u64::from(*days as u32)),
        AnyValue::Time(nanoseconds) => duckdb_murmur64((nanoseconds / 1_000) as u64),
        AnyValue::Datetime(value, unit, _) | AnyValue::DatetimeOwned(value, unit, _) => {
            let micros = match unit {
                TimeUnit::Milliseconds => value.saturating_mul(1_000),
                TimeUnit::Microseconds => *value,
                TimeUnit::Nanoseconds => value / 1_000,
            };
            duckdb_murmur64(micros as u64)
        }
        AnyValue::List(series) | AnyValue::Array(series, _) => {
            if series.is_empty() {
                DUCKDB_NULL_HASH
            } else {
                let mut hash = 0_u64;
                for item in series.iter() {
                    hash = duckdb_combine_hash(hash, duckdb_hash_value(&item)?);
                }
                hash
            }
        }
        AnyValue::Decimal(unscaled, precision, _) => {
            if *precision <= 9 {
                duckdb_murmur64(u64::from(*unscaled as i32 as u32))
            } else if *precision <= 18 {
                duckdb_murmur64(*unscaled as i64 as u64)
            } else {
                duckdb_hash_u128(*unscaled as u128)
            }
        }
        other => {
            return Err(PolarsError::ComputeError(
                format!("HASH does not support {} values", other.dtype()).into(),
            ))
        }
    })
}

fn any_integer(value: &AnyValue<'_>) -> Option<i64> {
    match value {
        AnyValue::Int8(v) => Some(i64::from(*v)),
        AnyValue::Int16(v) => Some(i64::from(*v)),
        AnyValue::Int32(v) => Some(i64::from(*v)),
        AnyValue::Int64(v) => Some(*v),
        AnyValue::UInt8(v) => Some(i64::from(*v)),
        AnyValue::UInt16(v) => Some(i64::from(*v)),
        AnyValue::UInt32(v) => Some(i64::from(*v)),
        AnyValue::UInt64(v) => i64::try_from(*v).ok(),
        _ => None,
    }
}

fn any_float(value: &AnyValue<'_>) -> Option<f64> {
    match value {
        AnyValue::Float32(v) => Some(f64::from(*v)),
        AnyValue::Float64(v) => Some(*v),
        AnyValue::Decimal(unscaled, _, scale) => {
            let divisor = 10_f64.powi(i32::try_from(*scale).ok()?);
            Some(*unscaled as f64 / divisor)
        }
        other => any_integer(other).map(|value| value as f64),
    }
}

fn any_date_days(value: &AnyValue<'_>) -> Option<i64> {
    match value {
        AnyValue::Date(days) => Some(i64::from(*days)),
        _ => None,
    }
}

fn any_timestamp_micros(value: &AnyValue<'_>) -> Option<i64> {
    match value {
        AnyValue::Datetime(value, unit, _) | AnyValue::DatetimeOwned(value, unit, _) => Some(match unit {
            TimeUnit::Milliseconds => value.saturating_mul(1_000),
            TimeUnit::Microseconds => *value,
            TimeUnit::Nanoseconds => value / 1_000,
        }),
        AnyValue::Date(days) => Some(i64::from(*days) * MICROS_PER_DAY),
        _ => None,
    }
}

fn any_boolean(value: &AnyValue<'_>) -> Option<bool> {
    match value {
        AnyValue::Boolean(value) => Some(*value),
        _ => None,
    }
}

fn previous_power_of_ten_i128(input: i128) -> i128 {
    let mut power = 1_i128;
    while power < input {
        power = power.saturating_mul(10);
    }
    power / 10
}

fn round_to_number_i128(input: i128, number: i128, ceiling: bool) -> i128 {
    if number == 0 {
        return input;
    }
    if ceiling {
        input.saturating_add(number - 1) / number * number
    } else {
        input.saturating_add(number / 2) / number * number
    }
}

fn make_number_nice_i128(input: i128, step: i128) -> i128 {
    let power = previous_power_of_ten_i128(step);
    let mut two = power.saturating_mul(2);
    let mut five = power;
    if power.saturating_mul(3) <= step {
        two = two.saturating_mul(5);
    }
    if power.saturating_mul(2) <= step {
        five = five.saturating_mul(5);
    }
    let two_value = round_to_number_i128(input, two, false);
    let five_value = round_to_number_i128(input, five, false);
    if (input - two_value).abs() < (input - five_value).abs() { two_value } else { five_value }
}

pub(crate) fn equi_width_bins_integer(min: i64, max: i64, bins: i64, nice: bool) -> PolarsResult<Vec<i64>> {
    if bins <= 0 {
        return Err(PolarsError::ComputeError("Invalid input for bin function - there must be > 0 bins".into()));
    }
    if max < min {
        return Err(PolarsError::ComputeError("Invalid input for bin function - max value is smaller than min value".into()));
    }
    if max == min {
        return Ok(vec![min]);
    }
    let input_min = min;
    let mut bins = u64::try_from(bins).unwrap_or(u64::MAX);
    const FACTOR: i128 = 1000;
    let min = i128::from(min) * FACTOR;
    let mut max = i128::from(max) * FACTOR;
    let span = max - min;
    let mut step = span / i128::from(bins);
    if step == 0 {
        step = 1;
    }
    if nice {
        let new_step = make_number_nice_i128(step, step);
        let new_max = round_to_number_i128(max, new_step, true);
        if new_max != min && new_step != 0 {
            max = new_max;
            step = new_step;
        }
        bins = bins.saturating_mul(2);
    }
    let mut result: Vec<i64> = Vec::new();
    let mut boundary = max;
    while boundary > min {
        let real = i64::try_from(boundary / FACTOR)
            .map_err(|_| PolarsError::ComputeError("EQUI_WIDTH_BINS boundary is out of range".into()))?;
        if !result.is_empty() {
            if real < input_min || result.len() as u64 >= bins {
                break;
            }
            if Some(&real) == result.last() {
                boundary -= step;
                continue;
            }
        }
        result.push(real);
        boundary -= step;
    }
    result.reverse();
    Ok(result)
}

fn previous_power_of_ten_f64(input: f64) -> f64 {
    let mut power = 1.0;
    if input < 1.0 {
        while power > input {
            power /= 10.0;
        }
        return power;
    }
    while power < input {
        power *= 10.0;
    }
    power / 10.0
}

fn round_to_number_f64(input: f64, number: f64, ceiling: bool) -> f64 {
    let result = if ceiling { (input / number).ceil() * number } else { (input / number).round() * number };
    if result.is_finite() { result } else { input }
}

fn make_number_nice_f64(input: f64, step: f64) -> f64 {
    if input == 0.0 {
        return 0.0;
    }
    let power = previous_power_of_ten_f64(step);
    let mut two = power * 2.0;
    let mut five = power;
    if power * 3.0 <= step {
        two *= 5.0;
    }
    if power * 2.0 <= step {
        five *= 5.0;
    }
    let two_value = round_to_number_f64(input, two, false);
    let five_value = round_to_number_f64(input, five, false);
    if (input - two_value).abs() < (input - five_value).abs() { two_value } else { five_value }
}

pub(crate) fn equi_width_bins_double(min: f64, input_max: f64, bins: i64, nice: bool) -> PolarsResult<Vec<f64>> {
    if bins <= 0 {
        return Err(PolarsError::ComputeError("Invalid input for bin function - there must be > 0 bins".into()));
    }
    if !min.is_finite() || !input_max.is_finite() {
        return Err(PolarsError::ComputeError(
            "equi_width_bucket does not support infinite or nan as min/max value".into(),
        ));
    }
    if input_max < min {
        return Err(PolarsError::ComputeError("Invalid input for bin function - max value is smaller than min value".into()));
    }
    if input_max == min {
        return Ok(vec![min]);
    }
    let mut bins = u64::try_from(bins).unwrap_or(u64::MAX);
    let mut max = input_max;
    let span = max - min;
    let mut step = if span.is_finite() {
        span / bins as f64
    } else {
        max / bins as f64 - min / bins as f64
    };
    let step_power_of_ten = previous_power_of_ten_f64(step);
    if nice {
        step = make_number_nice_f64(step, step);
        max = round_to_number_f64(input_max, step, true);
        bins = bins.saturating_mul(2);
    }
    let round_multiplication = 10.0 / step_power_of_ten;
    if max - step >= max || (nice && !round_multiplication.is_finite()) {
        return Ok(vec![max]);
    }
    let mut result: Vec<f64> = Vec::new();
    let mut boundary = max;
    while boundary > min {
        let mut real = boundary;
        if nice {
            real = (boundary * round_multiplication).round() / round_multiplication;
        }
        if result.last().is_some_and(|last| *last == real) {
            boundary -= step;
            continue;
        }
        if real <= min || result.len() as u64 >= bins {
            break;
        }
        result.push(real);
        boundary -= step;
    }
    result.reverse();
    Ok(result)
}

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_MINUTE: i64 = 60 * MICROS_PER_SECOND;
const MICROS_PER_HOUR: i64 = 60 * MICROS_PER_MINUTE;
const MICROS_PER_DAY: i64 = 24 * MICROS_PER_HOUR;

#[derive(Clone, Copy)]
struct TimestampStep {
    months: i32,
    days: i32,
    micros: i64,
}

fn timestamp_components(micros: i64) -> Option<(i32, u32, u32, u32, u32, u32, u32)> {
    use chrono::{Datelike as _, Timelike as _};
    let moment = chrono::DateTime::from_timestamp_micros(micros)?.naive_utc();
    Some((moment.year(), moment.month(), moment.day(), moment.hour(), moment.minute(), moment.second(), moment.nanosecond() / 1_000))
}

fn days_in_month(year: i32, month: u32) -> Option<u32> {
    use chrono::Datelike as _;
    let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first = chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
    let last = first.checked_sub_days(chrono::Days::new(1))?;
    Some(last.day())
}

fn subtract_months(date: chrono::NaiveDate, months: i32) -> Option<chrono::NaiveDate> {
    use chrono::Datelike as _;
    let total = i64::from(date.year()) * 12 + i64::from(date.month()) - 1 - i64::from(months);
    let year = i32::try_from(total.div_euclid(12)).ok()?;
    let month = u32::try_from(total.rem_euclid(12) + 1).ok()?;
    let day = date.day().min(days_in_month(year, month)?);
    chrono::NaiveDate::from_ymd_opt(year, month, day)
}

fn subtract_timestamp_step(micros: i64, step: TimestampStep) -> Option<i64> {
    use chrono::Timelike as _;
    let moment = chrono::DateTime::from_timestamp_micros(micros)?.naive_utc();
    let mut date = moment.date();
    let mut time = moment.time();
    if step.months != 0 {
        date = subtract_months(date, step.months)?;
        time = chrono::NaiveTime::from_hms_micro_opt(time.hour(), time.minute(), time.second(), time.nanosecond() / 1_000)?;
    }
    let moment = date.and_time(time);
    let moment = moment.checked_sub_signed(chrono::Duration::days(i64::from(step.days)))?;
    let moment = moment.checked_sub_signed(chrono::Duration::microseconds(step.micros))?;
    moment.and_utc().timestamp_micros().into()
}

fn round_number_to_divisor(number: i64, divisor: i64) -> i64 {
    (number + divisor / 2) / divisor * divisor
}

fn make_interval_nice(step: TimestampStep) -> TimestampStep {
    let mut step = step;
    if step.months >= 6 {
        step.days = 0;
        step.micros = 0;
    } else if step.months > 0 || step.days >= 5 {
        step.micros = 0;
    } else if step.days > 0 || step.micros >= 6 * MICROS_PER_HOUR {
        step.micros = round_number_to_divisor(step.micros, MICROS_PER_HOUR);
    } else if step.micros >= MICROS_PER_HOUR {
        step.micros = round_number_to_divisor(step.micros, 15 * MICROS_PER_MINUTE);
    } else if step.micros >= 10 * MICROS_PER_MINUTE {
        step.micros = round_number_to_divisor(step.micros, MICROS_PER_MINUTE);
    } else if step.micros >= MICROS_PER_MINUTE {
        step.micros = round_number_to_divisor(step.micros, 15 * MICROS_PER_SECOND);
    } else if step.micros >= 10 * MICROS_PER_SECOND {
        step.micros = round_number_to_divisor(step.micros, MICROS_PER_SECOND);
    }
    step
}

fn make_timestamp_nice(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    micros: u32,
    step: TimestampStep,
) -> Option<i64> {
    use chrono::Timelike as _;
    let mut date = chrono::NaiveDate::from_ymd_opt(year, month, day)?;
    let mut time = chrono::NaiveTime::from_hms_micro_opt(hour, minute, second, micros)?;
    let time_present = time.hour() != 0 || time.minute() != 0 || time.second() != 0 || time.nanosecond() != 0;
    if step.months >= 12 {
        if day > 1 || time_present {
            let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            date = chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
            time = chrono::NaiveTime::MIN;
        }
    } else if step.months > 0 || step.days >= 1 {
        if time_present {
            date = date.succ_opt()?;
            time = chrono::NaiveTime::MIN;
        }
    } else if step.days > 0 || step.micros >= MICROS_PER_HOUR {
        if time.minute() != 0 || time.second() != 0 || time.nanosecond() != 0 {
            let moment = date.and_time(time).checked_add_signed(chrono::Duration::hours(1))?;
            date = moment.date();
            time = chrono::NaiveTime::from_hms_opt(moment.hour(), 0, 0)?;
        }
    } else if step.micros >= MICROS_PER_MINUTE {
        if time.second() != 0 || time.nanosecond() != 0 {
            let moment = date.and_time(time).checked_add_signed(chrono::Duration::minutes(1))?;
            date = moment.date();
            time = chrono::NaiveTime::from_hms_opt(moment.hour(), moment.minute(), 0)?;
        }
    } else if step.micros >= MICROS_PER_SECOND {
        if time.nanosecond() != 0 {
            let moment = date.and_time(time).checked_add_signed(chrono::Duration::seconds(1))?;
            date = moment.date();
            time = chrono::NaiveTime::from_hms_opt(moment.hour(), moment.minute(), moment.second())?;
        }
    }
    date.and_time(time).and_utc().timestamp_micros().into()
}

fn equi_width_bins_timestamp(min: i64, input_max: i64, bins: i64, nice: bool) -> PolarsResult<Vec<i64>> {
    if bins <= 0 {
        return Err(PolarsError::ComputeError("Invalid input for bin function - there must be > 0 bins".into()));
    }
    if input_max < min {
        return Err(PolarsError::ComputeError("Invalid input for bin function - max value is smaller than min value".into()));
    }
    if input_max == min {
        return Ok(vec![min]);
    }
    if !nice {
        return equi_width_bins_integer(min, input_max, bins, false);
    }
    let (min_year, min_month, min_day, min_hour, min_minute, min_second, min_micros) =
        timestamp_components(min).ok_or_else(|| PolarsError::ComputeError("equi_width_bins timestamp is out of range".into()))?;
    let (max_year, max_month, max_day, max_hour, max_minute, max_second, max_micros) =
        timestamp_components(input_max).ok_or_else(|| PolarsError::ComputeError("equi_width_bins timestamp is out of range".into()))?;
    let diff_months = (i64::from(max_year) - i64::from(min_year)) * 12 + i64::from(max_month) - i64::from(min_month);
    let diff_days = i64::from(max_day) - i64::from(min_day);
    let diff_micros = (i64::from(max_hour) - i64::from(min_hour)) * MICROS_PER_HOUR
        + (i64::from(max_minute) - i64::from(min_minute)) * MICROS_PER_MINUTE
        + (i64::from(max_second) - i64::from(min_second)) * MICROS_PER_SECOND
        + i64::from(max_micros) - i64::from(min_micros);
    let bins_f = bins as f64;
    let step_months = diff_months as f64 / bins_f;
    let mut step_days = diff_days as f64 / bins_f;
    let mut step_micros = diff_micros as f64 / bins_f;
    if step_months > 0.0 {
        step_days += (step_months - step_months.floor()) * 30.0;
    }
    if step_days > 0.0 {
        step_micros += (step_days - step_days.floor()) * MICROS_PER_DAY as f64;
    }
    let mut step = make_interval_nice(TimestampStep {
        months: step_months as i32,
        days: step_days as i32,
        micros: step_micros as i64,
    });
    let mut max = make_timestamp_nice(max_year, max_month, max_day, max_hour, max_minute, max_second, max_micros, step)
        .ok_or_else(|| PolarsError::ComputeError("equi_width_bins timestamp is out of range".into()))?;
    if step.months <= 0 && step.days <= 0 && step.micros <= 0 {
        step = TimestampStep { months: 0, days: 0, micros: 1 };
    }
    let mut result = Vec::new();
    while max >= min && (result.len() as i64) < bins {
        result.push(max);
        let Some(next) = subtract_timestamp_step(max, step) else { break; };
        max = next;
    }
    result.reverse();
    if let Some(last) = result.last_mut() {
        if *last < input_max {
            *last = input_max;
        }
    }
    Ok(result)
}

fn equi_width_bins_date(min: i64, input_max: i64, bins: i64, nice: bool) -> PolarsResult<Vec<i32>> {
    let values = equi_width_bins_timestamp(
        min.saturating_mul(MICROS_PER_DAY),
        input_max.saturating_mul(MICROS_PER_DAY),
        bins,
        nice,
    )?;
    values
        .into_iter()
        .map(|micros| {
            let date = chrono::DateTime::from_timestamp_micros(micros)
                .ok_or_else(|| PolarsError::ComputeError("equi_width_bins date is out of range".into()))?
                .date_naive();
            i32::try_from(date.signed_duration_since(epoch_date()).num_days())
                .map_err(|_| PolarsError::ComputeError("equi_width_bins date is out of range".into()))
        })
        .collect()
}

fn substring_grapheme_value(text: &str, offset: i64, length: i64) -> String {
    use unicode_segmentation::UnicodeSegmentation as _;
    let input_size = i64::try_from(text.len()).unwrap_or(i64::MAX);
    let Some((start, end)) = substring_start_end(input_size, offset, length) else { return String::new(); };
    let ascii_end = usize::try_from((end + 1).min(input_size)).unwrap_or(0);
    if text.as_bytes()[..ascii_end.min(text.len())].is_ascii() {
        let start = usize::try_from(start.clamp(0, input_size)).unwrap_or(0);
        let end = usize::try_from(end.clamp(0, input_size)).unwrap_or(0);
        return String::from_utf8_lossy(&text.as_bytes()[start.min(end)..end.max(start)]).into_owned();
    }
    let (start, end) = if offset < 0 {
        let characters = i64::try_from(text.graphemes(true).count()).unwrap_or(i64::MAX);
        substring_start_end(characters, offset, length).unwrap_or((0, 0))
    } else {
        (start, end)
    };
    let mut start_pos = None;
    let mut end_pos = text.len();
    for (index, (cluster_start, _cluster)) in text.grapheme_indices(true).enumerate() {
        if index as i64 == start {
            start_pos = Some(cluster_start);
        } else if index as i64 == end {
            end_pos = cluster_start;
            break;
        }
    }
    let Some(start_pos) = start_pos else { return String::new(); };
    let end_pos = end_pos.max(start_pos).min(text.len());
    String::from_utf8_lossy(&text.as_bytes()[start_pos..end_pos]).into_owned()
}

fn substring_start_end(input_size: i64, offset: i64, length: i64) -> Option<(i64, i64)> {
    if length == 0 {
        return None;
    }
    let mut length = length;
    let mut start = match offset.cmp(&0) {
        std::cmp::Ordering::Greater => offset.saturating_sub(1).min(input_size),
        std::cmp::Ordering::Less => input_size.saturating_add(offset).max(0),
        std::cmp::Ordering::Equal => start_zero(&mut length)?,
    };
    let end = if length > 0 {
        start.saturating_add(length).min(input_size)
    } else {
        let end = start;
        start = start.saturating_add(length).max(0);
        end
    };
    (start != end).then_some((start, end))
}

fn start_zero(length: &mut i64) -> Option<i64> {
    *length -= 1;
    (*length > 0).then_some(0)
}

fn sql_substring_grapheme(text: Expr, start: Expr, length: Option<Expr>) -> Expr {
    let length = match length {
        Some(length) => length.cast(DataType::Int64),
        None => lit(i64::MAX / 2),
    };
    polars_lazy::dsl::as_struct(vec![
        text.cast(DataType::String).alias("text"),
        start.cast(DataType::Int64).alias("start"),
        length.alias("length"),
    ])
    .map(
        |column| {
            let name = column.name().clone();
            let pair = column.struct_()?;
            let (text, start, length) = (
                pair.field_by_name("text")?,
                pair.field_by_name("start")?,
                pair.field_by_name("length")?,
            );
            let mut values = Vec::with_capacity(column.len());
            for ((text, start), length) in text.str()?.iter().zip(start.i64()?.iter()).zip(length.i64()?.iter()) {
                let (Some(text), Some(start), Some(length)) = (text, start, length) else {
                    values.push(None);
                    continue;
                };
                values.push(Some(substring_grapheme_value(text, start, length)));
            }
            Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    )
}

/// Levenshtein distance over UTF-8 bytes, matching DuckDB's `editdist3`.
fn levenshtein_bytes(left: &str, right: &str) -> i64 {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left == right {
        return 0;
    }
    let prefix = left.iter().zip(right.iter()).take_while(|(left, right)| left == right).count();
    let left = &left[prefix..];
    let right = &right[prefix..];
    let suffix = left.iter().rev().zip(right.iter().rev()).take_while(|(left, right)| left == right).count();
    let left = &left[..left.len() - suffix];
    let right = &right[..right.len() - suffix];
    if left.is_empty() || right.is_empty() {
        return left.len().max(right.len()) as i64;
    }
    let (shorter, longer) = if left.len() <= right.len() { (left, right) } else { (right, left) };
    let mut row: Vec<usize> = (0..=shorter.len()).collect();
    for (i, source) in longer.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, target) in shorter.iter().enumerate() {
            let substitution = diagonal + usize::from(source != target);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[shorter.len()] as i64
}

fn levenshtein(left: &str, right: &str) -> i64 {
    if left == right {
        return 0;
    }
    // Equal affixes cannot change unit-cost edit distance. Count bytes only at whole-character boundaries.
    let prefix_bytes = left.chars().zip(right.chars()).take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8()).sum::<usize>();
    let left = &left[prefix_bytes..];
    let right = &right[prefix_bytes..];
    // Trim the suffix after the prefix so overlapping affixes cannot consume a character twice.
    let suffix_bytes = left.chars().rev().zip(right.chars().rev()).take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8()).sum::<usize>();
    let left = &left[..left.len() - suffix_bytes];
    let right = &right[..right.len() - suffix_bytes];
    let left_len = left.chars().count();
    let right_len = right.chars().count();
    if left_len == 0 || right_len == 0 {
        return left_len.max(right_len) as i64;
    }
    let (shorter, longer, width) = if left_len <= right_len {
        (left, right, left_len)
    } else {
        (right, left, right_len)
    };
    let mut columns = Vec::with_capacity(width);
    columns.extend(shorter.chars());
    let mut row: Vec<usize> = (0..=width).collect();
    for (i, source) in longer.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, target) in columns.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(source != *target));
            diagonal = above;
        }
    }
    row[width] as i64
}

/// Check if function name is a string function
fn translate_function_is_string(name: &str) -> bool {
    matches!(
        name,
        "CHR"
            | "CHAR"
            | "NCHAR"
            | "ASCII"
            | "UNICODE"
            | "REPEAT"
            | "REPLICATE"
            | "SPACE"
            | "INITCAP"
            | "TRANSLATE"
            | "UPPER"
            | "UCASE"
            | "LOWER"
            | "LCASE"
            | "REVERSE"
            | "LEFT"
            | "RIGHT"
            | "STARTS_WITH"
            | "ENDS_WITH"
            | "CONTAINS"
            | "INSTR"
            | "CHARINDEX"
            | "STRPOS"
            | "LOCATE"
            | "BTRIM"
            | "LENGTH"
            | "LEN"
            | "CHAR_LENGTH"
            | "CHARACTER_LENGTH"
            | "OCTET_LENGTH"
            | "BYTE_LENGTH"
            | "BIT_LENGTH"
            | "TRIM"
            | "LTRIM"
            | "RTRIM"
            | "REPLACE"
            | "SUBSTRING"
            | "SUBSTR"
            | "SUBSTRING_GRAPHEME"
            | "CONCAT"
            | "SPLIT"
            | "STRING_SPLIT"
            | "STR_SPLIT"
            | "SUBSTRING_INDEX"
            | "REGEX_SPLIT"
            | "REGEXP_SPLIT"
            | "STR_SPLIT_REGEX"
            | "REGEX_EXTRACT_ALL"
            | "REGEXP_EXTRACT_ALL"
            | "REGEX_COUNT"
            | "REGEXP_COUNT"
            | "LIST_JOIN"
            | "ARRAY_JOIN"
            | "ARRAY_TO_STRING"
            | "LIST_LEN"
            | "ARRAY_LENGTH"
            | "ARRAY_SIZE"
            | "CARDINALITY"
            | "LIST_CONTAINS"
            | "ARRAY_CONTAINS"
            | "LIST_HAS"
            | "ARRAY_HAS"
            | "LIST_SORT"
            | "ARRAY_SORT"
            | "LIST_REVERSE_SORT"
            | "ARRAY_REVERSE_SORT"
            | "LIST_GRADE_UP"
            | "ARRAY_GRADE_UP"
            | "GRADE_UP"
            | "ARRAY_RESIZE"
            | "LIST_RESIZE"
            | "LIST_HEAD"
            | "LIST_TAIL"
            | "LIST_DROP_NULLS"
            | "ARRAY_COMPACT"
            | "LIST_SLICE"
            | "ARRAY_SLICE"
            | "LIST_STRING_AGG"
            | "ARRAY_STRING_AGG"
            | "LIST_SUM"
            | "ARRAY_SUM"
            | "LIST_PRODUCT"
            | "LIST_MEAN"
            | "LIST_AVG"
            | "ARRAY_AVG"
            | "LIST_MIN"
            | "ARRAY_MIN"
            | "LIST_MAX"
            | "ARRAY_MAX"
            | "LIST_MEDIAN"
            | "ARRAY_MEDIAN"
            | "LIST_STD"
            | "ARRAY_STD"
            | "LIST_STDDEV_SAMP"
            | "ARRAY_STDDEV_SAMP"
            | "LIST_STDDEV_POP"
            | "ARRAY_STDDEV_POP"
            | "LIST_VAR"
            | "ARRAY_VAR"
            | "LIST_VAR_SAMP"
            | "ARRAY_VAR_SAMP"
            | "LIST_VAR_POP"
            | "ARRAY_VAR_POP"
            | "LIST_FIRST"
            | "ARRAY_FIRST"
            | "LIST_ANY_VALUE"
            | "LIST_LAST"
            | "ARRAY_LAST"
            | "LIST_ARG_MIN"
            | "LIST_ARG_MAX"
            | "LIST_UNIQUE"
            | "ARRAY_DISTINCT"
            | "LIST_DISTINCT"
            | "ARRAY_UNIQUE"
            | "LIST_UNION"
            | "ARRAY_UNION"
            | "ARRAY_CONCAT"
            | "ARRAY_CAT"
            | "LIST_CAT"
            | "LIST_CONCAT"
            | "ARRAY_APPEND"
            | "ARRAY_PREPEND"
            | "LIST_BOOL_AND"
            | "LIST_BOOL_OR"
            | "ARRAY_POP_BACK"
            | "ARRAY_POP_FRONT"
            | "LIST_ZIP"
            | "ARRAY_ZIP"
            | "LIST_APPEND"
            | "ARRAY_INSERT"
            | "LIST_INTERSECT"
            | "ARRAY_INTERSECT"
            | "LIST_DIFFERENCE"
            | "ARRAY_EXCEPT"
            | "LIST_REVERSE"
            | "ARRAY_REVERSE"
            | "ARRAY_FLATTEN"
            | "LIST_FILL_NULL"
            | "ARRAY_FILL_NULL"
            | "ARRAY_REMOVE"
            | "LIST_REPLACE"
            | "ARRAY_REPLACE"
            | "LIST_COUNT"
            | "ARRAY_COUNT"
            | "LIST_SYMMETRIC_DIFFERENCE"
            | "LIST_SHIFT"
            | "ARRAY_SHIFT"
            | "LIST_GATHER_EVERY"
            | "ARRAY_REPEAT"
            | "ARRAY_RANGE"
            | "RANGE"
            | "GENERATE_SERIES"
            | "LIST_NULL_COUNT"
            | "ARRAY_NULL_COUNT"
            | "LIST_POSITION"
            | "ARRAY_POSITION"
            | "LIST_INDEXOF"
            | "ARRAY_INDEXOF"
            | "LIST_GATHER"
            | "ARRAY_GATHER"
            | "LIST_SELECT"
            | "ARRAY_SELECT"
            | "LIST_AGGR"
            | "LIST_AGGREGATE"
            | "ARRAY_AGGR"
            | "ARRAY_AGGREGATE"
            | "AGGREGATE"
            | "LIST_WHERE"
            | "ARRAY_WHERE"
            | "LIST_VALUE"
            | "ARRAY_VALUE"
            | "LIST_TO_ARRAY"
            | "ARRAY_TO_LIST"
            | "LIST_DIFF"
            | "ARRAY_DIFF"
            | "SOUNDEX"
            | "MD5"
            | "MD5_NUMBER"
            | "HASH"
            | "SHA1"
            | "SHA256"
            | "REGEXP_ESCAPE"
            | "TO_BASE"
            | "PARSE_FILENAME"
            | "PARSE_DIRNAME"
            | "PARSE_DIRPATH"
            | "PARSE_PATH"
            | "LENGTH_GRAPHEME"
            | "LEFT_GRAPHEME"
            | "RIGHT_GRAPHEME"
            | "TYPEOF"
            | "JSON_KEYS"
            | "JSON_STRUCTURE"
            | "JSON_VALID"
            | "JSON_TYPE"
            | "JSON_ARRAY_LENGTH"
            | "JSON_OBJECT"
            | "JSON_ARRAY"
            | "JSON_PRETTY"
            | "JSON_QUOTE"
            | "JSON_EXISTS"
            | "JSON_CONTAINS"
            | "JSON_MERGE_PATCH"
            | "JSON_VALUE"
            | "JSON_EXTRACT"
            | "JSON_EXTRACT_STRING"
            | "TO_BASE64"
            | "BASE64"
            | "BAR"
            | "ERROR"
            | "CONSTANT_OR_NULL"
            | "EQUI_WIDTH_BINS"
            | "FROM_BASE64"
            | "NFC_NORMALIZE"
            | "STRIP_ACCENTS"
            | "FORMAT_BYTES"
            | "FORMAT_READABLE_SIZE"
            | "FORMATREADABLESIZE"
            | "FORMATREADABLEDECIMALSIZE"
            | "PARSE_FORMATTED_BYTES"
            | "HEX"
            | "TO_HEX"
            | "BIN"
            | "TO_BINARY"
            | "UNHEX"
            | "FROM_HEX"
            | "FROM_BINARY"
            | "ENCODE"
            | "DECODE"
            | "URL_ENCODE"
            | "URL_DECODE"
    )
}

fn byte_length_expr(expr: Expr, multiplier: i64) -> Expr {
    expr.map(
        move |column| {
            let values: Vec<Option<i64>> = if column.dtype() == &DataType::Binary {
                column.binary()?.iter().map(|value| value.map(|bytes| bytes.len() as i64 * multiplier)).collect()
            } else {
                let text = column.as_materialized_series().cast(&DataType::String)?;
                text.str()?.iter().map(|value| value.map(|text| text.len() as i64 * multiplier)).collect()
            };
            Ok(Int64Chunked::from_iter_options(column.name().clone(), values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
    )
}

/// Handle string function translation
fn translate_function_string(
    name: &str,
    args: &[Expr],
    func: &sqlparser::ast::Function,
) -> Result<Expr> {
    match name {
        "TRANSLATE" => {
            require_args(name, args, 3)?;
            Ok(sql_translate(args[0].clone(), args[1].clone(), args[2].clone()))
        }
        "INITCAP" => {
            require_args(name, args, 1)?;
            Ok(string_pattern_input(args[0].clone()).map(
                |series| {
                    let strings = series.str()?;
                    let titled: StringChunked = strings
                        .iter()
                        .map(|value| {
                            value.map(|text| {
                                let mut result = String::with_capacity(text.len());
                                for chunk in text.split_inclusive(|character: char| !character.is_alphanumeric()) {
                                    let word_end = chunk.char_indices().next_back()
                                        .filter(|(_, character)| !character.is_alphanumeric())
                                        .map_or(chunk.len(), |(index, _)| index);
                                    let (word, separator) = chunk.split_at(word_end);
                                    if let Some(first) = word.chars().next() {
                                        // Contextual mappings must still see the initial letter (e.g. ΟΣ -> ος).
                                        let lowercase = word.to_lowercase();
                                        let first_lower_bytes: usize = first.to_lowercase().map(char::len_utf8).sum();
                                        result.extend(first.to_uppercase());
                                        result.push_str(&lowercase[first_lower_bytes..]);
                                    }
                                    result.push_str(separator);
                                }
                                result
                            })
                        })
                        .collect();
                    Ok(titled.into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::String)),
            ))
        }
        "SPACE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::Int64).map(
                |series| {
                    let counts = series.i64()?;
                    let spaces: StringChunked = counts
                        .iter()
                        .map(|value| {
                            value
                                .and_then(|count| usize::try_from(count).ok())
                                .map(|count| checked_string_repeat(" ", count)).transpose()
                        })
                        .collect::<PolarsResult<StringChunked>>()?;
                    Ok(spaces.into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::String)),
            ))
        }
        "REPEAT" | "REPLICATE" => {
            require_args(name, args, 2)?;
            let counts = args[1].clone().map(
                |column| {
                    if !column.dtype().is_integer() && column.dtype() != &DataType::Null {
                        return Err(PolarsError::SchemaMismatch("REPEAT count must be an integer or NULL".into()));
                    }
                    let name = column.name().clone();
                    let column = column.as_materialized_series().strict_cast(&DataType::Int64)?;
                    let counts = column.i64()?.iter().map(|count| count.map(|count| count.max(0)));
                    Ok(Int64Chunked::from_iter_options(name, counts).into_column())
                },
                |_, field| {
                    let dtype = field.dtype().clone().materialize_unknown(false)?;
                    if !dtype.is_integer() && dtype != DataType::Null {
                        return Err(PolarsError::SchemaMismatch("REPEAT count must be an integer or NULL".into()));
                    }
                    Ok(Field::new(field.name().clone(), DataType::Int64))
                },
            );
            let values = args[0].clone().map(
                |column| match column.dtype() {
                    DataType::String | DataType::List(_) => Ok(column),
                    DataType::Null => column.cast(&DataType::String),
                    dtype => Err(PolarsError::SchemaMismatch(format!("expected String or List type, got: {dtype}").into())),
                },
                |_, field| {
                    let dtype = field.dtype().clone().materialize_unknown(false)?;
                    match dtype {
                        DataType::String | DataType::Null => Ok(Field::new(field.name().clone(), DataType::String)),
                        DataType::List(_) => Ok(field.clone()),
                        dtype => Err(PolarsError::SchemaMismatch(format!("expected String or List type, got: {dtype}").into())),
                    }
                },
            );
            Ok(values.map_many(
                |columns| {
                    let counts = columns[1].i64()?;
                    if matches!(columns[0].dtype(), DataType::List(_)) {
                        return repeat_list_column(&columns[0], counts);
                    }
                    let strings = columns[0].str()?;
                    let length = if strings.len() == 1 { counts.len() } else { strings.len() };
                    if (strings.len() != length && strings.len() != 1) || (counts.len() != length && counts.len() != 1) {
                        return Err(PolarsError::ShapeMismatch("REPEAT arguments must have matching lengths or be scalar".into()));
                    }
                    let scalar_text = if strings.len() == 1 { Some(strings.get(0)) } else { None };
                    let scalar_count = if counts.len() == 1 { Some(counts.get(0)) } else { None };
                    let mut text_rows = strings.iter();
                    let mut count_rows = counts.iter();
                    let mut repeated = (0..length)
                        .map(|_| {
                            let text = scalar_text.unwrap_or_else(|| text_rows.next().flatten());
                            let count = scalar_count.unwrap_or_else(|| count_rows.next().flatten());
                            let (Some(text), Some(count)) = (text, count) else { return Ok(None); };
                            let count = usize::try_from(count).map_err(|_| PolarsError::ComputeError("REPEAT count is too large".into()))?;
                            checked_string_repeat(text, count).map(Some)
                        })
                        .collect::<PolarsResult<StringChunked>>()?;
                    repeated.rename(strings.name().clone());
                    Ok(repeated.into_column())
                },
                &[counts],
                |_, fields| {
                    let dtype = fields[0].dtype().clone();
                    if matches!(dtype, DataType::List(_)) {
                        Ok(Field::new(fields[0].name().clone(), dtype))
                    } else {
                        Ok(Field::new(fields[0].name().clone(), DataType::String))
                    }
                },
            ))
        }
        "ASCII" | "UNICODE" => {
            require_args(name, args, 1)?;
            // An empty string: ASCII gives 0 (PostgreSQL, DuckDB), UNICODE -1 (DuckDB).
            let empty = if name == "ASCII" { 0 } else { -1 };
            Ok(string_pattern_input(args[0].clone()).map(
                move |series| {
                    let strings = series.str()?;
                    let codes: Int64Chunked = strings
                        .iter()
                        .map(|value| value.map(|text| text.chars().next().map_or(empty, |character| character as i64)))
                        .collect();
                    Ok(codes.into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::Int64)),
            ))
        }
        "CHR" | "CHAR" | "NCHAR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::Int64).map(
                |series| {
                    let numbers = series.i64()?;
                    let chars: StringChunked = numbers
                        .iter()
                        .map(|value| {
                            value
                                .and_then(|code| u32::try_from(code).ok())
                                .and_then(char::from_u32)
                                .map(|character| character.to_string())
                        })
                        .collect();
                    Ok(chars.into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::String)),
            ))
        }
        "UPPER" | "UCASE" => {
            require_args(name, args, 1)?;
            Ok(string_pattern_input(args[0].clone()).str().to_uppercase())
        }
        "LOWER" | "LCASE" => {
            require_args(name, args, 1)?;
            Ok(string_pattern_input(args[0].clone()).str().to_lowercase())
        }
        "REVERSE" => {
            require_args(name, args, 1)?;
            Ok(string_pattern_input(args[0].clone()).str().reverse())
        }
        "LEFT" | "RIGHT" => {
            require_args(name, args, 2)?;
            let text = string_pattern_input(args[0].clone());
            let count = args[1].clone().cast(DataType::Int64);
            // DuckDB's negative count keeps all but |count| characters.
            let length = when(count.clone().lt(lit(0_i64)))
                .then(text.clone().str().len_chars().cast(DataType::Int64) + count.clone())
                .otherwise(count.clone())
                .clip_min(lit(0_i64));
            let offset = if name == "LEFT" { lit(0_i64) } else { length.clone() * lit(-1_i64) };
            let selected = text.str().slice(offset, length);
            Ok(when(count.is_null())
                .then(lit(NULL).cast(DataType::String))
                .otherwise(selected))
        }
        "OCTET_LENGTH" | "BYTE_LENGTH" => {
            require_args(name, args, 1)?;
            Ok(byte_length_expr(args[0].clone(), 1))
        }
        "BIT_LENGTH" => {
            require_args(name, args, 1)?;
            Ok(byte_length_expr(args[0].clone(), 8))
        }
        "STARTS_WITH" => {
            require_args(name, args, 2)?;
            Ok(string_pattern_input(args[0].clone()).str().starts_with(args[1].clone()))
        }
        "ENDS_WITH" => {
            require_args(name, args, 2)?;
            Ok(string_pattern_input(args[0].clone()).str().ends_with(args[1].clone()))
        }
        "CONTAINS" => {
            require_args(name, args, 2)?;
            let source = args[0].clone().map(
                |column| match column.dtype() {
                    DataType::String | DataType::List(_) => Ok(column),
                    DataType::Null => column.cast(&DataType::String),
                    dtype => Err(PolarsError::SchemaMismatch(format!("CONTAINS expects a String or List, got: {dtype}").into())),
                },
                |_, field| {
                    let dtype = field.dtype().clone().materialize_unknown(false)?;
                    match dtype {
                        DataType::String | DataType::Null => Ok(Field::new(field.name().clone(), DataType::String)),
                        DataType::List(_) => Ok(field.clone()),
                        dtype => Err(PolarsError::SchemaMismatch(format!("CONTAINS expects a String or List, got: {dtype}").into())),
                    }
                },
            );
            Ok(source.map_many(
                |columns| {
                    if matches!(columns[0].dtype(), DataType::List(_)) {
                        let element = list_position_element_dtype(columns[0].dtype(), columns[1].dtype())?;
                        let list = columns[0].cast(&DataType::List(Box::new(element.clone())))?;
                        let needle = columns[1].cast(&element)?;
                        let mut result = polars::prelude::is_in(needle.as_materialized_series(), list.as_materialized_series(), false)?;
                        result.rename(columns[0].name().clone());
                        return Ok(result.into_column());
                    }
                    let strings = columns[0].str()?;
                    let pattern = columns[1].cast(&DataType::String)?;
                    if strings.is_empty() || pattern.is_empty() {
                        return Ok(BooleanChunked::full_null(columns[0].name().clone(), 0).into_column());
                    }
                    let mut result = strings.contains_chunked(pattern.str()?, true, false)?;
                    result.rename(columns[0].name().clone());
                    Ok(result.into_column())
                },
                &[args[1].clone()],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Boolean)),
            ))
        }
        "INSTR" => {
            require_args(name, args, 2)?;
            Ok(expression_position(args[0].clone(), args[1].clone()))
        }
        "CHARINDEX" => {
            require_args(name, args, 2)?;
            Ok(expression_position(args[1].clone(), args[0].clone()))
        }
        "STRPOS" => {
            require_args(name, args, 2)?;
            Ok(expression_position(args[0].clone(), args[1].clone()))
        }
        "LOCATE" => {
            require_args(name, args, 2)?;
            Ok(expression_position(args[1].clone(), args[0].clone()))
        }
        "BTRIM" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            Ok(trim_string(args[0].clone(), args.get(1).cloned(), None))
        }
        "LENGTH" | "LEN" | "CHAR_LENGTH" | "CHARACTER_LENGTH" => {
            require_args(name, args, 1)?;
            // BIGINT, as DuckDB: `LENGTH(s) - 3` may go below zero. A list counts its
            // elements, including NULL ones, like DuckDB's `LENGTH([1,NULL,3])`.
            Ok(length_input(args[0].clone()))
        }
        "TRIM" => {
            require_args(name, args, 1)?;
            Ok(trim_string(args[0].clone(), None, None))
        }
        "LTRIM" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            Ok(trim_string(args[0].clone(), args.get(1).cloned(), Some(&sqlparser::ast::TrimWhereField::Leading)))
        }
        "RTRIM" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            Ok(trim_string(args[0].clone(), args.get(1).cloned(), Some(&sqlparser::ast::TrimWhereField::Trailing)))
        }
        "REPLACE" => {
            require_args(name, args, 3)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                string_pattern_input(args[0].clone()).alias("text"),
                string_pattern_input(args[1].clone()).alias("needle"),
                string_pattern_input(args[2].clone()).alias("replacement"),
            ]).map(
                |column| {
                    let name = column.name().clone();
                    let fields = column.struct_()?;
                    let text = fields.field_by_name("text")?;
                    let needle = fields.field_by_name("needle")?;
                    let replacement = fields.field_by_name("replacement")?;
                    let mut replaced: StringChunked = text.str()?.iter()
                        .zip(needle.str()?.iter())
                        .zip(replacement.str()?.iter())
                        .map(|((text, needle), replacement)| match (text, needle, replacement) {
                            (Some(text), Some(needle), Some(replacement)) => Some(
                                if needle.is_empty() { text.to_owned() }
                                else { text.replace(needle, replacement) }
                            ),
                            _ => None,
                        })
                        .collect();
                    replaced.rename(name);
                    Ok(replaced.into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "SUBSTRING_INDEX" => {
            require_args(name, args, 3)?;
            let delimiter = sql_string_literal(func, 1, "SUBSTRING_INDEX")?;
            Ok(sql_substring_index(args[0].clone(), delimiter, args[2].clone()))
        }
        "SUBSTRING_GRAPHEME" => {
            if args.len() != 2 && args.len() != 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let length = args.get(2).cloned();
            Ok(sql_substring_grapheme(args[0].clone(), args[1].clone(), length))
        }
        "SUBSTRING" | "SUBSTR" => {
            if args.len() != 2 && args.len() != 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let length = args.get(2).cloned();
            Ok(sql_substring(args[0].clone(), args[1].clone(), length))
        }
        "SPLIT" | "STRING_SPLIT" | "STR_SPLIT" => {
            require_args(name, args, 2)?;
            Ok(sql_split(args[0].clone(), args[1].clone()))
        }
        "REGEX_SPLIT" | "REGEXP_SPLIT" | "STR_SPLIT_REGEX" | "REGEXP_SPLIT_TO_ARRAY" => {
            require_args(name, args, 2)?;
            Ok(sql_regex_split(args[0].clone(), args[1].clone()))
        }
        "REGEX_EXTRACT_ALL" | "REGEXP_EXTRACT_ALL" => {
            require_args(name, args, 2)?;
            Ok(sql_regex_extract_all(args[0].clone(), args[1].clone()))
        }
        "REGEX_COUNT" | "REGEXP_COUNT" => {
            require_args(name, args, 2)?;
            Ok(sql_regex_count(args[0].clone(), args[1].clone()))
        }
        "ARRAY_TO_STRING" => {
            require_args(name, args, 2)?;
            let values = nullable_list_input(args[0].clone());
            let separator = string_pattern_input(args[1].clone());
            // DuckDB's macro falls back to the default comma for a NULL separator.
            let separator = when(separator.clone().is_null())
                .then(lit(","))
                .otherwise(separator);
            let strings = values.clone().list().eval(polars_lazy::dsl::element().cast(DataType::String));
            let joined = join_string_lists(strings, separator, true);
            // DuckDB returns NULL when a non-empty list has no non-NULL values.
            let nonempty = values.clone().list().len().gt(lit(0_i64));
            let has_values = values.list().drop_nulls().list().len().gt(lit(0_i64));
            Ok(when(nonempty.and(has_values.eq(lit(false))))
                .then(lit(NULL))
                .otherwise(joined))
        }
        "LIST_JOIN" | "ARRAY_JOIN" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let values = nullable_list_input(args[0].clone());
            let separator = string_pattern_input(args[1].clone());
            if let Some(replacement) = args.get(2) {
                let strings = map_list_binary(
                    values.cast(DataType::List(Box::new(DataType::String))),
                    replacement.clone().cast(DataType::String),
                    |_, _| Ok(DataType::String),
                    |list, value| list.zip_with(&list.is_not_null(), value).map(Some),
                );
                return Ok(join_string_lists(strings, separator, true));
            }
            let strings = values
                .list()
                .eval(polars_lazy::dsl::element().cast(DataType::String));
            // Spark's ARRAY_JOIN filters nulls when no replacement is given;
            // LIST_JOIN keeps the raw value and leaves a null in the join.
            Ok(join_string_lists(strings, separator, name == "ARRAY_JOIN"))
        }
        "LIST_LEN" | "ARRAY_LENGTH" | "ARRAY_SIZE" | "CARDINALITY" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().len().cast(DataType::Int64))
        }
        "LIST_CONTAINS" | "ARRAY_CONTAINS" | "LIST_HAS" | "ARRAY_HAS" => {
            require_args(name, args, 2)?;
            Ok(nullable_list_input(args[0].clone()).list().contains(args[1].clone(), false))
        }
        "ARRAY_RESIZE" | "LIST_RESIZE" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            if matches!(
                function_argument_expr(func, 0),
                Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null))
            ) {
                return Ok(lit(NULL));
            }
            if is_untyped_empty_array(func, 0)
                && !matches!(
                    function_argument_expr(func, 2),
                    None | Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null))
                )
            {
                return Err(ExpressionError::UnsupportedOperation(
                    "ARRAY_RESIZE cannot infer an element type for an untyped empty list with a pad; cast the empty list to a list type"
                        .to_string(),
                ));
            }
            let sizes = args[1].clone().cast(DataType::Int64);
            let pads = args.get(2).cloned().unwrap_or_else(|| lit(NULL));
            Ok(nullable_list_input(args[0].clone()).map_many(
                move |columns| {
                    use polars_core::utils::arrow::array::ValueSize;
                    let lists = columns[0].list()?;
                    let sizes = columns[1].as_materialized_series().cast(&DataType::Int64)?;
                    let sizes = sizes.i64()?;
                    let pads = &columns[2];
                    let mut rows = lists.len();
                    for len in [sizes.len(), pads.len()] {
                        if len > 1 {
                            if rows > 1 && rows != len {
                                return Err(PolarsError::ShapeMismatch(
                                    "ARRAY_RESIZE arguments must have matching lengths or be scalar".into(),
                                ));
                            }
                            rows = len;
                        }
                    }
                    if lists.is_empty() || sizes.is_empty() || pads.is_empty() {
                        rows = 0;
                    }
                    let inner = lists.inner_dtype();
                    let dtype = if inner == &DataType::Null {
                        pads.dtype().clone()
                    } else if pads.dtype().is_string() && !inner.is_string() {
                        // A text pad converts to the list's element type; ARRAY_RESIZE([1],2,'3')
                        // stays integer and a non-numeric pad fails.
                        inner.clone()
                    } else if inner.is_string() {
                        DataType::String
                    } else {
                        polars_core::utils::try_get_supertype(inner, pads.dtype())?
                    };
                    let capacity = lists.get_values_size().max(rows);
                    let name = columns[0].name().clone();
                    let mut output = polars_core::chunked_array::builder::get_list_builder(
                        &dtype,
                        capacity,
                        rows,
                        name,
                    );
                    let list_scalar = lists.len() == 1;
                    let size_scalar = sizes.len() == 1;
                    let pad_scalar = pads.len() == 1;
                    for index in 0..rows {
                        let list = if list_scalar {
                            lists.get_as_series(0)
                        } else {
                            lists.get_as_series(index)
                        };
                        let Some(list) = list else {
                            output.append_null();
                            continue;
                        };
                        let size = if size_scalar { sizes.get(0) } else { sizes.get(index) };
                        // DuckDB treats a NULL size as zero and rejects a negative one.
                        let size = size.unwrap_or(0);
                        if size < 0 {
                            return Err(PolarsError::ComputeError(
                                "ARRAY_RESIZE size must be non-negative".into(),
                            ));
                        }
                        let size = usize::try_from(size).map_err(|_| {
                            PolarsError::ComputeError("ARRAY_RESIZE size is too large".into())
                        })?;
                        let pad = pads.get(if pad_scalar { 0 } else { index })?;
                        // Validate the pad even when no padding is needed, as DuckDB does.
                        if pads.dtype() != &dtype {
                            let _ = Series::from_any_values(PlSmallStr::EMPTY, std::slice::from_ref(&pad), true)?
                                .strict_cast(&dtype)?;
                        }
                        let take = size.min(list.len());
                        let mut resized = list.cast(&dtype)?.slice(0, take);
                        let padding = size - take;
                        if padding > 0 {
                            let values = vec![pad; padding];
                            let fill = Series::from_any_values(PlSmallStr::EMPTY, &values, true)?
                                .strict_cast(&dtype)?;
                            resized.append(&fill)?;
                        }
                        output.append_opt_series(Some(&resized))?;
                    }
                    Ok(output.finish().into_column())
                },
                &[sizes, pads],
                |_, fields| {
                    let inner = match fields[0].dtype() {
                        DataType::List(inner) => inner.as_ref().clone(),
                        DataType::Null => fields[2].dtype().clone(),
                        other => other.clone(),
                    };
                    let inner = if inner == DataType::Null {
                        fields[2].dtype().clone()
                    } else if fields[2].dtype().is_string() && !inner.is_string() {
                        inner
                    } else if inner.is_string() {
                        DataType::String
                    } else {
                        polars_core::utils::try_get_supertype(&inner, fields[2].dtype())?
                    };
                    Ok(Field::new(
                        fields[0].name().clone(),
                        DataType::List(Box::new(inner)),
                    ))
                },
            ))
        }
        "LIST_GRADE_UP" | "ARRAY_GRADE_UP" | "GRADE_UP" => {
            if args.is_empty() || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            let mut descending = false;
            let mut nulls_last = true;
            if let Some(order) = function_argument_expr(func, 1) {
                match order {
                    sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) => {
                        descending = match text.to_ascii_uppercase().as_str() {
                            "ASC" | "ASCENDING" | "DEFAULT" | "ORDER_DEFAULT" => false,
                            "DESC" | "DESCENDING" => true,
                            _ => {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{name} sort order must be ASC or DESC, got '{text}'"
                                )))
                            }
                        };
                    }
                    _ => {
                        return Err(ExpressionError::UnsupportedOperation(format!(
                            "{name} second argument must be ASC or DESC"
                        )))
                    }
                }
            }
            if args.len() == 3 {
                nulls_last = null_order_argument(func, 2, name)?;
            }
            let sort_options = polars::prelude::SortOptions::default()
                .with_order_descending(descending)
                .with_nulls_last(nulls_last);
            Ok(nullable_list_input(args[0].clone()).map(
                move |column| {
                    let name = column.name().clone();
                    use polars_core::utils::arrow::array::ValueSize;
                    let lists = column.list()?;
                    let capacity = lists.get_values_size();
                    let mut output = polars_core::chunked_array::builder::get_list_builder(
                        &DataType::Int64,
                        capacity,
                        lists.len(),
                        name,
                    );
                    for list in lists.amortized_iter() {
                        match list {
                            None => output.append_null(),
                            Some(list) => {
                                let indices = list.as_ref().arg_sort(sort_options);
                                let indices = (indices + 1_u32).into_series().cast(&DataType::Int64)?;
                                output.append_opt_series(Some(&indices))?;
                            }
                        }
                    }
                    Ok(output.finish().into_column())
                },
                |_, field| {
                    Ok(Field::new(
                        field.name().clone(),
                        DataType::List(Box::new(DataType::Int64)),
                    ))
                },
            ))
        }
        "LIST_REVERSE_SORT" | "ARRAY_REVERSE_SORT" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            let nulls_last = if args.len() == 2 { null_order_argument(func, 1, name)? } else { true };
            Ok(nullable_list_input(args[0].clone()).list().sort(
                polars::prelude::SortOptions::default()
                    .with_order_descending(true)
                    .with_nulls_last(nulls_last),
            ))
        }
        "LIST_SORT" | "ARRAY_SORT" => {
            if args.is_empty() || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            // DuckDB's LIST_SORT(list[, 'ASC'|'DESC'][, 'NULLS FIRST'|'NULLS LAST']).
            // The legacy engine flag stays: TRUE means descending.
            let mut descending = false;
            let mut nulls_last = true;
            if args.len() >= 2 {
                match function_argument_expr(func, 1) {
                    Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean(value))) => {
                        descending = *value;
                    }
                    Some(sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text))) => {
                        descending = match text.to_ascii_uppercase().as_str() {
                            "ASC" | "ASCENDING" | "DEFAULT" | "ORDER_DEFAULT" => false,
                            "DESC" | "DESCENDING" => true,
                            _ => {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{name} sort order must be ASC or DESC, got '{text}'"
                                )))
                            }
                        };
                    }
                    _ => {
                        return Err(ExpressionError::UnsupportedOperation(format!(
                            "{name} second argument must be ASC, DESC, or a TRUE/FALSE literal"
                        )))
                    }
                }
            }
            if args.len() == 3 {
                nulls_last = null_order_argument(func, 2, name)?;
            }
            Ok(nullable_list_input(args[0].clone()).list().sort(
                polars::prelude::SortOptions::default()
                    .with_order_descending(descending)
                    .with_nulls_last(nulls_last),
            ))
        }
        "LIST_HEAD" => {
            require_args(name, args, 2)?;
            Ok(nullable_list_input(args[0].clone()).list().head(args[1].clone()))
        }
        "LIST_TAIL" => {
            require_args(name, args, 2)?;
            Ok(nullable_list_input(args[0].clone()).list().tail(args[1].clone()))
        }
        "LIST_DROP_NULLS" | "ARRAY_COMPACT" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().drop_nulls())
        }
        "LIST_SLICE" | "ARRAY_SLICE" => {
            require_args(name, args, 3)?;
            let list = nullable_list_input(args[0].clone());
            let total = list.clone().list().len().cast(DataType::Int64);
            let raw_start = args[1].clone().cast(DataType::Int64);
            let raw_end = args[2].clone().cast(DataType::Int64);
            let start = when(raw_start.clone().gt(0))
                .then(raw_start.clone() - lit(1_i64))
                .when(raw_start.clone().eq(0))
                .then(lit(0_i64))
                .when(raw_start.clone().lt(0))
                .then(total.clone() + raw_start)
                .otherwise(lit(NULL))
                .clip_min(lit(0_i64));
            let end = when(raw_end.clone().gt(0))
                .then(raw_end.clone())
                .when(raw_end.clone().eq(0))
                .then(lit(0_i64))
                .when(raw_end.clone().lt(0))
                .then(total + raw_end + lit(1_i64))
                .otherwise(lit(NULL));
            let length = (end - start.clone()).clip_min(lit(0_i64));
            Ok(list.list().slice(start, length))
        }
        "LIST_SUM" | "ARRAY_SUM" => {
            require_args(name, args, 1)?;
            Ok(list_sum_expr(nullable_list_input(args[0].clone()), "LIST_SUM"))
        }
        "LIST_PRODUCT" => {
            require_args(name, args, 1)?;
            Ok(list_product_float_expr(nullable_list_input(args[0].clone())))
        }
        "LIST_STRING_AGG" | "ARRAY_STRING_AGG" => {
            require_args(name, args, 1)?;
            let list = nullable_list_input(args[0].clone());
            let nonempty = list.clone().list().drop_nulls().list().len().cast(DataType::Int64).gt(lit(0_i64));
            Ok(when(nonempty).then(join_string_lists(
                list.list().drop_nulls().list().eval(polars_lazy::dsl::element().cast(DataType::String)),
                lit(","),
                true,
            )).otherwise(lit(NULL)))
        }
        "LIST_MEAN" | "LIST_AVG" | "ARRAY_AVG" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().mean())
        }
        "LIST_MIN" | "ARRAY_MIN" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().min())
        }
        "LIST_MAX" | "ARRAY_MAX" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().max())
        }
        "LIST_MEDIAN" | "ARRAY_MEDIAN" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().median())
        }
        "LIST_STD" | "ARRAY_STD" | "LIST_STDDEV_SAMP" | "ARRAY_STDDEV_SAMP" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().std(1))
        }
        "LIST_STDDEV_POP" | "ARRAY_STDDEV_POP" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().std(0))
        }
        "LIST_VAR" | "ARRAY_VAR" | "LIST_VAR_SAMP" | "ARRAY_VAR_SAMP" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().var(1))
        }
        "LIST_VAR_POP" | "ARRAY_VAR_POP" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().var(0))
        }
        "LIST_FIRST" | "ARRAY_FIRST" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().first())
        }
        "LIST_ANY_VALUE" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().drop_nulls().list().first())
        }
        "LIST_LAST" | "ARRAY_LAST" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone()).list().last())
        }
        "LIST_ARG_MIN" => {
            require_args(name, args, 1)?;
            Ok((nullable_list_input(args[0].clone()).list().arg_min() + lit(1_i64)).cast(DataType::Int64))
        }
        "LIST_ARG_MAX" => {
            require_args(name, args, 1)?;
            Ok((nullable_list_input(args[0].clone()).list().arg_max() + lit(1_i64)).cast(DataType::Int64))
        }
        "ARRAY_DISTINCT" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone())
                .list()
                .eval(polars_lazy::dsl::element().unique_stable()))
        }
        "LIST_UNIQUE" | "LIST_DISTINCT" | "ARRAY_UNIQUE" => {
            // DuckDB's LIST_DISTINCT drops NULL elements and returns the list;
            // LIST_UNIQUE/ARRAY_UNIQUE return the count of remaining distinct values.
            require_args(name, args, 1)?;
            let distinct = nullable_list_input(args[0].clone())
                .list()
                .eval(polars_lazy::dsl::element().unique_stable())
                .list()
                .drop_nulls();
            if name == "LIST_DISTINCT" {
                Ok(distinct)
            } else {
                Ok(distinct.list().len().cast(DataType::Int64))
            }
        }
        "LIST_VALUE" | "ARRAY_VALUE" => {
            if args.is_empty() {
                let empty = Series::new_empty(PlSmallStr::EMPTY, &DataType::Null);
                return Ok(lit(ListChunked::from_iter([Some(empty)]).into_series()));
            }
            let elements: Vec<Expr> = args.iter().cloned().map(nest_list_element).collect();
            polars_lazy::dsl::concat_list(elements).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} failed: {error}"))
            })
        }
        "ARRAY_CONCAT" | "ARRAY_CAT" | "LIST_CAT" | "LIST_CONCAT" => {
            // DuckDB's concatenation treats a NULL list as empty when another list is
            // present; all-NULL arguments stay NULL.
            if args.len() < 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let lists: Vec<Expr> = args.iter().cloned().map(nullable_list_input).collect();
            // A NULL list becomes an empty list of a present list's type; when every
            // argument is NULL for a row, the reference is NULL and the result stays NULL.
            let reference = polars_lazy::dsl::coalesce(&lists);
            let empty = reference.list().slice(lit(0_i64), lit(0_i64));
            let filled: Vec<Expr> = lists
                .iter()
                .map(|list| when(list.clone().is_null()).then(empty.clone()).otherwise(list.clone()))
                .collect();
            polars_lazy::dsl::concat_list(filled).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} failed: {error}"))
            })
        }
        "ARRAY_INSERT" => {
            require_args(name, args, 3)?;
            let list = nullable_list_input(args[0].clone());
            let position = args[1].clone().cast(DataType::Int64);
            // Literal positions were checked before translation; validate computed values too.
            let position = if function_argument_i64(func, 1).is_some() {
                position
            } else {
                position.map(
                    |column| {
                        if column.i64()?.iter().flatten().any(|value| value <= 0) {
                            return Err(PolarsError::ComputeError(
                                "ARRAY_INSERT position must be a positive 1-based index".into(),
                            ));
                        }
                        Ok(column)
                    },
                    |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
                )
            };
            let left = list
                .clone()
                .list()
                .slice(lit(0_i64), position.clone() - lit(1_i64));
            let length = list.clone().list().len();
            let right = list
                .clone()
                .list()
                .slice(position.clone() - lit(1_i64), length - position + lit(1_i64));
            let single = polars_lazy::dsl::concat_list([args[2].clone()]).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} failed: {error}"))
            })?;
            polars_lazy::dsl::concat_list([left, single, right]).map_err(|error| {
                ExpressionError::EvaluationError(format!("{name} failed: {error}"))
            })
        }
        "LIST_APPEND" => {
            // DuckDB treats a NULL list as empty when appending one element.
            require_args(name, args, 2)?;
            if function_argument_expr(func, 1).is_some_and(is_literal_scalar) {
                let single = polars_lazy::dsl::concat_list([args[1].clone()]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                })?;
                let list = nullable_list_input(args[0].clone());
                let empty = single.clone().list().slice(lit(0_i64), lit(0_i64));
                let list = when(list.clone().is_null()).then(empty).otherwise(list);
                return polars_lazy::dsl::concat_list([list, single]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                });
            }
            Ok(sql_list_append(name, args[0].clone(), args[1].clone(), false))
        }
        "LIST_ZIP" | "ARRAY_ZIP" => {
            if args.is_empty() {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: 0,
                });
            }
            let list_args: Vec<Expr> = args.iter().map(|arg| nullable_list_input(arg.clone())).collect();
            Ok(list_args[0].clone().map_many(
                |columns| {
                    let lists = columns.iter().map(|column| column.list()).collect::<PolarsResult<Vec<_>>>()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    if rows == 0 {
                        let struct_fields: Vec<Field> = columns
                            .iter()
                            .enumerate()
                            .map(|(index, column)| {
                                let inner = match column.dtype() {
                                    DataType::List(inner) => inner.as_ref().clone(),
                                    DataType::Array(inner, _) => inner.as_ref().clone(),
                                    other => other.clone(),
                                };
                                Field::new(format!("{index}").into(), inner)
                            })
                            .collect();
                        let dtype = DataType::List(Box::new(DataType::Struct(struct_fields)));
                        return Ok(Series::new_empty(columns[0].name().clone(), &dtype).into_column());
                    }
                    let mut output_rows: Vec<Option<Series>> = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let mut inners = Vec::with_capacity(lists.len());
                        for list in &lists {
                            let index = if list.len() == 1 { 0 } else { row };
                            let inner = list.get_as_series(index).unwrap_or_else(|| {
                                Series::new_empty(PlSmallStr::EMPTY, list.inner_dtype())
                            });
                            inners.push(inner);
                        }
                        let width = inners.iter().map(|inner| inner.len()).max().unwrap_or(0);
                        let mut fields = Vec::with_capacity(inners.len());
                        for (index, inner) in inners.iter().enumerate() {
                            let mut values: Vec<AnyValue<'_>> = Vec::with_capacity(width);
                            for offset in 0..width {
                                values.push(if offset < inner.len() { inner.get(offset)? } else { AnyValue::Null });
                            }
                            fields.push(Series::from_any_values_and_dtype(
                                format!("{index}").into(),
                                &values,
                                inner.dtype(),
                                false,
                            )?);
                        }
                        let structs = StructChunked::from_series(PlSmallStr::EMPTY, width, fields.iter())?;
                        output_rows.push(Some(structs.into_series()));
                    }
                    Ok(ListChunked::from_iter(output_rows).into_column())
                },
                &list_args[1..],
                |_, fields| {
                    let struct_fields: Vec<Field> = fields
                        .iter()
                        .enumerate()
                        .map(|(index, field)| {
                            let inner = match field.dtype() {
                                DataType::List(inner) => inner.as_ref().clone(),
                                DataType::Array(inner, _) => inner.as_ref().clone(),
                                other => other.clone(),
                            };
                            Field::new(format!("{index}").into(), inner)
                        })
                        .collect();
                    Ok(Field::new(
                        fields[0].name().clone(),
                        DataType::List(Box::new(DataType::Struct(struct_fields))),
                    ))
                },
            ))
        }
        "ARRAY_POP_BACK" | "ARRAY_POP_FRONT" => {
            require_args(name, args, 1)?;
            let list = nullable_list_input(args[0].clone());
            let length = (list.clone().list().len().cast(DataType::Int64) - lit(1_i64)).clip_min(lit(0_i64));
            let offset = if name == "ARRAY_POP_FRONT" { lit(1_i64) } else { lit(0_i64) };
            Ok(list.list().slice(offset, length))
        }
        "ARRAY_APPEND" => {
            require_args(name, args, 2)?;
            if function_argument_expr(func, 1).is_some_and(is_literal_scalar) {
                let single = polars_lazy::dsl::concat_list([args[1].clone()]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                })?;
                let list = nullable_list_input(args[0].clone());
                let empty = single.clone().list().slice(lit(0_i64), lit(0_i64));
                let list = when(list.clone().is_null()).then(empty).otherwise(list);
                return polars_lazy::dsl::concat_list([list, single]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                });
            }
            Ok(sql_list_append(name, args[0].clone(), args[1].clone(), false))
        }
        "ARRAY_PREPEND" => {
            require_args(name, args, 2)?;
            if function_argument_expr(func, 0).is_some_and(is_literal_scalar) {
                let single = polars_lazy::dsl::concat_list([args[0].clone()]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                })?;
                let list = nullable_list_input(args[1].clone());
                let empty = single.clone().list().slice(lit(0_i64), lit(0_i64));
                let list = when(list.clone().is_null()).then(empty).otherwise(list);
                return polars_lazy::dsl::concat_list([single, list]).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{name} failed: {error}"))
                });
            }
            Ok(sql_list_append(name, args[1].clone(), args[0].clone(), true))
        }
        "LIST_BOOL_AND" | "LIST_BOOL_OR" => {
            // Boolean aggregate over list elements: NULL elements are ignored, and an
            // empty or all-NULL list (or a NULL list) gives NULL.
            require_args(name, args, 1)?;
            let function = name.to_string();
            let list = nullable_list_input(args[0].clone()).map(
                move |column| match column.dtype() {
                    DataType::List(inner) if matches!(**inner, DataType::Boolean | DataType::Null) => Ok(column),
                    DataType::Null => Ok(column),
                    other => Err(PolarsError::SchemaMismatch(
                        format!("{function} requires a boolean list argument, got: {other}").into(),
                    )),
                },
                |_, field| Ok(field.clone()),
            );
            let has_values = list.clone().list().eval(polars_lazy::dsl::element().is_not_null().any(true)).list().first();
            let aggregate = if name == "LIST_BOOL_AND" {
                list.list().eval(polars_lazy::dsl::element().cast(DataType::Boolean).all(true)).list().first()
            } else {
                list.list().eval(polars_lazy::dsl::element().cast(DataType::Boolean).any(true)).list().first()
            };
            Ok(when(has_values).then(aggregate).otherwise(lit(NULL)))
        }
        "LIST_UNION" | "ARRAY_UNION" => {
            require_args(name, args, 2)?;
            Ok(sql_list_set(args[0].clone(), args[1].clone(), polars::prelude::SetOperation::Union))
        }
        "LIST_INTERSECT" | "ARRAY_INTERSECT" => {
            require_args(name, args, 2)?;
            let left = nullable_list_input(args[0].clone()).list().drop_nulls();
            let right = nullable_list_input(args[1].clone()).list().drop_nulls();
            Ok(sql_list_set(left, right, polars::prelude::SetOperation::Intersection)
                .list()
                .sort(polars::prelude::SortOptions::default()))
        }
        "LIST_DIFFERENCE" | "ARRAY_EXCEPT" => {
            require_args(name, args, 2)?;
            Ok(sql_list_set(args[0].clone(), args[1].clone(), polars::prelude::SetOperation::Difference))
        }
        "ARRAY_REMOVE" => {
            require_args(name, args, 2)?;
            Ok(map_list_binary(args[0].clone(), args[1].clone(),
                |inner, _| Ok(inner.clone()),
                |list, value| list.filter(&list.not_equal_missing(value)?).map(Some)))
        }
        "LIST_FILL_NULL" | "ARRAY_FILL_NULL" => {
            require_args(name, args, 2)?;
            Ok(map_list_binary(args[0].clone(), args[1].clone(),
                polars_core::utils::try_get_supertype,
                |list, value| list.zip_with(&list.is_not_null(), value).map(Some)))
        }
        "LIST_REPLACE" | "ARRAY_REPLACE" => {
            require_args(name, args, 3)?;
            if is_untyped_empty_array(func, 0) {
                return Err(ExpressionError::UnsupportedOperation(
                    "LIST_REPLACE cannot infer an element type for an untyped empty list; cast it to a list type"
                        .to_string(),
                ));
            }
            let mapping = polars_lazy::dsl::as_struct(vec![
                args[1].clone().alias("old"), args[2].clone().alias("new"),
            ]);
            Ok(map_list_binary(args[0].clone(), mapping,
                |inner, _| Ok(inner.clone()),
                |list, mapping| {
                    // Schema probes have zero rows; native replacement expects one mapping row.
                    if mapping.is_empty() { return Ok(Some(list.clone())); }
                    let empty_row = matches!(
                        list.get(0),
                        Ok(polars::prelude::AnyValue::List(values)) if values.is_empty()
                    );
                    if list.is_empty() || empty_row || list.dtype() == &DataType::Null {
                        return Ok(Some(list.clone()));
                    }
                    let mapping = mapping.struct_()?;
                    // An untyped all-NULL list can only match a NULL search value.
                    if matches!(list.dtype(), DataType::List(inner) if **inner == DataType::Null)
                        && mapping.field_by_name("old")?.dtype() != &DataType::Null
                    {
                        return Ok(Some(list.clone()));
                    }
                    let as_mapping = |value: Series| -> PolarsResult<Series> {
                        if value.dtype().is_list() { Ok(value) }
                        else { Ok(Series::new(PlSmallStr::EMPTY, [value])) }
                    };
                    let old = as_mapping(mapping.field_by_name("old")?)?;
                    let new = as_mapping(mapping.field_by_name("new")?)?;
                    polars::prelude::replace(list, old.list()?, new.list()?).map(Some)
                }))
        }
        "LIST_COUNT" | "ARRAY_COUNT" => {
            if args.len() == 1 {
                return Ok(nullable_list_input(args[0].clone())
                    .list()
                    .drop_nulls()
                    .list()
                    .len()
                    .cast(DataType::Int64));
            }
            require_args(name, args, 2)?;
            Ok(sql_list_count(args[0].clone(), args[1].clone()))
        }
        "LIST_SYMMETRIC_DIFFERENCE" => {
            require_args(name, args, 2)?;
            Ok(sql_list_set(args[0].clone(), args[1].clone(), polars::prelude::SetOperation::SymmetricDifference))
        }
        "LIST_SHIFT" | "ARRAY_SHIFT" => {
            require_args(name, args, 2)?;
            Ok(nullable_list_input(args[0].clone()).list().shift(args[1].clone().strict_cast(DataType::Int64)))
        }
        "ARRAY_RANGE" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let step = args.get(2).cloned().unwrap_or_else(|| lit(1_i64));
            Ok(polars_lazy::dsl::int_ranges(
                args[0].clone(),
                args[1].clone(),
                step,
                DataType::Int64,
            ))
        }
        "RANGE" => {
            if args.is_empty() || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            let (start, end) = if args.len() == 1 {
                (lit(0_i64), args[0].clone())
            } else {
                (args[0].clone(), args[1].clone())
            };
            let step = args.get(2).cloned().unwrap_or_else(|| lit(1_i64));
            if func.args.get(2).is_none() || function_argument_i64(func, 2).is_some() {
                if function_argument_i64(func, 2) == Some(0) {
                    // DuckDB returns an empty list for a zero step.
                    return Ok(polars_lazy::dsl::int_ranges(lit(1_i64), lit(0_i64), lit(1_i64), DataType::Int64));
                }
                return Ok(polars_lazy::dsl::int_ranges(start, end, step, DataType::Int64));
            }
            Ok(sql_int_ranges_allowing_zero_step(start, end, step, false))
        }
        "GENERATE_SERIES" => {
            if args.is_empty() || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            let (start, end) = if args.len() == 1 {
                (lit(0_i64), args[0].clone())
            } else {
                (args[0].clone(), args[1].clone())
            };
            let step = args.get(2).cloned().unwrap_or_else(|| lit(1_i64));
            if func.args.get(2).is_none() || function_argument_i64(func, 2).is_some() {
                if function_argument_i64(func, 2) == Some(0) {
                    // DuckDB returns an empty list for a zero step.
                    return Ok(polars_lazy::dsl::int_ranges(lit(1_i64), lit(0_i64), lit(1_i64), DataType::Int64));
                }
                // GENERATE_SERIES includes its end; int_ranges excludes it.
                let direction = match function_argument_i64(func, 2) {
                    Some(step) => lit(i64::from(step > 0) - i64::from(step < 0)),
                    None => when(step.clone().gt(lit(0_i64))).then(lit(1_i64)).otherwise(lit(-1_i64)),
                };
                return Ok(polars_lazy::dsl::int_ranges(start, end + direction, step, DataType::Int64));
            }
            Ok(sql_int_ranges_allowing_zero_step(start, end, step, true))
        }
        "ARRAY_REPEAT" => {
            require_args(name, args, 2)?;
            // Unsigned casts truncate negative fractions between -1 and 0 to zero.
            let count = if function_argument_i64(func, 1).is_some() {
                args[1].clone()
            } else {
                args[1].clone().map(
                    |column| {
                        let negative = match column.dtype() {
                            DataType::Float32 => column.f32()?.iter().flatten().any(|value| value < 0.0),
                            DataType::Float64 => column.f64()?.iter().flatten().any(|value| value < 0.0),
                            _ => false,
                        };
                        if negative {
                            return Err(PolarsError::ComputeError(
                                "ARRAY_REPEAT count must be zero or greater".into(),
                            ));
                        }
                        Ok(column)
                    },
                    |_, field| materialized_output_field(field),
                )
            };
            Ok(args[0].clone().repeat_by(count))
        }
        "LIST_GATHER_EVERY" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let offset = args.get(2).cloned().unwrap_or_else(|| lit(0_i64));
            Ok(nullable_list_input(args[0].clone()).list().gather_every(args[1].clone(), offset))
        }
        "LIST_NULL_COUNT" | "ARRAY_NULL_COUNT" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone())
                .list()
                .eval(
                    polars_lazy::dsl::element()
                        .is_null()
                        .cast(DataType::Int64),
                )
                .list()
                .sum()
                .cast(DataType::Int64))
        }
        "LIST_POSITION" | "ARRAY_POSITION" => {
            require_args(name, args, 2)?;
            Ok(list_position(args[0].clone(), args[1].clone()))
        }
        "LIST_INDEXOF" | "ARRAY_INDEXOF" => {
            require_args(name, args, 2)?;
            Ok(list_indexof(args[0].clone(), args[1].clone()))
        }
        "ARRAY_TO_LIST" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| column.cast(&array_to_list_dtype(column.dtype().clone())?),
                |_, field| Ok(Field::new(field.name().clone(), array_to_list_dtype(field.dtype().clone().materialize_unknown(false)?)?)),
            ))
        }
        "LIST_TO_ARRAY" => {
            require_args(name, args, 2)?;
            let width = args[1].extract_usize().map_err(|error| {
                ExpressionError::UnsupportedOperation(format!(
                    "LIST_TO_ARRAY width must be a literal integer: {error}"
                ))
            })?;
            if width == 0 {
                return Err(ExpressionError::UnsupportedOperation(
                    "LIST_TO_ARRAY width must be greater than zero".to_string(),
                ));
            }
            Ok(nullable_list_input(args[0].clone()).list().to_array(width))
        }
        "LIST_AGGR" | "LIST_AGGREGATE" | "ARRAY_AGGR" | "ARRAY_AGGREGATE" | "AGGREGATE" => {
            require_args(name, args, 2)?;
            let aggregate = sql_string_literal(func, 1, name)?.to_ascii_lowercase();
            let list = nullable_list_input(args[0].clone()).list().drop_nulls();
            // DuckDB returns NULL (not zero) when there is no non-NULL value to aggregate.
            let nonempty = list.clone().list().len().cast(DataType::Int64).gt(lit(0_i64));
            let aggregate_or_null = |value: Expr| when(nonempty.clone()).then(value).otherwise(lit(NULL));
            match aggregate.as_str() {
                "sum" => Ok(when(nonempty.clone()).then(list_sum_expr(list, "LIST_AGGREGATE sum")).otherwise(lit(NULL))),
                "product" => Ok(when(nonempty.clone()).then(list_product_float_expr(list)).otherwise(lit(NULL))),
                "any_value" | "first" => Ok(when(nonempty.clone()).then(list.list().first()).otherwise(lit(NULL))),
                "list" => {
                    let original = nullable_list_input(args[0].clone());
                    Ok(when(original.clone().list().len().gt(lit(0_i64))).then(original).otherwise(lit(NULL)))
                }
                "count_if" => Ok(when(nonempty.clone()).then(list.list().eval(polars_lazy::dsl::element().cast(DataType::Int64)).list().sum()).otherwise(lit(NULL))),
                "bool_and" => Ok(when(nonempty.clone()).then(list.list().eval(polars_lazy::dsl::element().all(true)).list().first()).otherwise(lit(NULL))),
                "bool_or" => Ok(when(nonempty.clone()).then(list.list().eval(polars_lazy::dsl::element().any(true)).list().first()).otherwise(lit(NULL))),
                "string_agg" => Ok(when(nonempty.clone()).then(join_string_lists(
                    list.list().eval(polars_lazy::dsl::element().cast(DataType::String)),
                    lit(","),
                    true,
                )).otherwise(lit(NULL))),
                "last" => Ok(when(nonempty.clone()).then(list.list().last()).otherwise(lit(NULL))),
                "var_pop" => Ok(aggregate_or_null(list.list().var(0))),
                "stddev_pop" => Ok(aggregate_or_null(list.list().std(0))),
                "mode" => Ok(when(nonempty.clone()).then(list.list().eval(polars_lazy::dsl::element().mode(true).first()).list().first()).otherwise(lit(NULL))),
                "bit_and" => Ok(when(nonempty.clone()).then(list_reduce_bitwise_expr(list, None, BitwiseReducer::And)).otherwise(lit(NULL))),
                "bit_or" => Ok(when(nonempty.clone()).then(list_reduce_bitwise_expr(list, None, BitwiseReducer::Or)).otherwise(lit(NULL))),
                "bit_xor" => Ok(when(nonempty.clone()).then(list_reduce_bitwise_expr(list, None, BitwiseReducer::Xor)).otherwise(lit(NULL))),
                "avg" | "mean" => Ok(aggregate_or_null(list.list().mean())),
                "min" => Ok(aggregate_or_null(list.list().min())),
                "max" => Ok(aggregate_or_null(list.list().max())),
                "median" => Ok(aggregate_or_null(list.list().median())),
                "count" => Ok(list.list().len().cast(DataType::Int64)),
                "stddev_samp" | "stddev" => Ok(aggregate_or_null(list.list().std(1))),
                "variance" | "var_samp" => Ok(aggregate_or_null(list.list().var(1))),
                other => Err(ExpressionError::UnsupportedOperation(format!(
                    "LIST_AGGR aggregate '{other}' is not supported; use sum, product, avg, min, max, count, median, stddev_samp, stddev_pop, variance, var_pop, any_value, first, last, mode, list, string_agg, bool_and, bool_or, count_if, bit_and, bit_or, or bit_xor"
                ))),
            }
        }
        "LIST_SELECT" | "ARRAY_SELECT" | "LIST_WHERE" | "ARRAY_WHERE" => {
            require_args(name, args, 2)?;
            Ok(list_select_or_where(
                args[0].clone(),
                args[1].clone(),
                name == "LIST_WHERE" || name == "ARRAY_WHERE",
            ))
        }
        "LIST_GATHER" | "ARRAY_GATHER" => {
            require_args(name, args, 2)?;
            let indices = nullable_list_input(args[1].clone())
                .list()
                .eval(polars_lazy::dsl::element().cast(DataType::Int64));
            Ok(map_list_binary(args[0].clone(), indices,
                |inner, _| Ok(inner.clone()),
                |list, indices| {
                    let Some(indices) = indices.list()?.amortized_iter().next().flatten() else { return Ok(None); };
                    let indices = polars::prelude::convert_and_bound_index(indices.as_ref(), list.len(), true)?;
                    list.take(&indices).map(Some)
                }))
        }
        "LIST_DIFF" | "ARRAY_DIFF" => {
            require_args(name, args, 2)?;
            if let Ok(n) = args[1].extract_i64() {
                return Ok(nullable_list_input(args[0].clone())
                    .list().diff(n, polars::series::ops::NullBehavior::Ignore));
            }
            Ok(map_list_binary(args[0].clone(), args[1].clone(),
                |inner, lag| {
                    if !lag.is_integer() && !matches!(lag, DataType::Null) {
                        return Err(PolarsError::SchemaMismatch("list difference lag must be an integer or NULL".into()));
                    }
                    polars::prelude::diff(&Series::new_empty(PlSmallStr::EMPTY, inner), 1,
                        polars::series::ops::NullBehavior::Ignore).map(|values| values.dtype().clone())
                },
                |list, lag| {
                    if lag.is_empty() { return Ok(None); }
                    let lag = lag.strict_cast(&DataType::Int64)?;
                    let Some(lag) = lag.i64()?.get(0) else { return Ok(None); };
                    polars::prelude::diff(list, lag, polars::series::ops::NullBehavior::Ignore).map(Some)
                }))
        }
        "ARRAY_FLATTEN" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone())
                .list()
                .eval(polars_lazy::dsl::element().explode(ExplodeOptions {
                    empty_as_null: false,
                    keep_nulls: true,
                })))
        }
        "LIST_REVERSE" | "ARRAY_REVERSE" => {
            require_args(name, args, 1)?;
            Ok(nullable_list_input(args[0].clone())
                .list()
                .eval(polars_lazy::dsl::element().reverse()))
        }
        "ENCODE" => {
            require_args(name, args, 1)?;
            Ok(string_pattern_input(args[0].clone()).map(
                |column| {
                    let text = column.str()?;
                    let rows: Vec<Option<Vec<u8>>> = text.iter().map(|value| value.map(|text| text.as_bytes().to_vec())).collect();
                    Ok(BinaryChunked::from_iter_options(column.name().clone(), rows.iter().map(|value| value.as_deref())).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Binary)),
            ))
        }
        "DECODE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    if column.dtype() == &DataType::String {
                        if column.str()?.iter().flatten().any(|text| !text.is_ascii()) {
                            return Err(PolarsError::ComputeError("DECODE requires ASCII text or a BLOB".into()));
                        }
                        return Ok(column);
                    }
                    if column.dtype() == &DataType::Null {
                        return column.cast(&DataType::String);
                    }
                    let binary = column.binary()?;
                    let mut values = Vec::with_capacity(binary.len());
                    for value in binary.iter() {
                        values.push(match value {
                            Some(bytes) => Some(String::from_utf8(bytes.to_vec()).map_err(|error| {
                                PolarsError::ComputeError(format!("DECODE requires valid UTF-8: {error}").into())
                            })?),
                            None => None,
                        });
                    }
                    Ok(StringChunked::from_iter_options(column.name().clone(), values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "HEX" | "TO_HEX" | "BIN" | "TO_BINARY" => {
            // DuckDB: an integer's two's-complement digits, otherwise the text's UTF-8 bytes.
            require_args(name, args, 1)?;
            let binary = matches!(name, "BIN" | "TO_BINARY");
            let hex_binary = matches!(name, "HEX" | "TO_HEX");
            Ok(args[0].clone().map(
                move |column| {
                    let name = column.name().clone();
                    if column.dtype().is_integer() {
                        let numbers = column.cast(&DataType::Int64)?;
                        let values = numbers.i64()?.iter().map(|value| value.map(|number| crate::adapters::integer_digits(number, binary)));
                        return Ok(StringChunked::from_iter_options(name, values).into_column());
                    }
                    if hex_binary && column.dtype() == &DataType::Binary {
                        let values = column.binary()?.iter().map(|value| value.map(crate::adapters::hex_encode_bytes));
                        return Ok(StringChunked::from_iter_options(name, values).into_column());
                    }
                    let text = column.cast(&DataType::String)?;
                    let values = text.str()?.iter().map(|value| value.map(|text| crate::adapters::byte_digits(text, binary)));
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "FORMATREADABLEDECIMALSIZE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().strict_cast(DataType::Int64).map(
                |column| {
                    let name = column.name().clone();
                    let values = column.i64()?.iter().map(|value| value.map(crate::adapters::format_decimal_bytes));
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "PARSE_FORMATTED_BYTES" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        match value {
                            Some(text) => values.push(Some(crate::adapters::parse_formatted_bytes(text).map_err(|detail| {
                                polars_err!(ComputeError: "{detail}")
                            })?)),
                            None => values.push(None),
                        }
                    }
                    Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "FORMAT_BYTES" | "FORMAT_READABLE_SIZE" | "FORMATREADABLESIZE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().strict_cast(DataType::Int64).map(
                |column| {
                    let name = column.name().clone();
                    let values = column.i64()?.iter().map(|value| value.map(crate::adapters::format_bytes));
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "UNHEX" | "FROM_HEX" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(text) => Some(crate::adapters::unhex(text).map_err(|detail| polars_err!(ComputeError: "UNHEX cannot decode '{text}': {detail}"))?),
                        });
                    }
                    Ok(BinaryChunked::from_iter_options(name, values.iter().map(|value| value.as_deref())).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Binary)),
            ))
        }
        "TO_BASE64" | "BASE64" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let name = column.name().clone();
                    let values: Vec<Option<String>> = if column.dtype() == &DataType::Binary {
                        column
                            .binary()?
                            .iter()
                            .map(|value| value.map(crate::adapters::base64_encode_bytes))
                            .collect()
                    } else {
                        let text = column.cast(&DataType::String)?;
                        text.str()?.iter().map(|value| value.map(|text| crate::adapters::base64_encode_bytes(text.as_bytes()))).collect()
                    };
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "FROM_BINARY" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(text) => Some(crate::adapters::from_binary_digits(text).map_err(|detail| polars_err!(ComputeError: "FROM_BINARY cannot decode '{text}': {detail}"))?),
                        });
                    }
                    Ok(BinaryChunked::from_iter_options(name, values.iter().map(|value| value.as_deref())).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Binary)),
            ))
        }
        "FROM_BASE64" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(text) => Some(crate::adapters::base64_decode_bytes(text).map_err(|detail| polars_err!(ComputeError: "FROM_BASE64 cannot decode '{text}': {detail}"))?),
                        });
                    }
                    Ok(BinaryChunked::from_iter_options(name, values.iter().map(|value| value.as_deref())).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Binary)),
            ))
        }
        "URL_ENCODE" | "URL_DECODE" | "NFC_NORMALIZE" | "STRIP_ACCENTS" => {
            // Text codecs over the value's UTF-8 text; NULL stays NULL. Decoding
            // input that is not valid (or not UTF-8 once decoded) fails the query.
            require_args(name, args, 1)?;
            let function = name.to_string();
            Ok(args[0].clone().cast(DataType::String).map(
                move |column| {
                    let name = column.name().clone();
                    let failure = |detail: &str, value: &str| {
                        polars_err!(ComputeError: "{function} cannot decode '{value}': {detail}")
                    };
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        let Some(value) = value else {
                            values.push(None);
                            continue;
                        };
                        let converted =
                            crate::adapters::text_codec(&function, value).map_err(|detail| failure(detail, value))?;
                        values.push(Some(converted));
                    }
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "JSON_MERGE_PATCH" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let target = columns[0].str()?;
                    let patch = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let target_text = if target.len() == 1 { target.get(0) } else { target.get(row) };
                        let patch_text = if patch.len() == 1 { patch.get(0) } else { patch.get(row) };
                        let (Some(target_text), Some(patch_text)) = (target_text, patch_text) else {
                            values.push(None);
                            continue;
                        };
                        let target = parse_json_text(target_text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_MERGE_PATCH cannot parse '{target_text}': {error}"))?;
                        let patch = parse_json_text(patch_text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_MERGE_PATCH cannot parse '{patch_text}': {error}"))?;
                        values.push(Some(render_json(&json_merge_patch(target, patch))));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_OBJECT" => {
            if args.is_empty() {
                return Ok(lit("{}"));
            }
            if args.len() % 2 != 0 {
                return Err(ExpressionError::UnsupportedOperation(
                    "JSON_OBJECT requires an even number of arguments".to_string(),
                ));
            }
            let pairs = args.len() / 2;
            Ok(args[0].clone().map_many(
                move |columns| {
                    if columns.iter().step_by(2).any(|column| !column.dtype().is_string()) {
                        return Err(polars::error::PolarsError::ComputeError(
                            "JSON_OBJECT keys must be text".into(),
                        ));
                    }
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut rows_values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let mut object = serde_json::Map::new();
                        for pair in 0..pairs {
                            let key_column = &columns[pair * 2];
                            let value_column = &columns[pair * 2 + 1];
                            let key_index = if key_column.len() == 1 { 0 } else { row };
                            let value_index = if value_column.len() == 1 { 0 } else { row };
                            let Some(key) = key_column.str()?.get(key_index) else {
                                return Err(polars::error::PolarsError::ComputeError(
                                    "JSON_OBJECT keys must not be NULL".into(),
                                ));
                            };
                            object.insert(key.to_string(), json_from_any(value_column.get(value_index)?)?);
                        }
                        rows_values.push(Some(render_json(&serde_json::Value::Object(object))));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), rows_values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_ARRAY" => {
            if args.is_empty() {
                return Ok(lit("[]"));
            }
            Ok(args[0].clone().map_many(
                |columns| {
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let mut items = Vec::with_capacity(columns.len());
                        for column in columns.iter() {
                            let index = if column.len() == 1 { 0 } else { row };
                            items.push(json_from_any(column.get(index)?)?);
                        }
                        values.push(Some(render_json(&serde_json::Value::Array(items))));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_PRETTY" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    if !column.dtype().is_string() {
                        return Err(polars::error::PolarsError::ComputeError(
                            format!("JSON_PRETTY expects text, got {}", column.dtype()).into(),
                        ));
                    }
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(text) => {
                                let json = parse_json_text(text)
                                    .map_err(|error| polars_err!(ComputeError: "JSON_PRETTY cannot parse '{text}': {error}"))?;
                                let pretty = render_json_pretty(&json);
                                let mut output = String::with_capacity(pretty.len() * 2);
                                for line in pretty.lines() {
                                    let trimmed = line.trim_start_matches(' ');
                                    let raw_nonfinite = is_json_nonfinite_word(trimmed.trim_end_matches(','));
                                    if raw_nonfinite {
                                        output.push_str(trimmed);
                                    } else {
                                        let indent = line.len() - trimmed.len();
                                        output.extend(std::iter::repeat_n(' ', indent * 2));
                                        output.push_str(trimmed);
                                    }
                                    output.push('\n');
                                }
                                output.pop();
                                Some(output)
                            }
                        });
                    }
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "JSON_QUOTE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let name = column.name().clone();
                    let values: Vec<Option<String>> = column
                        .as_materialized_series()
                        .iter()
                        .map(|value| if value.is_null() { Ok(None) } else { Ok(Some(render_json(&json_from_any(value)?))) })
                        .collect::<polars::error::PolarsResult<Vec<_>>>()?;
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "JSON_EXISTS" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let json = columns[0].str()?;
                    let path = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let json_text = if json.len() == 1 { json.get(0) } else { json.get(row) };
                        let path_text = if path.len() == 1 { path.get(0) } else { path.get(row) };
                        let (Some(text), Some(path)) = (json_text, path_text) else {
                            values.push(None);
                            continue;
                        };
                        let value = parse_json_text(text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_EXISTS cannot parse '{text}': {error}"))?;
                        values.push(Some(json_path_value(&value, path)
                            .map_err(|detail| polars_err!(ComputeError: "JSON_EXISTS path '{path}': {detail}"))?
                            .is_some()));
                    }
                    Ok(BooleanChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Boolean)),
            ))
        }
        "JSON_CONTAINS" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let haystack = columns[0].str()?;
                    let needle = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let haystack_text = if haystack.len() == 1 { haystack.get(0) } else { haystack.get(row) };
                        let needle_text = if needle.len() == 1 { needle.get(0) } else { needle.get(row) };
                        let (Some(haystack_text), Some(needle_text)) = (haystack_text, needle_text) else {
                            values.push(None);
                            continue;
                        };
                        let haystack = parse_json_text(haystack_text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_CONTAINS cannot parse '{haystack_text}': {error}"))?;
                        let needle = parse_json_text(needle_text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_CONTAINS cannot parse '{needle_text}': {error}"))?;
                        values.push(Some(json_contains(&haystack, &needle)));
                    }
                    Ok(BooleanChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Boolean)),
            ))
        }
        "JSON_VALUE" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let json = columns[0].str()?;
                    let path = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let json_text = if json.len() == 1 { json.get(0) } else { json.get(row) };
                        let path_text = if path.len() == 1 { path.get(0) } else { path.get(row) };
                        let (Some(text), Some(path)) = (json_text, path_text) else {
                            values.push(None);
                            continue;
                        };
                        let value = parse_json_text(text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_VALUE cannot parse '{text}': {error}"))?;
                        let selected = json_path_value(&value, path)
                            .map_err(|detail| polars_err!(ComputeError: "JSON_VALUE path '{path}': {detail}"))?;
                        values.push(selected.and_then(|result| {
                            if result.wildcard {
                                return Some(render_json_path(&result.value, true));
                            }
                            match result.value.as_ref() {
                                serde_json::Value::Null | serde_json::Value::Array(_) | serde_json::Value::Object(_) => None,
                                other => Some(render_json(other)),
                            }
                        }));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_EXTRACT" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let json = columns[0].str()?;
                    let path = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let json_text = if json.len() == 1 { json.get(0) } else { json.get(row) };
                        let path_text = if path.len() == 1 { path.get(0) } else { path.get(row) };
                        let (Some(text), Some(path)) = (json_text, path_text) else {
                            values.push(None);
                            continue;
                        };
                        let value = parse_json_text(text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_EXTRACT cannot parse '{text}': {error}"))?;
                        let selected = json_path_value(&value, path)
                            .map_err(|detail| polars_err!(ComputeError: "JSON_EXTRACT path '{path}': {detail}"))?;
                        values.push(selected.map(|result| render_json_path(&result.value, result.wildcard)));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_EXTRACT_STRING" => {
            require_args(name, args, 2)?;
            Ok(args[0].clone().map_many(
                |columns| {
                    let json = columns[0].str()?;
                    let path = columns[1].str()?;
                    let rows = columns.iter().map(Column::len).max().unwrap_or(0);
                    let mut values = Vec::with_capacity(rows);
                    for row in 0..rows {
                        let json_text = if json.len() == 1 { json.get(0) } else { json.get(row) };
                        let path_text = if path.len() == 1 { path.get(0) } else { path.get(row) };
                        let (Some(text), Some(path)) = (json_text, path_text) else {
                            values.push(None);
                            continue;
                        };
                        let value = parse_json_text(text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_EXTRACT_STRING cannot parse '{text}': {error}"))?;
                        let selected = json_path_value(&value, path)
                            .map_err(|detail| polars_err!(ComputeError: "JSON_EXTRACT_STRING path '{path}': {detail}"))?;
                        values.push(selected.and_then(|result| {
                            if result.wildcard {
                                return Some(render_json_path(&result.value, true));
                            }
                            match result.value.as_ref() {
                                serde_json::Value::Null => None,
                                serde_json::Value::String(text) => Some(json_nonfinite_marker(text).map_or_else(|| text.clone(), str::to_string)),
                                serde_json::Value::Bool(flag) => Some(flag.to_string()),
                                serde_json::Value::Number(number) => Some(number.to_string()),
                                other => Some(render_json(other)),
                            }
                        }));
                    }
                    Ok(StringChunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
            ))
        }
        "JSON_STRUCTURE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    if !column.dtype().is_string() {
                        return Err(polars::error::PolarsError::ComputeError(
                            format!("JSON_STRUCTURE expects text, got {}", column.dtype()).into(),
                        ));
                    }
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(text) => {
                                let json = parse_json_text(text)
                                    .map_err(|error| polars_err!(ComputeError: "JSON_STRUCTURE cannot parse '{text}': {error}"))?;
                                Some(render_json(&json_structure_value(json)))
                            }
                        });
                    }
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "JSON_KEYS" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    if !column.dtype().is_string() {
                        return Err(polars::error::PolarsError::ComputeError(
                            format!("JSON_KEYS expects text, got {}", column.dtype()).into(),
                        ));
                    }
                    let name = column.name().clone();
                    let mut lists: Vec<Option<Series>> = Vec::with_capacity(column.len());
                    for value in column.str()?.iter() {
                        let Some(text) = value else {
                            lists.push(None);
                            continue;
                        };
                        let json = parse_json_text(text)
                            .map_err(|error| polars_err!(ComputeError: "JSON_KEYS cannot parse '{text}': {error}"))?;
                        let keys: Vec<String> = match json {
                            serde_json::Value::Object(object) => object.keys().cloned().collect(),
                            _ => Vec::new(),
                        };
                        lists.push(Some(Series::new(PlSmallStr::EMPTY, keys)));
                    }
                    Ok(ListChunked::from_iter(lists).with_name(name).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::List(Box::new(DataType::String)))),
            ))
        }
        "JSON_VALID" | "JSON_TYPE" | "JSON_ARRAY_LENGTH" => {
            require_args(name, args, 1)?;
            let function = name.to_string();
            let output = name.to_string();
            Ok(args[0].clone().map(
                move |column| {
                    if !column.dtype().is_string() {
                        return Err(polars::error::PolarsError::ComputeError(
                            format!("{function} expects text, got {}", column.dtype()).into(),
                        ));
                    }
                    let name = column.name().clone();
                    let parse = |text: &str| parse_json_text(text);
                    match function.as_str() {
                        "JSON_VALID" => {
                            let values: Vec<Option<bool>> = column.str()?.iter().map(|value| value.map(|text| parse(text).is_ok())).collect();
                            Ok(BooleanChunked::from_iter_options(name, values.into_iter()).into_column())
                        }
                        "JSON_ARRAY_LENGTH" => {
                            let mut values = Vec::with_capacity(column.len());
                            for value in column.str()?.iter() {
                                values.push(match value {
                                    None => None,
                                    Some(text) => Some(match parse(text).map_err(|error| polars_err!(ComputeError: "JSON_ARRAY_LENGTH cannot parse '{text}': {error}"))? {
                                        serde_json::Value::Array(items) => i64::try_from(items.len()).unwrap_or(i64::MAX),
                                        _ => 0,
                                    }),
                                });
                            }
                            Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                        }
                        _ => {
                            let mut values = Vec::with_capacity(column.len());
                            for value in column.str()?.iter() {
                                values.push(match value {
                                    None => None,
                                    Some(text) => {
                                        let json = parse(text).map_err(|error| polars_err!(ComputeError: "JSON_TYPE cannot parse '{text}': {error}"))?;
                                        Some(json_type_name(&json))
                                    }
                                });
                            }
                            Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                        }
                    }
                },
                move |_, field| {
                    let dtype = match output.as_str() {
                        "JSON_VALID" => DataType::Boolean,
                        "JSON_ARRAY_LENGTH" => DataType::Int64,
                        _ => DataType::String,
                    };
                    Ok(Field::new(field.name().clone(), dtype))
                },
            ))
        }
        "TYPEOF" => {
            // The argument's type under DuckDB's names, one value per row.
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let type_name = duckdb_type_name(column.dtype());
                    Ok(Column::new_scalar(column.name().clone(), Scalar::new(DataType::String, AnyValue::StringOwned(type_name.into())), column.len()))
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "HASH" => {
            if args.is_empty() {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: 0,
                });
            }
            Ok(args[0].clone().map_many(
                |columns| {
                    let mut rows = 1usize;
                    for column in columns.iter() {
                        if column.len() > 1 {
                            if rows > 1 && rows != column.len() {
                                return Err(PolarsError::ShapeMismatch(
                                    "HASH arguments must have matching lengths or be scalar".into(),
                                ));
                            }
                            rows = column.len();
                        }
                    }
                    if columns.iter().any(Column::is_empty) {
                        rows = 0;
                    }
                    let mut values = Vec::with_capacity(rows);
                    for index in 0..rows {
                        let mut hash = 0_u64;
                        for column in columns.iter() {
                            let value = column.get(if column.len() == 1 { 0 } else { index })?;
                            hash = duckdb_combine_hash(hash, duckdb_hash_value(&value)?);
                        }
                        values.push(Some(hash));
                    }
                    Ok(UInt64Chunked::from_iter_options(columns[0].name().clone(), values.into_iter()).into_column())
                },
                &args[1..],
                |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::UInt64)),
            ))
        }
        "MD5_NUMBER" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let name = column.name().clone();
                    let values: Vec<Option<u128>> = if column.dtype() == &DataType::Binary {
                        column
                            .binary()?
                            .iter()
                            .map(|value| value.map(crate::adapters::md5_number_bytes))
                            .collect()
                    } else {
                        let text = column.as_materialized_series().cast(&DataType::String)?;
                        text.str()?.iter().map(|value| value.map(crate::adapters::md5_number)).collect()
                    };
                    Ok(polars_core::datatypes::UInt128Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::UInt128)),
            ))
        }
        "MD5" | "SHA1" | "SHA256" => {
            // Lowercase hex digest of the value's UTF-8 text; NULL stays NULL.
            require_args(name, args, 1)?;
            let algorithm = name.to_string();
            Ok(args[0].clone().map(
                move |column| {
                    let name = column.name().clone();
                    let digest = |text: &str| match algorithm.as_str() {
                        "MD5" => crate::adapters::hex_digest(text, false),
                        "SHA1" => crate::adapters::hex_sha1(text),
                        _ => crate::adapters::hex_digest(text, true),
                    };
                    let values: Vec<Option<String>> = if column.dtype() == &DataType::Binary {
                        column
                            .binary()?
                            .iter()
                            .map(|value| {
                                value.map(|bytes| match algorithm.as_str() {
                                    "MD5" => crate::adapters::hex_digest_bytes(bytes, false),
                                    "SHA1" => crate::adapters::hex_sha1_bytes(bytes),
                                    _ => crate::adapters::hex_digest_bytes(bytes, true),
                                })
                            })
                            .collect()
                    } else {
                        let text = cast_series_to_text(column.as_materialized_series())?;
                        text.iter().map(|value| value.map(digest)).collect()
                    };
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "LENGTH_GRAPHEME" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    use unicode_segmentation::UnicodeSegmentation as _;
                    let values = column
                        .str()?
                        .iter()
                        .map(|value| value.map(|text| i64::try_from(text.graphemes(true).count()).unwrap_or(i64::MAX)));
                    Ok(Int64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "LEFT_GRAPHEME" | "RIGHT_GRAPHEME" => {
            require_args(name, args, 2)?;
            let keep_left = name == "LEFT_GRAPHEME";
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().cast(DataType::String).alias("text"),
                args[1].clone().strict_cast(DataType::Int64).alias("count"),
            ])
            .map(
                move |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (text, count) = (pair.field_by_name("text")?, pair.field_by_name("count")?);
                    use unicode_segmentation::UnicodeSegmentation as _;
                    let mut values = Vec::with_capacity(column.len());
                    for (text, count) in text.str()?.iter().zip(count.i64()?.iter()) {
                        let (Some(text), Some(count)) = (text, count) else {
                            values.push(None);
                            continue;
                        };
                        let clusters: Vec<&str> = text.graphemes(true).collect();
                        let length = clusters.len();
                        let take = if count >= 0 {
                            usize::try_from(count).map_or(length, |count| count.min(length))
                        } else {
                            length.saturating_sub(usize::try_from(count.unsigned_abs()).unwrap_or(length))
                        };
                        let selected = if keep_left {
                            clusters[..take].concat()
                        } else {
                            clusters[length - take..].concat()
                        };
                        values.push(Some(selected));
                    }
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "BAR" => {
            if args.len() < 3 || args.len() > 4 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 3,
                    actual: args.len(),
                });
            }
            let width = args.get(3).cloned().unwrap_or_else(|| lit(80_i64)).cast(DataType::Int64);
            Ok(polars_lazy::dsl::as_struct(vec![
                cast_to_float_trimming_text(args[0].clone()).alias("value"),
                cast_to_float_trimming_text(args[1].clone()).alias("min"),
                cast_to_float_trimming_text(args[2].clone()).alias("max"),
                width.alias("width"),
            ])
            .map(
                |column| {
                    let struct_chunked = column.struct_()?;
                    let (value, minimum, maximum, width) = (
                        struct_chunked.field_by_name("value")?,
                        struct_chunked.field_by_name("min")?,
                        struct_chunked.field_by_name("max")?,
                        struct_chunked.field_by_name("width")?,
                    );
                    const BLOCKS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];
                    let mut values = Vec::with_capacity(column.len());
                    for (((value, minimum), maximum), width) in value
                        .f64()?
                        .iter()
                        .zip(minimum.f64()?.iter())
                        .zip(maximum.f64()?.iter())
                        .zip(width.i64()?.iter())
                    {
                        let (Some(value), Some(minimum), Some(maximum), Some(width)) =
                            (value, minimum, maximum, width)
                        else {
                            values.push(None);
                            continue;
                        };
                        if width < 1 {
                            return Err(PolarsError::ComputeError(
                                "Max bar width must be >= 1".into(),
                            ));
                        }
                        let width = usize::try_from(width).map_err(|_| {
                            PolarsError::ComputeError("Max bar width is too large".into())
                        })?;
                        let fraction = if maximum > minimum {
                            ((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let exact = fraction * width as f64;
                        let full = exact.floor() as usize;
                        let partial = (((exact - full as f64) * 8.0).floor() as usize).min(7);
                        let mut bar = String::with_capacity(width * 3);
                        bar.extend(std::iter::repeat_n('█', full.min(width)));
                        if partial > 0 && full < width {
                            bar.push(BLOCKS[partial - 1]);
                        }
                        while bar.chars().count() < width {
                            bar.push(' ');
                        }
                        values.push(Some(bar));
                    }
                    Ok(StringChunked::from_iter_options(column.name().clone(), values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "EQUI_WIDTH_BINS" => {
            require_args(name, args, 4)?;
            let extras: Vec<Expr> = args[1..4].to_vec();
            Ok(args[0].clone().map_many(
                move |columns| {
                    let name = columns[0].name().clone();
                    let mut rows = 1usize;
                    for column in columns.iter() {
                        if column.len() > 1 {
                            if rows > 1 && rows != column.len() {
                                return Err(PolarsError::ShapeMismatch(
                                    "EQUI_WIDTH_BINS arguments must have matching lengths or be scalar".into(),
                                ));
                            }
                            rows = column.len();
                        }
                    }
                    if columns.iter().any(Column::is_empty) {
                        rows = 0;
                    }
                    let date = columns[0].dtype() == &DataType::Date && columns[1].dtype() == &DataType::Date;
                    let timestamp = matches!(columns[0].dtype(), DataType::Datetime(_, _))
                        && matches!(columns[1].dtype(), DataType::Datetime(_, _));
                    let use_double = !date && !timestamp && (!columns[0].dtype().is_integer() || !columns[1].dtype().is_integer());
                    let inner = if date {
                        DataType::Date
                    } else if timestamp {
                        DataType::Datetime(TimeUnit::Microseconds, None)
                    } else if use_double {
                        DataType::Float64
                    } else {
                        DataType::Int64
                    };
                    let mut output = polars_core::chunked_array::builder::get_list_builder(
                        &inner,
                        columns[0].len().max(rows),
                        rows,
                        name.clone(),
                    );
                    for index in 0..rows {
                        let min_value = columns[0].get(if columns[0].len() == 1 { 0 } else { index })?;
                        let max_value = columns[1].get(if columns[1].len() == 1 { 0 } else { index })?;
                        let bins_value = columns[2].get(if columns[2].len() == 1 { 0 } else { index })?;
                        let nice_value = columns[3].get(if columns[3].len() == 1 { 0 } else { index })?;
                        if min_value.is_null() || max_value.is_null() || bins_value.is_null() || nice_value.is_null() {
                            output.append_null();
                            continue;
                        }
                        let Some(bin_count) = any_integer(&bins_value) else {
                            return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS bin count must be an integer".into()));
                        };
                        if bin_count > 1_000_000 {
                            return Err(PolarsError::ComputeError(
                                "Invalid input for bin function - max bin count of 1000000 exceeded".into(),
                            ));
                        }
                        let Some(nice) = any_boolean(&nice_value) else {
                            return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS nice rounding flag must be a Boolean".into()));
                        };
                        if date {
                            let (Some(min), Some(max)) = (any_date_days(&min_value), any_date_days(&max_value)) else {
                                return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS min/max must be dates".into()));
                            };
                            let values = equi_width_bins_date(min, max, bin_count, nice)?;
                            output.append_opt_series(Some(
                                &Int32Chunked::from_iter_options(PlSmallStr::EMPTY, values.into_iter().map(Some)).into_date().into_series(),
                            ))?;
                        } else if timestamp {
                            let (Some(min), Some(max)) = (any_timestamp_micros(&min_value), any_timestamp_micros(&max_value)) else {
                                return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS min/max must be timestamps".into()));
                            };
                            let values = equi_width_bins_timestamp(min, max, bin_count, nice)?;
                            output.append_opt_series(Some(
                                &Int64Chunked::from_iter_options(PlSmallStr::EMPTY, values.into_iter().map(Some))
                                    .into_datetime(TimeUnit::Microseconds, None)
                                    .into_series(),
                            ))?;
                        } else if use_double {
                            let (Some(min), Some(max)) = (any_float(&min_value), any_float(&max_value)) else {
                                return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS min/max must be numeric".into()));
                            };
                            let values = equi_width_bins_double(min, max, bin_count, nice)?;
                            output.append_opt_series(Some(&Series::new(PlSmallStr::EMPTY, values)))?;
                        } else {
                            let (Some(min), Some(max)) = (any_integer(&min_value), any_integer(&max_value)) else {
                                return Err(PolarsError::ComputeError("EQUI_WIDTH_BINS min/max must be integers".into()));
                            };
                            let values = equi_width_bins_integer(min, max, bin_count, nice)?;
                            output.append_opt_series(Some(&Series::new(PlSmallStr::EMPTY, values)))?;
                        }
                    }
                    Ok(output.finish().into_column())
                },
                &extras,
                |_, fields| {
                    let date = fields[0].dtype() == &DataType::Date && fields[1].dtype() == &DataType::Date;
                    let timestamp = matches!(fields[0].dtype(), DataType::Datetime(_, _))
                        && matches!(fields[1].dtype(), DataType::Datetime(_, _));
                    let use_double = !date && !timestamp && (!fields[0].dtype().is_integer() || !fields[1].dtype().is_integer());
                    let inner = if date {
                        DataType::Date
                    } else if timestamp {
                        DataType::Datetime(TimeUnit::Microseconds, None)
                    } else if use_double {
                        DataType::Float64
                    } else {
                        DataType::Int64
                    };
                    Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(inner))))
                },
            ))
        }
        "CONSTANT_OR_NULL" => {
            // DuckDB's helper: the first value, or NULL when any argument is NULL.
            if args.len() < 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let mut any_null = args[0].clone().is_null();
            for arg in &args[1..] {
                any_null = any_null.or(arg.clone().is_null());
            }
            Ok(when(any_null).then(lit(NULL)).otherwise(args[0].clone()))
        }
        "ERROR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let name = column.name().clone();
                    if !column.dtype().is_string() && column.dtype() != &DataType::Null {
                        return Err(PolarsError::SchemaMismatch("ERROR expects text".into()));
                    }
                    if column.dtype() == &DataType::Null {
                        return Ok(Column::new_scalar(name, Scalar::null(DataType::Null), column.len()));
                    }
                    if let Some(text) = column.str()?.iter().flatten().next() {
                        return Err(PolarsError::ComputeError(text.to_string().into()));
                    }
                    Ok(Column::new_scalar(name, Scalar::null(DataType::Null), column.len()))
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Null)),
            ))
        }
        "PARSE_DIRNAME" | "PARSE_DIRPATH" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            if args.len() == 2 {
                let _ = sql_string_literal(func, 1, name)?;
            }
            let dirname = name == "PARSE_DIRNAME";
            Ok(args[0].clone().cast(DataType::String).map(
                move |column| {
                    let name = column.name().clone();
                    let values = column.str()?.iter().map(|value| {
                        value.map(|text| {
                            if dirname {
                                crate::adapters::parse_dirname(text)
                            } else {
                                crate::adapters::parse_dirpath(text)
                            }
                        })
                    });
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "PARSE_FILENAME" | "PARSE_PATH" => {
            if args.is_empty() || args.len() > 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: args.len(),
                });
            }
            if args.len() == 2 {
                // DuckDB accepts an encoding/separator hint here; path components still split
                // on both '/' and '\', as its implementation does.
                let _ = sql_string_literal(func, 1, name)?;
            }
            let path_components = name == "PARSE_PATH";
            Ok(args[0].clone().cast(DataType::String).map(
                move |column| {
                    let name = column.name().clone();
                    if !path_components {
                        let values = column.str()?.iter().map(|value| value.map(|text| {
                            crate::adapters::path_last_component(text).unwrap_or_default().to_string()
                        }));
                        return Ok(StringChunked::from_iter_options(name, values).into_column());
                    }
                    let lists: PolarsResult<ListChunked> = column
                        .str()?
                        .iter()
                        .map(|value| {
                            value.map_or(Ok(None), |text| {
                                let components: Vec<String> = crate::adapters::path_split_components(text)
                                    .into_iter()
                                    .map(str::to_string)
                                    .collect();
                                Ok(Some(Series::new(PlSmallStr::EMPTY, components)))
                            })
                        })
                        .collect();
                    Ok(lists?.with_name(name).into_series().into_column())
                },
                move |_, field| {
                    let dtype = if path_components {
                        DataType::List(Box::new(DataType::String))
                    } else {
                        DataType::String
                    };
                    Ok(Field::new(field.name().clone(), dtype))
                },
            ))
        }
        "REGEXP_ESCAPE" => {
            // DuckDB's RE2-style quoting: every ASCII character except letters, digits and
            // underscore is backslash-escaped; UTF-8 text passes through.
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::String).map(
                |column| {
                    let name = column.name().clone();
                    let values = column.str()?.iter().map(|value| {
                        value.map(|text| {
                            let mut escaped = String::with_capacity(text.len() * 2);
                            for character in text.chars() {
                                if character.is_ascii() && !character.is_ascii_alphanumeric() && character != '_' {
                                    escaped.push('\\');
                                }
                                escaped.push(character);
                            }
                            escaped
                        })
                    });
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "TO_BASE" => {
            // Uppercase positional notation; DuckDB refuses negative numbers and radices
            // outside 2..=36.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().strict_cast(DataType::Int64).alias("n"),
                args[1].clone().strict_cast(DataType::Int64).alias("base"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (n, base) = (pair.field_by_name("n")?, pair.field_by_name("base")?);
                    let mut values = Vec::with_capacity(column.len());
                    for pair in n.i64()?.iter().zip(base.i64()?.iter()) {
                        let (Some(n), Some(base)) = pair else {
                            values.push(None);
                            continue;
                        };
                        if n < 0 {
                            return Err(polars_err!(ComputeError: "'to_base' number must be greater than or equal to 0"));
                        }
                        if !(2..=36).contains(&base) {
                            return Err(polars_err!(ComputeError: "'to_base' radix must be between 2 and 36"));
                        }
                        let radix = u32::try_from(base).map_err(|_| polars_err!(ComputeError: "'to_base' radix must be between 2 and 36"))?;
                        let mut digits = Vec::new();
                        let mut value = u64::try_from(n).map_err(|_| polars_err!(ComputeError: "'to_base' number must be greater than or equal to 0"))?;
                        loop {
                            let digit = u8::try_from(value % u64::from(radix)).map_err(|_| polars_err!(ComputeError: "digit"))?;
                            digits.push(char::from(if digit < 10 { b'0' + digit } else { b'A' + (digit - 10) }));
                            value /= u64::from(radix);
                            if value == 0 {
                                break;
                            }
                        }
                        digits.reverse();
                        values.push(Some(digits.into_iter().collect::<String>()));
                    }
                    Ok(StringChunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "SOUNDEX" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().map(
                |column| {
                    let name = column.name().clone();
                    if !column.dtype().is_string() {
                        return Ok(StringChunked::full_null(name, column.len()).into_column());
                    }
                    let values = column.str()?.iter().map(|value| value.and_then(crate::adapters::soundex));
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            ))
        }
        "CONCAT" => {
            if args.len() < 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            Ok(args[0].clone().map_many(
                |columns| concat_arguments(columns),
                &args[1..],
                |_, fields| {
                    let dtype = if fields.iter().any(|field| matches!(field.dtype(), DataType::List(_))) {
                        let mut inner: Option<DataType> = None;
                        for field in fields {
                            if let DataType::List(item) = field.dtype() {
                                inner = Some(match inner {
                                    None => item.as_ref().clone(),
                                    Some(current) => polars_core::utils::try_get_supertype(&current, item.as_ref())?,
                                });
                            }
                        }
                        DataType::List(Box::new(inner.unwrap_or(DataType::Null)))
                    } else {
                        DataType::String
                    };
                    Ok(Field::new(fields[0].name().clone(), dtype))
                },
            ))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Check if function name is a math function
fn translate_function_is_math(name: &str) -> bool {
    matches!(
        name,
        "ABS"
            | "ROUND"
            | "FLOOR"
            | "CEIL"
            | "CEILING"
            | "SQRT"
            | "POWER"
            | "POW"
            | "LOG"
            | "LN"
            | "LOG10"
            | "LOG2"
            | "SIGN"
            | "EXP"
            | "PI"
            | "DEGREES"
            | "RADIANS"
            | "SIN"
            | "COS"
            | "TAN"
            | "ASIN"
            | "ACOS"
            | "ATAN"
            | "SINH"
            | "COSH"
            | "TANH"
            | "ASINH"
            | "ACOSH"
            | "ATANH"
            | "EVEN"
            | "FMOD"
            | "NEXTAFTER"
            | "COT"
            | "SEC"
            | "CSC"
            | "CBRT"
            | "ATAN2"
            | "GCD"
            | "LCM"
            | "GREATEST_COMMON_DIVISOR"
            | "LEAST_COMMON_MULTIPLE"
            | "ISNAN"
            | "ISINF"
            | "ISFINITE"
            | "FACTORIAL"
            | "BIT_COUNT"
            | "SIGNBIT"
            | "GAMMA"
            | "LGAMMA"
            | "XOR"
            | "DIVIDE"
            | "WIDTH_BUCKET"
            | "ROUND_EVEN"
    )
}

/// Handle math function translation
fn translate_function_math(
    name: &str,
    args: &[Expr],
    first_argument_is_literal: bool,
) -> Result<Expr> {
    match name {
        "DIVIDE" => {
            // DuckDB's DIVIDE: truncating integer division when both sides are integers,
            // otherwise float division; a zero divisor yields NULL rather than an error.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![args[0].clone().alias("a"), args[1].clone().alias("b")]).map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (a, b) = (pair.field_by_name("a")?, pair.field_by_name("b")?);
                    if a.dtype() == &DataType::Null || b.dtype() == &DataType::Null {
                        return Ok(Column::new_scalar(
                            name,
                            Scalar::new(DataType::Null, AnyValue::Null),
                            column.len(),
                        ));
                    }
                    if a.dtype().is_integer() && b.dtype().is_integer() {
                        if a.dtype().is_unsigned_integer() || b.dtype().is_unsigned_integer() {
                            let wide = matches!(a.dtype(), DataType::UInt128)
                                || matches!(b.dtype(), DataType::UInt128);
                            let target = if wide { DataType::UInt128 } else { DataType::UInt64 };
                            let a = a.cast(&target)?;
                            let b = b.cast(&target)?;
                            if wide {
                                let values = a.u128()?.iter().zip(b.u128()?.iter()).map(|pair| match pair {
                                    (Some(a), Some(b)) => a.checked_div(b),
                                    _ => None,
                                });
                                return Ok(UInt128Chunked::from_iter_options(name, values).into_column());
                            }
                            let values = a.u64()?.iter().zip(b.u64()?.iter()).map(|pair| match pair {
                                (Some(a), Some(b)) => a.checked_div(b),
                                _ => None,
                            });
                            return Ok(UInt64Chunked::from_iter_options(name, values).into_column());
                        }
                        let a = a.cast(&DataType::Int64)?;
                        let b = b.cast(&DataType::Int64)?;
                        let values = a.i64()?.iter().zip(b.i64()?.iter()).map(|pair| match pair {
                            (Some(a), Some(b)) => a.checked_div(b),
                            _ => None,
                        });
                        return Ok(Int64Chunked::from_iter_options(name, values).into_column());
                    }
                    let a = a.cast(&DataType::Float64)?;
                    let b = b.cast(&DataType::Float64)?;
                    let values = a.f64()?.iter().zip(b.f64()?.iter()).map(|pair| match pair {
                        (Some(a), Some(b)) if b != 0.0 => Some(a / b),
                        _ => None,
                    });
                    Ok(Float64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| {
                    let dtype = match field.dtype() {
                        DataType::Struct(fields) if fields.len() == 2 => {
                            let (left, right) = (fields[0].dtype(), fields[1].dtype());
                            if left.is_unsigned_integer() || right.is_unsigned_integer() {
                                if matches!(left, DataType::UInt128) || matches!(right, DataType::UInt128) {
                                    DataType::UInt128
                                } else {
                                    DataType::UInt64
                                }
                            } else if left.is_integer() && right.is_integer() {
                                DataType::Int64
                            } else {
                                DataType::Float64
                            }
                        }
                        _ => DataType::Int64,
                    };
                    Ok(Field::new(field.name().clone(), dtype))
                },
            ))
        }
        "XOR" => {
            // Integer bitwise exclusive OR; NULL when either side is NULL.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![
                args[0].clone().strict_cast(DataType::Int64).alias("a"),
                args[1].clone().strict_cast(DataType::Int64).alias("b"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (a, b) = (pair.field_by_name("a")?, pair.field_by_name("b")?);
                    let values = a.i64()?.iter().zip(b.i64()?.iter()).map(|pair| match pair {
                        (Some(a), Some(b)) => Some(a ^ b),
                        _ => None,
                    });
                    Ok(Int64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "GAMMA" | "LGAMMA" => {
            // DuckDB refuses a zero argument and otherwise leaves poles as IEEE values.
            require_args(name, args, 1)?;
            let gamma = name == "GAMMA";
            Ok(cast_to_float_trimming_text(args[0].clone()).map(
                move |column| {
                    let name = column.name().clone();
                    let mut values = Vec::with_capacity(column.len());
                    for value in column.f64()?.iter() {
                        let Some(value) = value else { values.push(None); continue; };
                        if value == 0.0 {
                            return Err(polars_err!(ComputeError: "{}", if gamma {
                                "GAMMA: cannot take gamma of zero"
                            } else {
                                "LGAMMA: cannot take log gamma of zero"
                            }));
                        }
                        values.push(Some(if gamma { libm::tgamma(value) } else { libm::lgamma(value) }));
                    }
                    Ok(Float64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "SIGNBIT" => {
            // DuckDB's sign test: negative values and signed NaN are true; -0.0 is false.
            require_args(name, args, 1)?;
            Ok(cast_to_float_trimming_text(args[0].clone()).map(
                |column| {
                    let name = column.name().clone();
                    let values = column
                        .f64()?
                        .iter()
                        .map(|value| value.map(|value| value < 0.0 || (value.is_nan() && value.is_sign_negative())));
                    Ok(BooleanChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
            ))
        }
        "SIGN" => {
            require_args(name, args, 1)?;
            let value = cast_to_float_trimming_text(args[0].clone());
            Ok(when(value.clone().is_null())
                .then(lit(NULL))
                .when(value.clone().gt(lit(0.0_f64)))
                .then(lit(1_i64))
                .when(value.lt(lit(0.0_f64)))
                .then(lit(-1_i64))
                .otherwise(lit(0_i64)))
        }
        "EXP" => {
            require_args(name, args, 1)?;
            // Preserve numeric exponent dtypes; only polymorphic NULL needs a concrete type.
            let exponent = args[0].clone().map(
                |column| {
                    if column.dtype() == &DataType::Null { column.cast(&DataType::Float64) }
                    else { Ok(column) }
                },
                |_, field| {
                    let dtype = field.dtype().clone().materialize_unknown(false)?;
                    Ok(Field::new(field.name().clone(), if dtype == DataType::Null {
                        DataType::Float64
                    } else { dtype }))
                },
            );
            Ok(lit(std::f64::consts::E).pow(exponent))
        }
        "PI" => {
            require_args(name, args, 0)?;
            Ok(lit(std::f64::consts::PI))
        }
        "CBRT" => {
            require_args(name, args, 1)?;
            Ok(cast_to_float_trimming_text(args[0].clone()).cbrt())
        }
        "SIN" | "COS" | "TAN" | "ASIN" | "ACOS" | "ATAN" | "SINH" | "COSH" | "TANH" | "ASINH" | "ACOSH" | "ATANH"
        | "EVEN" | "COT" | "SEC" | "CSC" => {
            require_args(name, args, 1)?;
            let kernel: fn(f64) -> f64 = match name {
                "SIN" => f64::sin,
                "COS" => f64::cos,
                "TAN" => f64::tan,
                "ASIN" => f64::asin,
                "ACOS" => f64::acos,
                "ATAN" => f64::atan,
                "SINH" => f64::sinh,
                "COSH" => f64::cosh,
                "TANH" => f64::tanh,
                "ASINH" => f64::asinh,
                "ACOSH" => f64::acosh,
                "ATANH" => f64::atanh,
                "EVEN" => crate::adapters::round_to_even_away,
                "COT" => |value| 1.0 / value.tan(),
                "SEC" => |value| 1.0 / value.cos(),
                "CSC" => |value| 1.0 / value.sin(),
                _ => return Err(ExpressionError::UnknownFunction(name.to_string())),
            };
            Ok(cast_to_float_trimming_text(args[0].clone()).map(
                move |series| Ok(series.f64()?.apply_values(kernel).into_column()),
                |_, _| Ok(Field::new("".into(), DataType::Float64)),
            ))
        }
        "ATAN2" | "FMOD" | "NEXTAFTER" | "GCD" | "LCM" | "GREATEST_COMMON_DIVISOR" | "LEAST_COMMON_MULTIPLE" => {
            // Row-wise over two operands; NULL when either side is NULL.
            require_args(name, args, 2)?;
            let integer = matches!(name, "GCD" | "LCM" | "GREATEST_COMMON_DIVISOR" | "LEAST_COMMON_MULTIPLE");
            let cast = |value: Expr| if integer { value.strict_cast(DataType::Int64) } else { cast_to_float_trimming_text(value) };
            let function = name.to_string();
            Ok(polars_lazy::dsl::as_struct(vec![cast(args[0].clone()).alias("a"), cast(args[1].clone()).alias("b")]).map(
                move |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (a, b) = (pair.field_by_name("a")?, pair.field_by_name("b")?);
                    if !integer {
                        let values = a.f64()?.iter().zip(b.f64()?.iter()).map(|pair| match pair {
                            (Some(a), Some(b)) => Some(crate::adapters::float_binary(&function, a, b)),
                            _ => None,
                        });
                        return Ok(Float64Chunked::from_iter_options(name, values).into_column());
                    }
                    let gcd = |mut a: u64, mut b: u64| {
                        while b != 0 {
                            (a, b) = (b, a % b);
                        }
                        a
                    };
                    let mut values = Vec::with_capacity(column.len());
                    for pair in a.i64()?.iter().zip(b.i64()?.iter()) {
                        let (Some(a), Some(b)) = pair else {
                            values.push(None);
                            continue;
                        };
                        let divisor = gcd(a.unsigned_abs(), b.unsigned_abs());
                        let result = if function == "GCD" || function == "GREATEST_COMMON_DIVISOR" {
                            Some(divisor)
                        } else {
                            // LCM(0, 0) is 0, the only case with a zero divisor.
                            a.unsigned_abs()
                                .checked_div(divisor)
                                .map_or(Some(0), |quotient| quotient.checked_mul(b.unsigned_abs()))
                        };
                        let result = result.and_then(|value| i64::try_from(value).ok()).ok_or_else(
                            || polars_err!(ComputeError: "{function}({a}, {b}) is outside the 64-bit integer range"),
                        )?;
                        values.push(Some(result));
                    }
                    Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                move |_, field| Ok(Field::new(field.name().clone(), if integer { DataType::Int64 } else { DataType::Float64 })),
            ))
        }
        "FACTORIAL" | "BIT_COUNT" => {
            require_args(name, args, 1)?;
            let factorial = name == "FACTORIAL";
            Ok(args[0].clone().map(
                move |column| {
                    let name = column.name().clone();
                    if !factorial {
                        match column.dtype() {
                            DataType::UInt64 => {
                                let values = column.u64()?.iter().map(|value| value.map(|value| i64::from(value.count_ones())));
                                return Ok(Int64Chunked::from_iter_options(name, values).into_column());
                            }
                            DataType::UInt128 => {
                                let values = column.u128()?.iter().map(|value| value.map(|value| i64::from(value.count_ones())));
                                return Ok(Int64Chunked::from_iter_options(name, values).into_column());
                            }
                            _ => {}
                        }
                    }
                    let input = column.as_materialized_series().strict_cast(&DataType::Int64)?;
                    let mut values = Vec::with_capacity(column.len());
                    for value in input.i64()?.iter() {
                        values.push(match value {
                            None => None,
                            Some(value) if !factorial => Some(i64::from(value.count_ones())),
                            // 20! is the largest factorial in Int64.
                            Some(value) => Some(
                                crate::adapters::factorial(value).map_err(|message| polars_err!(ComputeError: "{message}"))?,
                            ),
                        });
                    }
                    Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "WIDTH_BUCKET" => {
            // PostgreSQL: bucket 1..count over [low, high), 0 below, count + 1 at or above high.
            require_args(name, args, 4)?;
            let float = |value: &Expr| cast_to_float_trimming_text(value.clone());
            Ok(polars_lazy::dsl::as_struct(vec![
                float(&args[0]).alias("x"),
                float(&args[1]).alias("low"),
                float(&args[2]).alias("high"),
                args[3].clone().strict_cast(DataType::Int64).alias("count"),
            ])
            .map(
                |column| {
                    let name = column.name().clone();
                    let row = column.struct_()?;
                    let (x, low, high, count) = (
                        row.field_by_name("x")?,
                        row.field_by_name("low")?,
                        row.field_by_name("high")?,
                        row.field_by_name("count")?,
                    );
                    let (x, low, high, count) = (x.f64()?, low.f64()?, high.f64()?, count.i64()?);
                    let mut values = Vec::with_capacity(column.len());
                    for index in 0..column.len() {
                        let (Some(x), Some(low), Some(high), Some(count)) =
                            (x.get(index), low.get(index), high.get(index), count.get(index))
                        else {
                            values.push(None);
                            continue;
                        };
                        values.push(Some(
                            crate::adapters::width_bucket(x, low, high, count).map_err(|message| polars_err!(ComputeError: "{message}"))?,
                        ));
                    }
                    Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "ROUND_EVEN" => {
            // Round half to even at `digits` decimal places (default 0).
            if !(1..=2).contains(&args.len()) {
                return Err(ExpressionError::InvalidArgumentCount { function: name.to_string(), expected: 2, actual: args.len() });
            }
            let digits = args.get(1).cloned().unwrap_or_else(|| lit(0_i64)).strict_cast(DataType::Int64);
            Ok(polars_lazy::dsl::as_struct(vec![cast_to_float_trimming_text(args[0].clone()).alias("x"), digits.alias("d")]).map(
                |column| {
                    let name = column.name().clone();
                    let row = column.struct_()?;
                    let (x, digits) = (row.field_by_name("x")?, row.field_by_name("d")?);
                    let values = x.f64()?.iter().zip(digits.i64()?.iter()).map(|pair| match pair {
                        (Some(x), Some(digits)) => {
                            let scale = 10_f64.powi(i32::try_from(digits.clamp(-15, 15)).unwrap_or(0));
                            Some((x * scale).round_ties_even() / scale)
                        }
                        _ => None,
                    });
                    Ok(Float64Chunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "ISNAN" | "ISINF" | "ISFINITE" => {
            require_args(name, args, 1)?;
            let test: fn(f64) -> bool = match name {
                "ISNAN" => f64::is_nan,
                "ISINF" => f64::is_infinite,
                _ => f64::is_finite,
            };
            Ok(cast_to_float_trimming_text(args[0].clone()).map(
                move |column| {
                    let name = column.name().clone();
                    let values = column.f64()?.iter().map(|value| value.map(test));
                    Ok(BooleanChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
            ))
        }
        "DEGREES" => {
            require_args(name, args, 1)?;
            Ok(cast_to_float_trimming_text(args[0].clone())
                * lit(180.0_f64 / std::f64::consts::PI))
        }
        "RADIANS" => {
            require_args(name, args, 1)?;
            Ok(cast_to_float_trimming_text(args[0].clone())
                * lit(std::f64::consts::PI / 180.0_f64))
        }
        "ABS" => {
            require_args(name, args, 1)?;
            Ok(abs_preserving_signed_min(
                args[0].clone(),
                !first_argument_is_literal,
            ))
        }
        "FLOOR" => {
            require_args(name, args, 1)?;
            Ok(round_preserving_integers(args[0].clone(), f64::floor))
        }
        "CEIL" | "CEILING" => {
            require_args(name, args, 1)?;
            Ok(round_preserving_integers(args[0].clone(), f64::ceil))
        }
        "SQRT" => {
            require_args(name, args, 1)?;
            Ok(cast_to_float_trimming_text(args[0].clone()).sqrt())
        }
        "POWER" | "POW" => {
            require_args(name, args, 2)?;
            Ok(cast_to_float_trimming_text(args[0].clone())
                .pow(cast_to_float_trimming_text(args[1].clone())))
        }
        "LOG" | "LN" | "LOG10" | "LOG2" => {
            if name == "LOG" && args.len() == 2 {
                let values = cast_to_float_trimming_text(args[1].clone());
                let bases = cast_to_float_trimming_text(args[0].clone());
                return Ok(values.map_many(
                    |columns| {
                        let values = columns[0].f64()?;
                        let bases = columns[1].f64()?;
                        // Cache scalar logarithms instead of repeating them for every row.
                        let mut result = if bases.len() == 1 {
                            match bases.get(0).map(f64::ln) {
                                Some(denominator) => values.apply_values(|value| value.ln() / denominator),
                                None => Float64Chunked::full_null(values.name().clone(), values.len()),
                            }
                        } else if values.len() == 1 {
                            match values.get(0).map(f64::ln) {
                                Some(numerator) => bases.apply_values(|base| numerator / base.ln()),
                                None => Float64Chunked::full_null(values.name().clone(), bases.len()),
                            }
                        } else {
                            polars::prelude::arity::binary_elementwise_values(
                                values, bases, |value, base| value.ln() / base.ln(),
                            )
                        };
                        result.rename(values.name().clone());
                        Ok(result.into_column())
                    },
                    &[bases],
                    |_, _| Ok(Field::new("".into(), DataType::Float64)),
                ));
            }
            require_args(name, args, 1)?;
            let kernel: fn(f64) -> f64 = match name {
                "LN" => f64::ln,
                "LOG2" => f64::log2,
                // SQL/PostgreSQL LOG and LOG10 are base 10.
                "LOG" | "LOG10" => f64::log10,
                _ => {
                    return Err(ExpressionError::UnknownFunction(name.to_string()));
                }
            };
            Ok(cast_to_float_trimming_text(args[0].clone()).map(
                move |series| Ok(series.f64()?.apply_values(kernel).into_column()),
                |_, _| Ok(Field::new("".into(), DataType::Float64)),
            ))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// `BOOL_AND`/`EVERY` and `BOOL_OR` windows: the `MIN`/`MAX` window of the
/// operand as 0/1, read back as a boolean (NULL when the frame has no values).
fn translate_boolean_window(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.distinct {
        // DISTINCT cannot change an all/any test.
        let mut plain = func.clone();
        plain.distinct = false;
        return translate_boolean_window(&plain, name, now_utc);
    }
    let [sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(operand))] =
        func.args.as_slice()
    else {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 1,
            actual: func.args.len(),
        });
    };
    let as_int = sqlparser::ast::Expr::Cast {
        expr: Box::new(sqlparser::ast::Expr::Cast {
            expr: Box::new(operand.clone()),
            data_type: sqlparser::ast::DataType::Boolean,
            format: None,
        }),
        data_type: sqlparser::ast::DataType::Integer(None),
        format: None,
    };
    let mut extreme = func.clone();
    extreme.name = sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new(if name == "BOOL_OR" { "MAX" } else { "MIN" })]);
    extreme.args = vec![sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(as_int))];
    let translated = translate_function(&extreme, now_utc)?;
    Ok(translated.cast(DataType::Boolean))
}

/// `LIST(x [ORDER BY ...])` as sqlparser's `ARRAY_AGG` expression, so both names share
/// one translation (DISTINCT, element ordering, constant operands).
fn list_call_as_array_agg(func: &sqlparser::ast::Function, name: &str) -> Result<sqlparser::ast::ArrayAgg> {
    let [sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(operand))] = func.args.as_slice()
    else {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 1,
            actual: func.args.len(),
        });
    };
    Ok(sqlparser::ast::ArrayAgg {
        distinct: func.distinct,
        expr: Box::new(operand.clone()),
        order_by: (!func.order_by.is_empty()).then(|| func.order_by.clone()),
        limit: None,
        within_group: false,
    })
}

/// `ARRAY_AGG(x) OVER (PARTITION BY ...)` (spelled `LIST` after the pre-parse rewrite):
/// the partition's values as a list on every row of the partition.
fn translate_list_window(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    if !spec.order_by.is_empty() || spec.window_frame.is_some() {
        return Err(ExpressionError::UnsupportedOperation(
            "ARRAY_AGG windows support PARTITION BY only; order the elements inside the call (ARRAY_AGG(x ORDER BY d))"
                .to_string(),
        ));
    }
    let partition_by = window_partition_by(func, name, now_utc)?;
    let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
    let list = translate_array_agg(&list_call_as_array_agg(func, name)?, None, now_utc)?;
    list.over(partition_by).map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
}

/// Traverse a dotted/indexed JSON path such as `$.a.b[1]`. A missing segment
/// returns `None`; malformed path syntax is an error.
fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "NULL",
        serde_json::Value::Bool(_) => "BOOLEAN",
        serde_json::Value::Number(number) if number.is_u64() => "UBIGINT",
        serde_json::Value::Number(number) if number.is_i64() => "BIGINT",
        serde_json::Value::Number(_) => "DOUBLE",
        serde_json::Value::String(text) if json_nonfinite_marker(text).is_some() => "DOUBLE",
        serde_json::Value::String(_) => "VARCHAR",
        serde_json::Value::Array(_) => "ARRAY",
        serde_json::Value::Object(_) => "OBJECT",
    }
}

fn json_structure_value(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(object) if object.is_empty() => serde_json::Value::String("JSON".to_string()),
        serde_json::Value::Object(mut object) => {
            for value in object.values_mut() {
                *value = json_structure_value(value.take());
            }
            serde_json::Value::Object(object)
        }
        serde_json::Value::Array(mut items) => {
            items.truncate(1);
            if let Some(first) = items.first_mut() {
                *first = json_structure_value(first.take());
            } else {
                items.push(serde_json::Value::String("NULL".to_string()));
            }
            serde_json::Value::Array(items)
        }
        other => serde_json::Value::String(json_type_name(&other).to_string()),
    }
}

const JSON_NONFINITE_PREFIX: &str = "\u{1}seaglass-json:";
const JSON_NONFINITE_JSON_PREFIX: &str = "\"\\u0001seaglass-json:";

fn is_json_nonfinite_word(word: &str) -> bool {
    let word = word.strip_prefix('-').unwrap_or(word);
    word.eq_ignore_ascii_case("nan") || word.eq_ignore_ascii_case("inf") || word.eq_ignore_ascii_case("infinity")
}

fn json_nonfinite_marker(text: &str) -> Option<&str> {
    text.strip_prefix(JSON_NONFINITE_PREFIX)
}

fn json_nonfinite_value(token: &str) -> serde_json::Value {
    serde_json::Value::String(format!("{JSON_NONFINITE_PREFIX}{token}"))
}

fn json_nonfinite_literal(token: &str) -> String {
    format!("\"\\u0001seaglass-json:{token}\"")
}

fn strip_json_nonfinite_markers(text: String) -> String {
    let Some(first_marker) = text.find(JSON_NONFINITE_JSON_PREFIX) else {
        return text;
    };
    let mut output = String::with_capacity(text.len());
    output.push_str(&text[..first_marker]);
    let mut remaining = &text[first_marker..];
    while let Some(position) = remaining.find(JSON_NONFINITE_JSON_PREFIX) {
        output.push_str(&remaining[..position]);
        let token_start = position + JSON_NONFINITE_JSON_PREFIX.len();
        let Some(end) = remaining[token_start..].find('"') else {
            output.push_str(&remaining[position..]);
            return output;
        };
        output.push_str(&remaining[token_start..token_start + end]);
        remaining = &remaining[token_start + end + 1..];
    }
    output.push_str(remaining);
    output
}

fn sanitize_json_nonfinite(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if in_string {
            out.push(current);
            if escaped {
                escaped = false;
            } else if current == '\\' {
                escaped = true;
            } else if current == '"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if current == '"' {
            in_string = true;
            out.push(current);
            index += 1;
            continue;
        }
        let token_start = index;
        let mut cursor = index;
        if chars.get(cursor) == Some(&'-') {
            cursor += 1;
        }
        let word_start = cursor;
        while cursor < chars.len() && chars[cursor].is_ascii_alphabetic() {
            cursor += 1;
        }
        if cursor > word_start {
            let word: String = chars[word_start..cursor].iter().collect();
            let boundary = chars.get(cursor).is_none_or(|next| !(next.is_alphanumeric() || *next == '_'));
            if boundary && is_json_nonfinite_word(&word) {
                let token: String = chars[token_start..cursor].iter().collect();
                out.push_str(&json_nonfinite_literal(&token));
                index = cursor;
                continue;
            }
        }
        out.push(current);
        index += 1;
    }
    out
}

fn parse_json_text(text: &str) -> serde_json::Result<serde_json::Value> {
    match serde_json::from_str(text) {
        Ok(value) => Ok(value),
        Err(_) if text.bytes().any(|byte| matches!(byte, b'n' | b'N' | b'i' | b'I')) => {
            serde_json::from_str(&sanitize_json_nonfinite(text))
        }
        Err(error) => Err(error),
    }
}

fn json_number(value: f64) -> serde_json::Value {
    if value.is_nan() {
        json_nonfinite_value("NaN")
    } else if value == f64::INFINITY {
        json_nonfinite_value("Infinity")
    } else if value == f64::NEG_INFINITY {
        json_nonfinite_value("-Infinity")
    } else {
        serde_json::Value::from(value)
    }
}

fn render_json(value: &serde_json::Value) -> String {
    strip_json_nonfinite_markers(serde_json::to_string(value).unwrap_or_default())
}

fn render_json_pretty(value: &serde_json::Value) -> String {
    strip_json_nonfinite_markers(serde_json::to_string_pretty(value).unwrap_or_default())
}

fn json_from_any(value: AnyValue<'_>) -> polars::prelude::PolarsResult<serde_json::Value> {
    Ok(match value {
        AnyValue::Null => serde_json::Value::Null,
        AnyValue::Boolean(flag) => serde_json::Value::Bool(flag),
        AnyValue::Int8(value) => serde_json::Value::from(i64::from(value)),
        AnyValue::Int16(value) => serde_json::Value::from(i64::from(value)),
        AnyValue::Int32(value) => serde_json::Value::from(i64::from(value)),
        AnyValue::Int64(value) => serde_json::Value::from(value),
        AnyValue::UInt8(value) => serde_json::Value::from(u64::from(value)),
        AnyValue::UInt16(value) => serde_json::Value::from(u64::from(value)),
        AnyValue::UInt32(value) => serde_json::Value::from(u64::from(value)),
        AnyValue::UInt64(value) => serde_json::Value::from(value),
        AnyValue::Float32(value) => json_number(f64::from(value)),
        AnyValue::Float64(value) => json_number(value),
        AnyValue::String(value) => serde_json::Value::String(value.to_string()),
        AnyValue::StringOwned(value) => serde_json::Value::String(value.to_string()),
        other => serde_json::Value::String(other.to_string()),
    })
}

fn json_merge_patch(mut target: serde_json::Value, patch: serde_json::Value) -> serde_json::Value {
    let serde_json::Value::Object(patch) = patch else {
        return patch;
    };
    let mut object = match target.take() {
        serde_json::Value::Object(object) => object,
        _ => serde_json::Map::new(),
    };
    for (key, value) in patch {
        if value.is_null() {
            object.remove(&key);
        } else {
            let existing = object.remove(&key).unwrap_or(serde_json::Value::Null);
            object.insert(key, json_merge_patch(existing, value));
        }
    }
    serde_json::Value::Object(object)
}

fn json_contains(haystack: &serde_json::Value, needle: &serde_json::Value) -> bool {
    if haystack == needle {
        return true;
    }
    match (haystack, needle) {
        (serde_json::Value::Object(haystack), serde_json::Value::Object(needle_object)) => needle_object
            .iter()
            .all(|(key, value)| haystack.get(key).is_some_and(|candidate| json_contains(candidate, value)))
            || haystack.values().any(|candidate| json_contains(candidate, needle)),
        (serde_json::Value::Array(haystack), serde_json::Value::Array(needle)) => needle
            .iter()
            .all(|value| haystack.iter().any(|candidate| json_contains(candidate, value))),
        (serde_json::Value::Object(haystack), needle) => haystack.values().any(|candidate| json_contains(candidate, needle)),
        (serde_json::Value::Array(haystack), needle) => haystack.iter().any(|candidate| json_contains(candidate, needle)),
        _ => false,
    }
}

enum JsonPathStep {
    Key(String),
    Index(usize),
    ArrayWildcard,
    ObjectWildcard,
}

fn parse_json_path(path: &str) -> std::result::Result<Vec<JsonPathStep>, &'static str> {
    let mut rest = path.trim();
    if let Some(stripped) = rest.strip_prefix('$') {
        rest = stripped;
        if !rest.is_empty() && !rest.starts_with(['.', '[']) {
            return Err("expected '.' or '[' after '$'");
        }
    }
    let mut steps = Vec::new();
    while !rest.is_empty() {
        if !steps.is_empty() && !rest.starts_with(['.', '[']) {
            return Err("expected '.' or '[' between path steps");
        }
        if let Some(stripped) = rest.strip_prefix('.') {
            rest = stripped;
            if rest.starts_with('[') {
                return Err("empty object key before bracket step");
            }
        }
        if let Some(stripped) = rest.strip_prefix('[') {
            let quoted = stripped.trim_start();
            if quoted.starts_with('"') {
                let mut key = serde_json::Deserializer::from_str(quoted).into_iter::<String>();
                let name = key.next().ok_or("missing object key")?.map_err(|_| "invalid quoted object key")?;
                rest = quoted[key.byte_offset()..].trim_start().strip_prefix(']').ok_or("unclosed object key")?;
                steps.push(JsonPathStep::Key(name));
                continue;
            }
            let end = stripped.find(']').ok_or("unclosed index")?;
            let content = &stripped[..end];
            if content == "*" {
                steps.push(JsonPathStep::ArrayWildcard);
            } else {
                if content.bytes().any(|byte| !byte.is_ascii_digit()) {
                    return Err("index must contain decimal digits only");
                }
                let index: usize = content.parse().map_err(|_| "index must be a non-negative integer")?;
                steps.push(JsonPathStep::Index(index));
            }
            rest = &stripped[end + 1..];
        } else {
            let end = rest.find(['.', '[']).unwrap_or(rest.len());
            let key = &rest[..end];
            if key.is_empty() {
                return Err("empty object key");
            }
            if key == "*" {
                steps.push(JsonPathStep::ObjectWildcard);
            } else {
                steps.push(JsonPathStep::Key(key.to_string()));
            }
            rest = &rest[end..];
        }
    }
    Ok(steps)
}

struct JsonPathResult<'a> {
    value: std::borrow::Cow<'a, serde_json::Value>,
    wildcard: bool,
}

fn json_path_value<'a>(root: &'a serde_json::Value, path: &str) -> std::result::Result<Option<JsonPathResult<'a>>, &'static str> {
    let steps = parse_json_path(path)?;
    if steps.is_empty() {
        return Ok(Some(JsonPathResult { value: std::borrow::Cow::Borrowed(root), wildcard: false }));
    }
    let mut collected = false;
    let mut candidates = vec![root];
    let mut next = Vec::new();
    for step in steps {
        next.clear();
        for candidate in &candidates {
            match &step {
                JsonPathStep::Key(key) => {
                    if let Some(value) = candidate.as_object().and_then(|object| object.get(key)) {
                        next.push(value);
                    }
                }
                JsonPathStep::Index(index) => {
                    if let Some(value) = candidate.as_array().and_then(|items| items.get(*index)) {
                        next.push(value);
                    }
                }
                JsonPathStep::ArrayWildcard => {
                    collected = true;
                    if let Some(items) = candidate.as_array() {
                        next.extend(items.iter());
                    }
                }
                JsonPathStep::ObjectWildcard => {
                    collected = true;
                    if let Some(object) = candidate.as_object() {
                        next.extend(object.values());
                    }
                }
            }
        }
        std::mem::swap(&mut candidates, &mut next);
    }
    if collected {
        Ok(Some(JsonPathResult {
            value: std::borrow::Cow::Owned(serde_json::Value::Array(candidates.into_iter().cloned().collect())),
            wildcard: true,
        }))
    } else {
        Ok(candidates.into_iter().next().map(|value| JsonPathResult { value: std::borrow::Cow::Borrowed(value), wildcard: false }))
    }
}

fn render_json_path(value: &serde_json::Value, wildcard: bool) -> String {
    if wildcard {
        if let serde_json::Value::Array(items) = value {
            let mut output = vec![b'['];
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.extend_from_slice(b", ");
                }
                serde_json::to_writer(&mut output, item).unwrap_or_default();
            }
            output.push(b']');
            return strip_json_nonfinite_markers(String::from_utf8(output).unwrap_or_default());
        }
    }
    render_json(value)
}

/// One `%` conversion of a `PRINTF` format.
#[derive(Clone, Debug)]
struct PrintfSpec {
    left_align: bool,
    zero_pad: bool,
    plus_sign: bool,
    space_sign: bool,
    alternate: bool,
    width: usize,
    width_arg: Option<usize>,
    precision: Option<usize>,
    precision_arg: Option<usize>,
    value_arg: usize,
    conversion: char,
}

/// A `PRINTF` format split into literal text and conversions.
#[derive(Clone, Debug)]
enum PrintfPiece {
    Text(String),
    Value(PrintfSpec),
}

// Size consumers cap at 1024 and inspect only the sign before that cap. Preserve
// every signed integer; saturating UInt128 at i128::MAX cannot affect the result.
fn format_size_integer(value: &AnyValue<'_>) -> Option<i128> {
    match value {
        AnyValue::UInt128(value) => Some(i128::try_from(*value).unwrap_or(i128::MAX)),
        _ => value.extract::<i128>(),
    }
}

/// Pure: parse a C-style format with `%s %d %i %u %n %x %X %o %b %c %f %e %g %%`, flags `-0+ #`,
/// a width, and a precision.
fn parse_printf_format(format: &str) -> Result<Vec<PrintfPiece>> {
    let refuse = |detail: String| ExpressionError::UnsupportedOperation(format!("PRINTF format '{format}': {detail}"));
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut argument = 0usize;
    let mut chars = format.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '%' {
            text.push(character);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            text.push('%');
            continue;
        }
        // C positional argument: `%2$s` selects the second argument.
        let mut positional = None;
        if chars.peek().is_some_and(|character| character.is_ascii_digit()) {
            let mut look = chars.clone();
            let mut index = Some(0_usize);
            while let Some(digit) = look.peek().and_then(|character| character.to_digit(10)) {
                index = index.and_then(|index| index.checked_mul(10)).and_then(|index| index.checked_add(digit as usize));
                look.next();
            }
            if look.peek() == Some(&'$') {
                while chars.peek().and_then(|character| character.to_digit(10)).is_some() {
                    chars.next();
                }
                chars.next();
                let index = index.ok_or_else(|| refuse("positional argument index is too large".to_string()))?;
                let index = index.checked_sub(1).ok_or_else(|| refuse("positional argument indices start at 1".to_string()))?;
                positional = Some(index);
                argument = argument.max(index + 1);
            }
        }
        let mut spec = PrintfSpec {
            left_align: false,
            zero_pad: false,
            plus_sign: false,
            space_sign: false,
            alternate: false,
            width: 0,
            width_arg: None,
            precision: None,
            precision_arg: None,
            value_arg: 0,
            conversion: 's',
        };
        while let Some(&flag) = chars.peek() {
            match flag {
                '-' => spec.left_align = true,
                '0' => spec.zero_pad = true,
                '+' => spec.plus_sign = true,
                ' ' => spec.space_sign = true,
                '#' => spec.alternate = true,
                _ => break,
            }
            chars.next();
        }
        let digits = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
            let mut value: usize = 0;
            while let Some(digit) = chars.peek().and_then(|character| character.to_digit(10)) {
                value = value.saturating_mul(10).saturating_add(usize::try_from(digit).unwrap_or(0));
                chars.next();
            }
            value.min(1024)
        };
        if chars.peek() == Some(&'*') {
            chars.next();
            spec.width_arg = Some(argument);
            argument = argument.checked_add(1).ok_or_else(|| refuse("argument index is too large".to_string()))?;
        } else {
            spec.width = digits(&mut chars);
        }
        if chars.peek() == Some(&'.') {
            chars.next();
            if chars.peek() == Some(&'*') {
                chars.next();
                spec.precision_arg = Some(argument);
                argument = argument.checked_add(1).ok_or_else(|| refuse("argument index is too large".to_string()))?;
            } else {
                spec.precision = Some(digits(&mut chars));
            }
        }
        // C length modifiers do not change PRINTF's 64-bit value; accept `l`/`ll`.
        while chars.peek() == Some(&'l') {
            chars.next();
        }
        match chars.next() {
            Some(conversion @ ('s' | 'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c' | 'f' | 'e' | 'g')) => {
                spec.conversion = conversion;
            }
            Some(other) => return Err(refuse(format!("unsupported conversion %{other}"))),
            None => return Err(refuse("ends inside a conversion".to_string())),
        }
        spec.value_arg = match positional {
            Some(index) => index,
            None => {
                let index = argument;
                argument = argument.checked_add(1).ok_or_else(|| refuse("argument index is too large".to_string()))?;
                index
            }
        };
        if !text.is_empty() {
            pieces.push(PrintfPiece::Text(std::mem::take(&mut text)));
        }
        pieces.push(PrintfPiece::Value(spec));
    }
    if !text.is_empty() {
        pieces.push(PrintfPiece::Text(text));
    }
    Ok(pieces)
}

/// Pure: one formatted value, padded to the spec's width.
fn printf_value(spec: &PrintfSpec, value: &AnyValue<'_>) -> Result<String> {
    let boolean = value.dtype() == DataType::Boolean;
    let temporal = matches!(value.dtype(), DataType::Date | DataType::Datetime(_, _) | DataType::Time);
    let allowed = match spec.conversion {
        'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c' => value.dtype().is_integer() || boolean,
        'f' | 'e' | 'g' => matches!(value.dtype(), DataType::Float32 | DataType::Float64),
        _ => matches!(value.dtype(), DataType::String) || boolean || temporal,
    };
    if !allowed {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "PRINTF %{} does not format a {} value",
            spec.conversion,
            value.dtype()
        )));
    }
    let sign = |negative: bool| {
        if negative {
            "-"
        } else if spec.plus_sign {
            "+"
        } else if spec.space_sign {
            " "
        } else {
            ""
        }
    };
    let (prefix, body) = match spec.conversion {
        'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' => {
            let unsigned = match value {
                AnyValue::UInt64(number) => Some(u128::from(*number)),
                AnyValue::UInt128(number) => Some(*number),
                _ => None,
            };
            let number = value
                .extract::<i128>()
                .or_else(|| unsigned.map(|number| number as i128))
                .or_else(|| match value {
                    AnyValue::Boolean(flag) => Some(i128::from(*flag)),
                    _ => None,
                })
                .ok_or_else(|| ExpressionError::UnsupportedOperation("PRINTF cannot read this integer value".to_string()))?;
            let bits = unsigned.unwrap_or_else(|| {
                if matches!(value, AnyValue::Int128(_)) { number as u128 } else { u128::from(number as u64) }
            });
            match spec.conversion {
                // Preserve the source's 128-bit pattern, or the ordinary 64-bit pattern.
                'u' | 'n' => (
                    if spec.plus_sign { "+" } else if spec.space_sign { " " } else { "" },
                    bits.to_string(),
                ),
                'x' => (if spec.alternate && bits != 0 { "0x" } else { "" }, format!("{bits:x}")),
                'X' => (if spec.alternate && bits != 0 { "0X" } else { "" }, format!("{bits:X}")),
                'o' => (if spec.alternate && bits != 0 { "0" } else { "" }, format!("{bits:o}")),
                'b' => (if spec.alternate && bits != 0 { "0b" } else { "" }, format!("{bits:b}")),
                _ => unsigned.map_or_else(
                    || (sign(number < 0), number.unsigned_abs().to_string()),
                    |number| (sign(false), number.to_string()),
                ),
            }
        }
        'c' => {
            let number = value
                .extract::<i128>()
                .or_else(|| value.extract::<u128>().map(|number| number as i128))
                .or_else(|| match value {
                    AnyValue::Boolean(flag) => Some(i128::from(*flag)),
                    _ => None,
                })
                .ok_or_else(|| ExpressionError::UnsupportedOperation("PRINTF cannot read this character code".to_string()))?;
            ("", char::from(number as u8).to_string())
        }
        'g' => {
            let number = value.extract::<f64>().unwrap_or(f64::NAN);
            let precision = spec.precision.unwrap_or(6).max(1);
            let digits = format_general_digits(number.abs(), precision, spec.alternate)?;
            (sign(number.is_sign_negative()), digits)
        }
        'f' | 'e' => {
            let number = value.extract::<f64>().unwrap_or(f64::NAN);
            let precision = spec.precision.unwrap_or(6);
            let magnitude = number.abs();
            let digits = if number.is_nan() {
                "nan".to_string()
            } else if spec.conversion == 'f' {
                format_fixed_float(magnitude, precision, spec.alternate)
            } else {
                // C writes the exponent signed and at least two digits: 3.14e+00.
                let rust = format!("{magnitude:.precision$e}");
                match rust.split_once('e') {
                    Some((mantissa, exponent)) => {
                        let exponent: i32 = exponent.parse().unwrap_or(0);
                        let exponent_sign = if exponent < 0 { '-' } else { '+' };
                        format!("{mantissa}e{exponent_sign}{:02}", exponent.unsigned_abs())
                    }
                    None => rust,
                }
            };
            (sign(number.is_sign_negative()), digits)
        }
        _ => {
            let text = match value {
                AnyValue::String(text) => (*text).to_string(),
                AnyValue::StringOwned(text) => text.to_string(),
                other => other.to_string(),
            };
            let text = match spec.precision {
                Some(limit) => text.chars().take(limit).collect(),
                None => text,
            };
            ("", text)
        }
    };
    let body = if matches!(spec.conversion, 'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b') {
        match spec.precision {
            Some(precision) if body.len() < precision => format!("{body:0>precision$}"),
            _ => body,
        }
    } else {
        body
    };
    let length = prefix.chars().count() + body.chars().count();
    let fill = spec.width.saturating_sub(length);
    // DuckDB's zero padding takes precedence over numeric left alignment.
    // Strings ignore zero padding; `%c` also ignores left alignment.
    Ok(if spec.zero_pad && spec.conversion != 's' {
        let zeros = "0".repeat(fill);
        let nonfinite = match value {
            AnyValue::Float32(number) => !number.is_finite(),
            AnyValue::Float64(number) => !number.is_finite(),
            _ => false,
        };
        if nonfinite {
            format!("{prefix}{body}{zeros}")
        } else {
            format!("{prefix}{zeros}{body}")
        }
    } else if spec.left_align && spec.conversion != 'c' {
        format!("{prefix}{body}{}", " ".repeat(fill))
    } else {
        format!("{}{prefix}{body}", " ".repeat(fill))
    })
}

/// `PRINTF(format, args...)`: C-style formatting with a literal format. Each argument
/// is cast to the type its conversion reads; any NULL argument makes the row NULL.
/// Pure: one PRINTF row from values already cast for their conversions; `None` when a
/// value is NULL.
fn printf_pieces_row(pieces: &[PrintfPiece], values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let mut text = String::new();
    for piece in pieces {
        match piece {
            PrintfPiece::Text(literal) => text.push_str(literal),
            PrintfPiece::Value(spec) => {
                let mut spec = spec.clone();
                if let Some(index) = spec.width_arg {
                    let width = values.get(index).unwrap_or(&AnyValue::Null);
                    if !width.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation("PRINTF width must be an integer".to_string()));
                    }
                    let width = format_size_integer(width).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation("PRINTF width must be an integer".to_string())
                    })?;
                    if width < 0 {
                        spec.left_align = true;
                    }
                    spec.width = width.unsigned_abs().min(1024) as usize;
                }
                if let Some(index) = spec.precision_arg {
                    let precision = values.get(index).unwrap_or(&AnyValue::Null);
                    if !precision.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation("PRINTF precision must be an integer".to_string()));
                    }
                    let precision = format_size_integer(precision).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation("PRINTF precision must be an integer".to_string())
                    })?;
                    spec.precision = Some(precision.clamp(0, 1024) as usize);
                }
                let value = values.get(spec.value_arg).unwrap_or(&AnyValue::Null);
                if value.is_null() {
                    return Ok(None);
                }
                text.push_str(&printf_value(&spec, value)?);
            }
        }
    }
    Ok(Some(text))
}

/// The conversion expected of each PRINTF argument in order, including `*` width
/// and precision arguments, after checking the argument count.
pub(crate) fn printf_conversions(format: &str, supplied: usize) -> Result<Vec<char>> {
    let pieces = parse_printf_format(format)?;
    let expected = pieces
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
        .map_or(0, |value| value + 1);
    if expected != supplied {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "PRINTF format '{format}' has {expected} conversions but {supplied} arguments follow it"
        )));
    }
    let mut conversions = vec!['s'; expected];
    for piece in &pieces {
        if let PrintfPiece::Value(spec) = piece {
            if let Some(index) = spec.width_arg {
                conversions[index] = 'd';
            }
            if let Some(index) = spec.precision_arg {
                conversions[index] = 'd';
            }
            conversions[spec.value_arg] = spec.conversion;
        }
    }
    Ok(conversions)
}

/// PRINTF for one row, shared with the validation evaluator. Integer conversions
/// (`d i x X o`) take Int64 values, `f e g` Float64, and the rest text.
pub(crate) fn printf_row(format: &str, values: &[AnyValue<'_>]) -> Result<Option<String>> {
    printf_conversions(format, values.len())?;
    printf_pieces_row(&parse_printf_format(format)?, values)
}

fn translate_function_printf(func: &sqlparser::ast::Function, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    let format = sql_string_literal(func, 0, "PRINTF")?;
    let args = translate_function_extract_args(func, now_utc)?;
    let supplied = args.len().saturating_sub(1);
    printf_conversions(&format, supplied)?;
    let pieces = parse_printf_format(&format)?;
    if supplied == 0 {
        return Ok(lit(format.replace("%%", "%")));
    }
    let fields: Vec<Expr> = args[1..]
        .iter()
        .enumerate()
        .map(|(index, arg)| arg.clone().alias(format!("_{index}")))
        .collect();
    Ok(polars_lazy::dsl::as_struct(fields).map(
        move |column| {
            let name = column.name().clone();
            let row_struct = column.struct_()?;
            let columns = row_struct.fields_as_series();
            let mut values = Vec::with_capacity(column.len());
            let mut row_values = Vec::with_capacity(columns.len());
            for row in 0..column.len() {
                row_values.clear();
                for series in &columns {
                    row_values.push(series.get(row)?);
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

/// A `RANGE` frame offset: a non-negative numeric literal, or an `INTERVAL` of fixed-length
/// units (weeks through seconds) in microseconds.
fn range_offset(offset: &sqlparser::ast::Expr) -> Result<f64> {
    match offset {
        sqlparser::ast::Expr::Interval(interval) => {
            let duration = interval_duration(interval)?;
            // `interval_duration` writes amount/unit runs such as `1w2d3h`.
            let mut micros: f64 = 0.0;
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
                let seconds = match unit {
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
                micros += amount * seconds * 1_000_000.0;
            }
            Ok(micros)
        }
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => text
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or_else(|| ExpressionError::UnsupportedOperation(format!("RANGE offset {offset} must be a non-negative number"))),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "RANGE offset {offset} must be a numeric literal"
        ))),
    }
}

/// One `{...}` field of a `FORMAT` string: the argument it reads and its layout.
#[derive(Clone, Debug)]
struct FormatField {
    argument: usize,
    fill: char,
    align: Option<char>,
    /// `+` (always), `-` (default), or ` ` (space for non-negative numbers).
    sign: Option<char>,
    /// `#`: `0x` / `0o` / `0b` prefixes for those types.
    alternate: bool,
    /// `0`: pad numbers with zeros after the sign.
    zero: bool,
    width: usize,
    width_arg: Option<usize>,
    /// `,`: group integer digits in threes.
    thousands: bool,
    precision: Option<usize>,
    precision_arg: Option<usize>,
    /// `f d s x X o b e E`, or none.
    kind: Option<char>,
}

#[derive(Clone, Debug)]
enum FormatPiece {
    Text(String),
    Field(FormatField),
}

/// Pure: parse a DuckDB/fmt-style format: `{}` (next argument), `{N}` (argument N,
/// from 0), `{{`/`}}`, and an optional `:[[fill]align][width][.precision][type]` spec.
fn parse_format_string(format: &str) -> Result<Vec<FormatPiece>> {
    let refuse = |detail: &str| ExpressionError::UnsupportedOperation(format!("FORMAT string '{format}': {detail}"));
    let parse_index = |text: &str| -> Result<usize> {
        if text.bytes().any(|byte| !byte.is_ascii_digit()) {
            return Err(refuse("a field index must contain decimal digits only"));
        }
        text.parse().map_err(|_| refuse("a field index must be a number such as {0}"))
    };
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut next_argument = 0_usize;
    let mut chars = format.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                text.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                text.push('}');
            }
            '}' => return Err(refuse("a single '}' must be written '}}'")),
            '{' => {
                let mut body = String::new();
                let mut depth = 1;
                loop {
                    match chars.next() {
                        Some('{') => {
                            depth += 1;
                            body.push('{');
                        }
                        Some('}') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                            body.push('}');
                        }
                        Some(inner) => body.push(inner),
                        None => return Err(refuse("a '{' is not closed")),
                    }
                }
                let (index, spec) = body.split_once(':').unwrap_or((body.as_str(), ""));
                let argument = if index.is_empty() {
                    let argument = next_argument;
                    next_argument += 1;
                    argument
                } else {
                    parse_index(index)?
                };
                let mut field = FormatField {
                    argument,
                    fill: ' ',
                    align: None,
                    sign: None,
                    alternate: false,
                    zero: false,
                    width: 0,
                    width_arg: None,
                    thousands: false,
                    precision: None,
                    precision_arg: None,
                    kind: None,
                };
                let spec: Vec<char> = spec.chars().collect();
                let mut at = 0;
                if spec.len() >= 2 && matches!(spec[1], '<' | '>' | '^' | '=') {
                    field.fill = spec[0];
                    field.align = Some(spec[1]);
                    at = 2;
                } else if spec.first().is_some_and(|align| matches!(align, '<' | '>' | '^' | '=')) {
                    field.align = spec.first().copied();
                    at = 1;
                }
                if spec.get(at).is_some_and(|sign| matches!(sign, '+' | '-' | ' ')) {
                    field.sign = spec.get(at).copied();
                    at += 1;
                }
                if spec.get(at) == Some(&'#') {
                    field.alternate = true;
                    at += 1;
                }
                if spec.get(at) == Some(&'0') {
                    field.zero = true;
                    at += 1;
                }
                if spec.get(at) == Some(&',') {
                    field.thousands = true;
                    at += 1;
                }
                let number = |at: &mut usize| -> Result<Option<usize>> {
                    let start = *at;
                    let mut value = 0_usize;
                    while let Some(character) = spec.get(*at).filter(|character| character.is_ascii_digit()) {
                        value = value.checked_mul(10).and_then(|value| value.checked_add(*character as usize - '0' as usize))
                            .ok_or_else(|| refuse("numeric field spec is too large"))?;
                        *at += 1;
                    }
                    Ok((*at != start).then_some(value.min(1024)))
                };
                if spec.get(at) == Some(&'{') {
                    at += 1;
                    let start = at;
                    while spec.get(at).is_some_and(|character| *character != '}') {
                        at += 1;
                    }
                    if spec.get(at) != Some(&'}') {
                        return Err(refuse("a nested width field is not closed"));
                    }
                    let nested: String = spec[start..at].iter().collect();
                    let index = if nested.is_empty() {
                        let index = next_argument;
                        next_argument += 1;
                        index
                    } else {
                        parse_index(&nested)?
                    };
                    field.width_arg = Some(index);
                    at += 1;
                } else {
                    field.width = number(&mut at)?.unwrap_or(0);
                }
                if spec.get(at) == Some(&'.') {
                    at += 1;
                    if spec.get(at) == Some(&'{') {
                        at += 1;
                        let start = at;
                        while spec.get(at).is_some_and(|character| *character != '}') {
                            at += 1;
                        }
                        if spec.get(at) != Some(&'}') {
                            return Err(refuse("a nested precision field is not closed"));
                        }
                        let nested: String = spec[start..at].iter().collect();
                        let index = if nested.is_empty() {
                            let index = next_argument;
                            next_argument += 1;
                            index
                        } else {
                            parse_index(&nested)?
                        };
                        field.precision_arg = Some(index);
                        at += 1;
                    } else {
                        field.precision = Some(number(&mut at)?.ok_or_else(|| refuse("a '.' must be followed by a precision"))?);
                    }
                }
                if spec.get(at).is_some_and(|kind| matches!(kind, 'f' | 'd' | 's' | 'x' | 'X' | 'o' | 'b' | 'e' | 'E')) {
                    field.kind = spec.get(at).copied();
                    at += 1;
                }
                if at != spec.len() {
                    return Err(refuse(
                        "supported field specs are [[fill]align][+|-| ][#][0][,][width][.precision][f|d|s|x|X|o|b|e|E]",
                    ));
                }
                if !text.is_empty() {
                    pieces.push(FormatPiece::Text(std::mem::take(&mut text)));
                }
                pieces.push(FormatPiece::Field(field));
            }
            other => text.push(other),
        }
    }
    if !text.is_empty() {
        pieces.push(FormatPiece::Text(text));
    }
    Ok(pieces)
}

/// Pure: one `FORMAT` field: numbers honor the precision, text is cut to it, and the
/// result is padded to the width (numbers right-aligned by default, text left).
fn format_field_value(field: &FormatField, value: &AnyValue<'_>) -> Result<String> {
    let boolean = value.dtype() == DataType::Boolean;
    let integer_kind = matches!(field.kind, Some('d' | 'x' | 'X' | 'o' | 'b'));
    let integer = value.dtype().is_integer() || (boolean && integer_kind);
    let floating = matches!(value.dtype(), DataType::Float32 | DataType::Float64);
    let text = matches!(value.dtype(), DataType::String)
        || matches!(value.dtype(), DataType::Date | DataType::Datetime(_, _) | DataType::Time);
    let kind_error = |kind: char| {
        ExpressionError::UnsupportedOperation(format!(
            "FORMAT type specifier '{kind}' does not format a {} value", value.dtype()
        ))
    };
    match field.kind {
        Some('d') if !integer => return Err(kind_error('d')),
        Some('s') if !text => return Err(kind_error('s')),
        Some('f' | 'e' | 'E') if !floating => return Err(kind_error(field.kind.unwrap_or('f'))),
        Some('x' | 'X' | 'o' | 'b') if !integer => return Err(kind_error(field.kind.unwrap_or('x'))),
        _ => {}
    }
    if field.precision.is_some() && (integer || boolean) {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT precision is not allowed for an integer or boolean value".to_string(),
        ));
    }
    if field.align == Some('=') && !value.dtype().is_primitive_numeric() && !boolean {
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
        && !boolean
        && (field.alternate || (field.zero && field.align.is_none()))
    {
        return Err(ExpressionError::UnsupportedOperation(
            "FORMAT numeric flags require a numeric or boolean value".to_string(),
        ));
    }
    let numeric = value.dtype().is_primitive_numeric() || (boolean && integer_kind);
    if numeric {
        return format_number_field(field, value);
    }
    let body = match (value, field.precision) {
        (AnyValue::String(text), precision) => precision.map_or_else(|| (*text).to_string(), |limit| text.chars().take(limit).collect()),
        (AnyValue::StringOwned(text), precision) => {
            precision.map_or_else(|| text.to_string(), |limit| text.chars().take(limit).collect())
        }
        (other, Some(precision)) if numeric => {
            let number = other.extract::<f64>().unwrap_or(f64::NAN);
            format!("{number:.precision$}")
        }
        // Polars' display form shortens floats (`1.2346e8`, `2.333333`); use the shortest
        // text that reads back as the same value, as `CAST(x AS VARCHAR)` does.
        (AnyValue::Float64(number), None) => {
            if number.is_nan() { "nan".to_string() } else { format!("{number:?}") }
        }
        (AnyValue::Float32(number), None) => {
            if number.is_nan() { "nan".to_string() } else { format!("{number:?}") }
        }
        (other, _) => other.to_string(),
    };
    let body = match field.precision {
        Some(limit) => body.chars().take(limit).collect(),
        None => body,
    };
    let fill = field.width.saturating_sub(body.chars().count());
    let pad = |count: usize| field.fill.to_string().repeat(count);
    if boolean && field.zero && field.align.is_none() {
        return Ok(format!("{body}{}", "0".repeat(fill)));
    }
    match field.align.unwrap_or(if numeric { '>' } else { '<' }) {
        '>' => Ok(format!("{}{body}", pad(fill))),
        '^' => Ok(format!("{}{body}{}", pad(fill / 2), pad(fill - fill / 2))),
        _ => Ok(format!("{body}{}", pad(fill))),
    }
}

/// Pure: one FORMAT row; `None` when a field reads a NULL value.
fn format_pieces_row(pieces: &[FormatPiece], values: &[AnyValue<'_>]) -> Result<Option<String>> {
    let mut text = String::new();
    for piece in pieces {
        match piece {
            FormatPiece::Text(literal) => text.push_str(literal),
            FormatPiece::Field(field) => {
                let mut field = field.clone();
                if let Some(index) = field.width_arg {
                    let width = values.get(index).unwrap_or(&AnyValue::Null);
                    if !width.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation("FORMAT width must be an integer".to_string()));
                    }
                    let width = format_size_integer(width).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation("FORMAT width must be an integer".to_string())
                    })?;
                    if width < 0 {
                        return Err(ExpressionError::UnsupportedOperation("FORMAT width must not be negative".to_string()));
                    }
                    field.width = width.min(1024) as usize;
                }
                if let Some(index) = field.precision_arg {
                    let precision = values.get(index).unwrap_or(&AnyValue::Null);
                    if !precision.dtype().is_integer() {
                        return Err(ExpressionError::UnsupportedOperation("FORMAT precision must be an integer".to_string()));
                    }
                    let precision = format_size_integer(precision).ok_or_else(|| {
                        ExpressionError::UnsupportedOperation("FORMAT precision must be an integer".to_string())
                    })?;
                    if precision < 0 {
                        return Err(ExpressionError::UnsupportedOperation("FORMAT precision must not be negative".to_string()));
                    }
                    field.precision = Some(precision.min(1024) as usize);
                }
                let value = values.get(field.argument).unwrap_or(&AnyValue::Null);
                if value.is_null() {
                    return Ok(None);
                }
                text.push_str(&format_field_value(&field, value)?);
            }
        }
    }
    Ok(Some(text))
}

/// Check that every FORMAT field reads a supplied argument.
fn check_format_arguments(format: &str, pieces: &[FormatPiece], supplied: usize) -> Result<()> {
    for piece in pieces {
        if let FormatPiece::Field(field) = piece {
            for argument in [Some(field.argument), field.width_arg, field.precision_arg].into_iter().flatten() {
                if argument >= supplied {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "FORMAT string '{format}' reads argument {argument} but only {supplied} follow it"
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

/// `FORMAT(format, args...)`: DuckDB/fmt-style formatting with a literal format string;
/// any NULL argument a field reads makes the row NULL.
fn translate_function_format(func: &sqlparser::ast::Function, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    let format = sql_string_literal(func, 0, "FORMAT")?;
    let pieces = parse_format_string(&format)?;
    let args = translate_function_extract_args(func, now_utc)?;
    let supplied = args.len().saturating_sub(1);
    check_format_arguments(&format, &pieces, supplied)?;
    if supplied == 0 {
        let text: String = pieces
            .iter()
            .map(|piece| match piece {
                FormatPiece::Text(text) => text.as_str(),
                FormatPiece::Field(_) => "",
            })
            .collect();
        return Ok(lit(text));
    }
    let fields: Vec<Expr> = args[1..].iter().enumerate().map(|(index, arg)| arg.clone().alias(format!("_{index}"))).collect();
    Ok(polars_lazy::dsl::as_struct(fields).map(
        move |column| {
            let name = column.name().clone();
            let columns = column.struct_()?.fields_as_series();
            let mut values = Vec::with_capacity(column.len());
            let mut row_values = Vec::with_capacity(columns.len());
            for row in 0..column.len() {
                row_values.clear();
                for series in &columns {
                    row_values.push(series.get(row)?);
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

/// Pure: for each row, the position of the smallest (or largest) non-NULL value within
/// `[first, last]` of `values`, or `None` for an empty or all-NULL frame. Builds a sparse
/// table of positions, so each frame is two overlapping power-of-two blocks.
fn range_extreme_positions(
    values: &Series,
    first: &Int64Chunked,
    last: &Int64Chunked,
    minimum: bool,
) -> PolarsResult<Vec<Option<usize>>> {
    let cells: Vec<AnyValue<'_>> = values.iter().collect();
    let better = |left: Option<usize>, right: Option<usize>| -> Option<usize> {
        match (left, right) {
            (Some(a), Some(b)) => {
                let ordering = cells[a].partial_cmp(&cells[b]).unwrap_or(std::cmp::Ordering::Equal);
                let keep_left = if minimum { ordering.is_le() } else { ordering.is_ge() };
                Some(if keep_left { a } else { b })
            }
            (one, None) | (None, one) => one,
        }
    };
    let mut table: Vec<Vec<Option<usize>>> = vec![(0..cells.len()).map(|index| (!cells[index].is_null()).then_some(index)).collect()];
    while (1_usize << table.len()) <= cells.len() {
        let step = 1_usize << (table.len() - 1);
        let previous = &table[table.len() - 1];
        let next = (0..cells.len())
            .map(|index| better(previous[index], previous.get(index + step).copied().flatten()))
            .collect();
        table.push(next);
    }
    let mut positions = Vec::with_capacity(cells.len());
    for (from, to) in first.iter().zip(last.iter()) {
        let (Some(from), Some(to)) = (from, to) else {
            positions.push(None);
            continue;
        };
        let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else {
            positions.push(None);
            continue;
        };
        if to < from || to >= cells.len() {
            positions.push(None);
            continue;
        }
        let level = usize::try_from((to - from + 1).ilog2()).unwrap_or(0);
        let block = 1_usize << level;
        positions.push(better(table[level][from], table[level][to + 1 - block]));
    }
    Ok(positions)
}

/// Pure: an Arrow type name as written for DataFusion's `ARROW_CAST`. Dictionary-encoded
/// text is plain text here (the encoding does not change values).
fn arrow_type_by_name(type_name: &str) -> Result<DataType> {
    let compact: String = type_name.chars().filter(|character| !character.is_whitespace()).collect();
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
        dictionary if dictionary.starts_with("Dictionary(") && dictionary.ends_with(",Utf8)") => DataType::String,
        _ => {
            return Err(ExpressionError::UnsupportedType(format!(
                "ARROW_CAST type '{type_name}': supported are Int8-64, UInt8-64, Float32/64, Boolean, Utf8/LargeUtf8/Utf8View, Date32, Timestamp(<unit>, None), and Dictionary(<key>, Utf8)"
            )));
        }
    })
}

/// Sample skewness (`G1`) or sample excess kurtosis (`G2`) of the non-NULL values, as
/// DuckDB's `SKEWNESS` / `KURTOSIS` compute them. NULL with too few values (3 for
/// skewness, 4 for kurtosis) or zero variance.
fn sample_moment_statistic(values: Expr, kurtosis: bool) -> Expr {
    let n = values.clone().count().cast(DataType::Float64);
    let deviation = values.clone() - values.mean();
    let moment = |power: i32| deviation.clone().pow(power).sum() / n.clone();
    let m2 = moment(2);
    let (statistic, minimum) = if kurtosis {
        let g2 = moment(4) / (m2.clone() * m2.clone()) - lit(3.0);
        let corrected = ((n.clone() + lit(1.0)) * g2 + lit(6.0)) * (n.clone() - lit(1.0))
            / ((n.clone() - lit(2.0)) * (n.clone() - lit(3.0)));
        (corrected, 4.0)
    } else {
        let g1 = moment(3) / m2.clone().pow(1.5);
        let corrected = g1 * (n.clone() * (n.clone() - lit(1.0))).sqrt() / (n.clone() - lit(2.0));
        (corrected, 3.0)
    };
    when(n.lt(lit(minimum)).or(m2.eq(lit(0.0)))).then(lit(NULL).cast(DataType::Float64)).otherwise(statistic)
}

fn compensated_total(values: impl Iterator<Item = f64>) -> f64 {
    let mut sum = 0.0;
    let mut correction = 0.0;
    for value in values {
        let adjusted = value - correction;
        let next = sum + adjusted;
        correction = (next - sum) - adjusted;
        sum = next;
    }
    sum
}

fn compensated_column(column: Column, mean: bool) -> PolarsResult<Column> {
    let list = column.as_materialized_series().list()?;
    let mut output = Vec::with_capacity(list.len());
    for index in 0..list.len() {
        let Some(values) = list.get_as_series(index) else {
            output.push(None);
            continue;
        };
        let values: Vec<f64> = values.cast(&DataType::Float64)?.f64()?.iter().flatten().collect();
        if values.is_empty() {
            output.push(None);
            continue;
        }
        let total = compensated_total(values.iter().copied());
        output.push(Some(if mean { total / values.len() as f64 } else { total }));
    }
    Ok(Series::new(column.name().clone(), output).into_column())
}

fn median_value(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        values[middle - 1].midpoint(values[middle])
    } else {
        values[middle]
    })
}

fn concat_arguments(columns: &[Column]) -> PolarsResult<Column> {
    let list_input = columns.iter().any(|column| matches!(column.dtype(), DataType::List(_)));
    if list_input && columns.iter().any(|column| !matches!(column.dtype(), DataType::List(_) | DataType::Null)) {
        return Err(PolarsError::SchemaMismatch("CONCAT cannot mix lists with other values".into()));
    }
    let length = columns.iter().map(Column::len).filter(|len| *len != 1).max().unwrap_or(1);
    if columns.iter().any(|column| column.len() != 1 && column.len() != length) {
        return Err(PolarsError::ShapeMismatch("CONCAT arguments must have matching lengths or be scalar".into()));
    }
    if list_input {
        let mut element: Option<DataType> = None;
        for column in columns {
            if let DataType::List(inner) = column.dtype() {
                element = Some(match element {
                    None => inner.as_ref().clone(),
                    Some(current) => polars_core::utils::try_get_supertype(&current, inner.as_ref())?,
                });
            }
        }
        let element = element.unwrap_or(DataType::Null);
        let mut lists = Vec::with_capacity(columns.len());
        for column in columns {
            lists.push(column.cast(&DataType::List(Box::new(element.clone())))?);
        }
        let mut rows = Vec::with_capacity(length);
        for row in 0..length {
            let mut combined = Series::new_empty(PlSmallStr::EMPTY, &element);
            for list in &lists {
                let series = if list.len() == 1 { list.list()?.get_as_series(0) } else { list.list()?.get_as_series(row) };
                if let Some(series) = series {
                    combined.append(&series)?;
                }
            }
            rows.push(Some(combined));
        }
        let mut result = ListChunked::from_iter(rows);
        result.rename(columns[0].name().clone());
        return Ok(result.into_column());
    }
    let mut strings = Vec::with_capacity(columns.len());
    for column in columns {
        let text = column.cast(&DataType::String)?;
        strings.push(text.str()?.clone());
    }
    let mut builder = StringChunkedBuilder::new(columns[0].name().clone(), length);
    for row in 0..length {
        let mut buffer = String::new();
        for text in &strings {
            let value = if text.len() == 1 { text.get(0) } else { text.get(row) };
            if let Some(value) = value {
                buffer.push_str(value);
            }
        }
        builder.append_value(&buffer);
    }
    Ok(builder.finish().into_column())
}

fn repeat_list_column(values: &Column, counts: &Int64Chunked) -> PolarsResult<Column> {
    let lists = values.list()?;
    let length = if lists.len() == 1 { counts.len() } else { lists.len() };
    if (lists.len() != length && lists.len() != 1) || (counts.len() != length && counts.len() != 1) {
        return Err(PolarsError::ShapeMismatch("REPEAT arguments must have matching lengths or be scalar".into()));
    }
    let scalar_list = if lists.len() == 1 { lists.get_as_series(0) } else { None };
    let scalar_count = if counts.len() == 1 { counts.get(0) } else { None };
    let mut rows = Vec::with_capacity(length);
    for index in 0..length {
        let inner = if lists.len() == 1 { scalar_list.clone() } else { lists.get_as_series(index) };
        let count = if counts.len() == 1 { scalar_count } else { counts.get(index) };
        let (Some(inner), Some(count)) = (inner, count) else {
            rows.push(None);
            continue;
        };
        let count = usize::try_from(count).map_err(|_| PolarsError::ComputeError("REPEAT count is too large".into()))?;
        inner.len().checked_mul(count).filter(|len| isize::try_from(*len).is_ok()).ok_or_else(|| PolarsError::ComputeError("SQL list result exceeds maximum capacity".into()))?;
        let mut repeated = Series::new_empty(inner.name().clone(), inner.dtype());
        for _ in 0..count {
            repeated.append(&inner)?;
        }
        rows.push(Some(repeated));
    }
    let mut result = ListChunked::from_iter(rows);
    result.rename(values.name().clone());
    Ok(result.into_column())
}

fn mad_column(column: Column) -> PolarsResult<Column> {
    let list = column.as_materialized_series().list()?;
    let mut output = Vec::with_capacity(list.len());
    for index in 0..list.len() {
        let Some(values) = list.get_as_series(index) else {
            output.push(None);
            continue;
        };
        let mut values: Vec<f64> = values.cast(&DataType::Float64)?.f64()?.iter().flatten().collect();
        let Some(median) = median_value(&mut values) else {
            output.push(None);
            continue;
        };
        let mut deviations: Vec<f64> = values.into_iter().map(|value| (value - median).abs()).collect();
        output.push(median_value(&mut deviations));
    }
    Ok(Series::new(column.name().clone(), output).into_column())
}

fn population_kurtosis(values: Expr) -> Expr {
    let n = values.clone().count().cast(DataType::Float64);
    let deviation = values.clone() - values.mean();
    let moment = |power: i32| deviation.clone().pow(power).sum() / n.clone();
    let m2 = moment(2);
    let g2 = moment(4) / (m2.clone() * m2.clone()) - lit(3.0);
    when(n.eq(lit(0.0)).or(m2.eq(lit(0.0)))).then(lit(NULL).cast(DataType::Float64)).otherwise(g2)
}

/// SQL-standard `REGR_*(y, x)` aggregates over the rows where both `y` and `x` are
/// non-NULL. Everything but `REGR_COUNT` is NULL over no pairs; `REGR_SLOPE`,
/// `REGR_INTERCEPT`, and `REGR_R2` are NULL when `x` does not vary, and `REGR_R2` is 1
/// when only `y` is constant.
fn regression_aggregate(name: &str, y: Expr, x: Expr) -> Expr {
    let paired = y.clone().is_not_null().and(x.clone().is_not_null());
    let mask = |value: Expr| when(paired.clone()).then(value.cast(DataType::Float64)).otherwise(lit(NULL).cast(DataType::Float64));
    let (y, x) = (mask(y), mask(x));
    let n = paired.clone().cast(DataType::Int64).sum();
    let (avg_x, avg_y) = (x.clone().mean(), y.clone().mean());
    let (dx, dy) = (x - avg_x.clone(), y - avg_y.clone());
    let sxx = (dx.clone() * dx.clone()).sum();
    let syy = (dy.clone() * dy.clone()).sum();
    let sxy = (dx * dy).sum();
    let null = || lit(NULL).cast(DataType::Float64);
    let none = n.clone().eq(lit(0_i64));
    let flat_x = sxx.clone().eq(lit(0.0));
    let slope = sxy.clone() / sxx.clone();
    match name {
        "REGR_COUNT" => n,
        "REGR_AVGX" => avg_x,
        "REGR_AVGY" => avg_y,
        "REGR_SXX" => when(none).then(null()).otherwise(sxx),
        "REGR_SYY" => when(none).then(null()).otherwise(syy),
        "REGR_SXY" => when(none).then(null()).otherwise(sxy),
        "REGR_SLOPE" => when(none.or(flat_x)).then(null()).otherwise(slope),
        "REGR_INTERCEPT" => when(none.or(flat_x)).then(null()).otherwise(avg_y - slope * avg_x),
        _ => when(none.or(flat_x))
            .then(null())
            .when(syy.clone().eq(lit(0.0)))
            .then(lit(1.0))
            .otherwise(sxy.clone() * sxy / (sxx * syy)),
    }
}

/// DuckDB's spelling of a column type, as `TYPEOF` reports it.
fn duckdb_type_name(data_type: &DataType) -> String {
    match data_type {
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
        DataType::List(inner) => format!("{}[]", duckdb_type_name(inner)),
        DataType::Array(inner, width) => format!("{}[{width}]", duckdb_type_name(inner)),
        DataType::Null => "\"NULL\"".to_string(),
        other => other.to_string().to_uppercase(),
    }
}

/// A whole-partition window over an aggregate with no running form: the grouped
/// aggregate evaluated per partition. An `ORDER BY` in `OVER` would ask for a running
/// frame, which these do not support, so it is refused.
fn translate_partition_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    if !spec.order_by.is_empty() || spec.window_frame.is_some() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} OVER (...) supports PARTITION BY only; ORDER BY and frames (running {name}) are not supported"
        )));
    }
    if func.distinct {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "DISTINCT is not implemented for {name} window aggregates"
        )));
    }
    let partition_by = window_partition_by(func, name, now_utc)?;
    let partition_by = if partition_by.is_empty() { vec![lit(1_i64)] } else { partition_by };
    let args = translate_function_extract_args(func, now_utc)?;
    let mut plain = func.clone();
    plain.over = None;
    translate_function_aggregate(&plain, name, &args, now_utc)?
        .over(partition_by)
        .map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
}

/// A DATEDIFF-style call's unit (quoted or bare, any case, optional plural) when it is
/// week or a unit below a day, normalized to its singular name; `None` otherwise.
fn datediff_sub_month_unit(func: &sqlparser::ast::Function) -> Option<&'static str> {
    let unit = match func.args.first() {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => match expr {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) => text.clone(),
            sqlparser::ast::Expr::Identifier(ident) => ident.value.clone(),
            _ => return None,
        },
        _ => return None,
    };
    let unit = unit.to_ascii_lowercase();
    let singular = unit.strip_suffix('s').unwrap_or(&unit);
    ["week", "day", "hour", "minute", "second", "millisecond", "microsecond"]
        .into_iter()
        .find(|known| *known == singular)
}

#[derive(Clone, Copy)]
enum ListMetric {
    Dot,
    NegativeDot,
    Distance,
    CosineSimilarity,
    CosineDistance,
}

fn string_list_literal(values: &[&str]) -> Expr {
    let series = Series::new(PlSmallStr::EMPTY, values);
    let list = ListChunked::from_iter([Some(series)]).into_series();
    lit(list)
}

/// Sum signed-integer list elements in Int128 so overflow becomes an error, not a panic.
fn list_sum_expr(values: Expr, name: &'static str) -> Expr {
    values.map(
        move |column| {
            let DataType::List(inner) = column.dtype() else {
                return Ok(column);
            };
            if !matches!(inner.as_ref(), DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64) {
                return Ok(column.list()?.lst_sum()?.into_column());
            }
            let lists = column.list()?;
            let mut rows: Vec<Option<i64>> = Vec::with_capacity(lists.len());
            for row in lists.amortized_iter() {
                let Some(row) = row else {
                    rows.push(None);
                    continue;
                };
                let values = row.as_ref().cast(&DataType::Int64)?;
                let mut sum: i128 = 0;
                for value in values.i64()?.iter().flatten() {
                    sum = sum.checked_add(i128::from(value)).ok_or_else(|| {
                        PolarsError::ComputeError(format!("{name} overflowed the 64-bit integer range").into())
                    })?;
                }
                let fits = match inner.as_ref() {
                    DataType::Int8 => i8::try_from(sum).is_ok(),
                    DataType::Int16 => i16::try_from(sum).is_ok(),
                    DataType::Int32 => i32::try_from(sum).is_ok(),
                    _ => i64::try_from(sum).is_ok(),
                };
                if !fits {
                    return Err(PolarsError::ComputeError(format!("{name} overflowed its element integer range").into()));
                }
                rows.push(Some(sum as i64));
            }
            let output = Series::new(column.name().clone(), rows).cast(inner.as_ref())?;
            Ok(output.into_column())
        },
        |_, field| {
            let dtype = match field.dtype() {
                DataType::List(inner) => match inner.as_ref() {
                    DataType::Boolean => DataType::UInt32,
                    DataType::Null => DataType::Null,
                    inner => inner.clone(),
                },
                dtype => dtype.clone(),
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Multiply non-NULL list elements as Float64; all-NULL/empty lists give NULL.
fn list_product_float_expr(values: Expr) -> Expr {
    values.map(
        |column| {
            let lists = column.list()?;
            let mut rows: Vec<Option<f64>> = Vec::with_capacity(lists.len());
            for row in lists.amortized_iter() {
                let Some(row) = row else {
                    rows.push(None);
                    continue;
                };
                let values = row.as_ref().cast(&DataType::Float64)?;
                let values = values.f64()?;
                let mut product = 1.0_f64;
                let mut found = false;
                for value in values.iter().flatten() {
                    product *= value;
                    found = true;
                }
                rows.push(found.then_some(product));
            }
            Ok(Series::new(column.name().clone(), rows).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
    )
}

fn list_metric_kind(name: &str) -> Option<ListMetric> {
    match name {
        "LIST_DOT_PRODUCT" => Some(ListMetric::Dot),
        "LIST_NEGATIVE_DOT_PRODUCT" => Some(ListMetric::NegativeDot),
        "LIST_DISTANCE" => Some(ListMetric::Distance),
        "LIST_COSINE_SIMILARITY" => Some(ListMetric::CosineSimilarity),
        "LIST_COSINE_DISTANCE" => Some(ListMetric::CosineDistance),
        _ => None,
    }
}

fn list_metric_value(metric: ListMetric, left: &[f64], right: &[f64]) -> f64 {
    let dot: f64 = left.iter().zip(right).map(|(left, right)| left * right).sum();
    let value = match metric {
        ListMetric::Dot => dot,
        ListMetric::NegativeDot => -dot,
        ListMetric::Distance => left
            .iter()
            .zip(right)
            .map(|(left, right)| (left - right).powi(2))
            .sum::<f64>()
            .sqrt(),
        ListMetric::CosineSimilarity | ListMetric::CosineDistance => {
            let left_norm = left.iter().map(|value| value * value).sum::<f64>();
            let right_norm = right.iter().map(|value| value * value).sum::<f64>();
            let similarity = if left_norm == 0.0 || right_norm == 0.0 {
                -1.0
            } else {
                dot / (left_norm * right_norm).sqrt()
            };
            if matches!(metric, ListMetric::CosineDistance) {
                1.0 - similarity
            } else {
                similarity
            }
        }
    };
    if value == 0.0 { 0.0 } else { value }
}

fn list_metric_values(column: &Series, side: &str) -> PolarsResult<Vec<f64>> {
    let values = column.cast(&DataType::Float64)?;
    let values = values.f64()?;
    if values.null_count() > 0 {
        return Err(PolarsError::ComputeError(
            format!("list metric: {side} argument can not contain NULL values").into(),
        ));
    }
    Ok(values.iter().flatten().collect())
}

fn list_metric_column(left: &Column, right: &Column, name: &str, metric: ListMetric) -> PolarsResult<Column> {
    let left_lists = left.as_materialized_series().list()?;
    let right_lists = right.as_materialized_series().list()?;
    if left_lists.len() != right_lists.len() {
        return Err(PolarsError::ShapeMismatch(
            format!(
                "{name}: list inputs must have the same number of rows, got '{}' and '{}'",
                left_lists.len(),
                right_lists.len()
            )
            .into(),
        ));
    }
    let mut output = Vec::with_capacity(left_lists.len());
    for index in 0..left_lists.len() {
        let (Some(left_values), Some(right_values)) =
            (left_lists.get_as_series(index), right_lists.get_as_series(index))
        else {
            output.push(None);
            continue;
        };
        let (left_values, right_values) = (
            list_metric_values(&left_values, "left")?,
            list_metric_values(&right_values, "right")?,
        );
        if left_values.len() != right_values.len() {
            return Err(PolarsError::ComputeError(
                format!(
                    "{name}: list dimensions must be equal, got left length '{}' and right length '{}'",
                    left_values.len(),
                    right_values.len()
                )
                .into(),
            ));
        }
        output.push(Some(list_metric_value(metric, &left_values, &right_values)));
    }
    Ok(Series::new(left.name().clone(), output).into_column())
}

fn cross_product_values(left: &Series, right: &Series) -> PolarsResult<[f64; 3]> {
    let left = list_metric_values(left, "left")?;
    let right = list_metric_values(right, "right")?;
    if left.len() != 3 || right.len() != 3 {
        return Err(PolarsError::ComputeError(
            format!(
                "array_cross_product: both lists must have length 3, got '{}' and '{}'",
                left.len(),
                right.len()
            )
            .into(),
        ));
    }
    Ok([
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ])
}

fn cross_product_column(left: &Column, right: &Column) -> PolarsResult<Column> {
    let left_lists = left.as_materialized_series().list()?;
    let right_lists = right.as_materialized_series().list()?;
    if left_lists.len() != right_lists.len() {
        return Err(PolarsError::ShapeMismatch(
            format!(
                "array_cross_product: list inputs must have the same number of rows, got '{}' and '{}'",
                left_lists.len(),
                right_lists.len()
            )
            .into(),
        ));
    }
    let mut output: Vec<Option<Series>> = Vec::with_capacity(left_lists.len());
    for index in 0..left_lists.len() {
        let (Some(left_values), Some(right_values)) =
            (left_lists.get_as_series(index), right_lists.get_as_series(index))
        else {
            output.push(None);
            continue;
        };
        let values = cross_product_values(&left_values, &right_values)?;
        output.push(Some(Series::new(PlSmallStr::EMPTY, values)));
    }
    let mut series = ListChunked::from_iter(output).into_series();
    series.rename(left.name().clone());
    Ok(series.into_column())
}

fn translate_cross_product(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if [0, 1]
        .into_iter()
        .filter_map(|index| function_argument_expr(func, index))
        .any(expression_is_null_literal)
    {
        return Ok(lit(NULL).cast(DataType::List(Box::new(DataType::Float64))));
    }
    let args = translate_function_extract_args(func, now_utc)?;
    require_args("ARRAY_CROSS_PRODUCT", &args, 2)?;
    Ok(args[0].clone().map_many(
        move |columns| cross_product_column(&columns[0], &columns[1]),
        &[args[1].clone()],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(DataType::Float64)))),
    ))
}

fn translate_list_metric(
    func: &sqlparser::ast::Function,
    name: &str,
    metric: ListMetric,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if [0, 1]
        .into_iter()
        .filter_map(|index| function_argument_expr(func, index))
        .any(expression_is_null_literal)
    {
        return Ok(lit(NULL).cast(DataType::Float64));
    }
    let args = translate_function_extract_args(func, now_utc)?;
    require_args(name, &args, 2)?;
    let name = name.to_string();
    Ok(args[0].clone().map_many(
        move |columns| list_metric_column(&columns[0], &columns[1], &name, metric),
        &[args[1].clone()],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Float64)),
    ))
}

/// Column name standing in for a lambda's parameter while its body is translated.
const LAMBDA_ELEMENT_MARKER: &str = "__seaglass_lambda_element";

/// The lambda parameter name and body of a DuckDB-style `x -> body` argument.
#[derive(Clone, Copy)]
enum ListReducer {
    Sum,
    Minus,
    Product,
    Divide,
    Modulo,
    Concat,
    Min,
    Max,
    BitAnd,
    BitOr,
    ShiftLeft,
    ShiftRight,
    IntegerDivide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BinaryReducer {
    Divide,
    Modulo,
    IntegerDivide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BitwiseReducer {
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRight,
}

fn list_reduce_bitwise_expr(list: Expr, initial: Option<Expr>, reducer: BitwiseReducer) -> Expr {
    match initial {
        Some(initial) => list.map_many(
            move |columns| list_reduce_bitwise_column(&columns[0], Some(&columns[1]), reducer),
            &[initial],
            |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Int64)),
        ),
        None => list.map(
            move |column| list_reduce_bitwise_column(&column, None, reducer),
            |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
        ),
    }
}

fn list_reduce_bitwise_column(list: &Column, initial: Option<&Column>, reducer: BitwiseReducer) -> PolarsResult<Column> {
    let lists = list.list()?;
    let has_initial = initial.is_some();
    let name = list.name().clone();
    let mut output = Vec::with_capacity(lists.len());
    for index in 0..lists.len() {
        let Some(values) = lists.get_as_series(index) else {
            output.push(None);
            continue;
        };
        let mut accumulator: Option<i64> = None;
        if let Some(initial) = initial {
            let value = initial.get(if initial.len() == 1 { 0 } else { index })?;
            if value.is_null() {
                output.push(None);
                continue;
            }
            let Some(value) = any_integer(&value) else {
                return Err(PolarsError::ComputeError("LIST_REDUCE bitwise reducers need integer values".into()));
            };
            accumulator = Some(value);
        }
        let mut invalid = false;
        for (position, value) in values.iter().enumerate() {
            if position == 0 && !has_initial {
                if value.is_null() {
                    invalid = true;
                    break;
                }
                let Some(value) = any_integer(&value) else {
                    return Err(PolarsError::ComputeError("LIST_REDUCE bitwise reducers need integer values".into()));
                };
                accumulator = Some(value);
                continue;
            }
            if value.is_null() {
                invalid = true;
                break;
            }
            let Some(operand) = any_integer(&value) else {
                return Err(PolarsError::ComputeError("LIST_REDUCE bitwise reducers need integer values".into()));
            };
            let Some(current) = accumulator else {
                invalid = true;
                break;
            };
            let value = match reducer {
                BitwiseReducer::And => current & operand,
                BitwiseReducer::Or => current | operand,
                BitwiseReducer::Xor => current ^ operand,
                BitwiseReducer::ShiftLeft | BitwiseReducer::ShiftRight => {
                    let Ok(shift) = u32::try_from(operand) else {
                        return Err(PolarsError::ComputeError(
                            "LIST_REDUCE shift count must be between 0 and 63".into(),
                        ));
                    };
                    let shifted = if reducer == BitwiseReducer::ShiftLeft {
                        current.checked_shl(shift)
                    } else {
                        current.checked_shr(shift)
                    };
                    let Some(shifted) = shifted else {
                        return Err(PolarsError::ComputeError(
                            "LIST_REDUCE shift count must be between 0 and 63".into(),
                        ));
                    };
                    shifted
                }
            };
            accumulator = Some(value);
        }
        output.push(if invalid { None } else { accumulator });
    }
    Ok(Series::new(name, output).into_column())
}

fn list_reduce_binary_expr(list: Expr, initial: Option<Expr>, reducer: BinaryReducer) -> Expr {
    match initial {
        Some(initial) => list.map_many(
            move |columns| list_reduce_binary_column(&columns[0], Some(&columns[1]), reducer),
            &[initial],
            |_, fields| Ok(Field::new(fields[0].name().clone(), reduce_binary_dtype(fields[0].dtype(), Some(fields[1].dtype())))),
        ),
        None => list.map(
            move |column| list_reduce_binary_column(&column, None, reducer),
            |_, field| Ok(Field::new(field.name().clone(), reduce_binary_dtype(field.dtype(), None))),
        ),
    }
}

fn reduce_binary_dtype(list: &DataType, initial: Option<&DataType>) -> DataType {
    let integer = matches!(list, DataType::List(inner) if inner.is_integer())
        && initial.is_none_or(|dtype| dtype.is_integer());
    if integer { DataType::Int64 } else { DataType::Float64 }
}

fn list_reduce_binary_column(list: &Column, initial: Option<&Column>, reducer: BinaryReducer) -> PolarsResult<Column> {
    let lists = list.list()?;
    let has_initial = initial.is_some();
    let integer = lists.inner_dtype().is_integer()
        && initial.is_none_or(|column| column.dtype().is_integer());
    if reducer == BinaryReducer::IntegerDivide && !integer {
        return Err(PolarsError::ComputeError(
            "LIST_REDUCE integer division needs integer values".into(),
        ));
    }
    let name = list.name().clone();
    let mut integer_values = Vec::with_capacity(lists.len());
    let mut float_values = Vec::with_capacity(lists.len());
    for index in 0..lists.len() {
        let Some(values) = lists.get_as_series(index) else {
            if integer { integer_values.push(None); } else { float_values.push(None); }
            continue;
        };
        let mut accumulator_int: Option<i64> = None;
        let mut accumulator_float: Option<f64> = None;
        if let Some(initial) = initial {
            let value = initial.get(if initial.len() == 1 { 0 } else { index })?;
            if value.is_null() {
                if integer { integer_values.push(None); } else { float_values.push(None); }
                continue;
            }
            if integer {
                let Some(value) = any_integer(&value) else {
                    return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                };
                accumulator_int = Some(value);
            } else {
                let Some(value) = any_float(&value) else {
                    return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                };
                accumulator_float = Some(value);
            }
        }
        let mut invalid = false;
        for (position, value) in values.iter().enumerate() {
            if position == 0 && !has_initial {
                if value.is_null() { invalid = true; break; }
                if integer {
                    let Some(value) = any_integer(&value) else {
                        return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                    };
                    accumulator_int = Some(value);
                } else {
                    let Some(value) = any_float(&value) else {
                        return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                    };
                    accumulator_float = Some(value);
                }
                continue;
            }
            if value.is_null() { invalid = true; break; }
            if integer {
                let Some(divisor) = any_integer(&value) else {
                    return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                };
                if divisor == 0 {
                    if reducer != BinaryReducer::Divide { invalid = true; break; }
                    return Err(PolarsError::ComputeError("Division by zero".into()));
                }
                let Some(current) = accumulator_int else { invalid = true; break; };
                match reducer {
                    BinaryReducer::Modulo => accumulator_int = current.checked_rem(divisor),
                    BinaryReducer::IntegerDivide => accumulator_int = current.checked_div(divisor),
                    BinaryReducer::Divide => {
                        // DuckDB's integer list_reduce accumulates the DOUBLE result and casts it
                        // back to integer with round-half-to-even at every step.
                        let result = (current as f64 / divisor as f64).round_ties_even();
                        if !result.is_finite() || result < i64::MIN as f64 || result > i64::MAX as f64 {
                            return Err(PolarsError::ComputeError(
                                "LIST_REDUCE division overflowed the 64-bit integer range".into(),
                            ));
                        }
                        accumulator_int = Some(result as i64);
                    }
                }
                if accumulator_int.is_none() {
                    return Err(PolarsError::ComputeError("LIST_REDUCE division overflowed the 64-bit integer range".into()));
                }
            } else {
                let Some(divisor) = any_float(&value) else {
                    return Err(PolarsError::ComputeError("LIST_REDUCE division needs numeric values".into()));
                };
                if divisor == 0.0 {
                    if reducer == BinaryReducer::Modulo { invalid = true; break; }
                    return Err(PolarsError::ComputeError("Division by zero".into()));
                }
                let Some(current) = accumulator_float else { invalid = true; break; };
                accumulator_float = Some(if reducer == BinaryReducer::Modulo { current % divisor } else { current / divisor });
            }
        }
        if integer {
            integer_values.push((!invalid).then_some(accumulator_int).flatten());
        } else {
            float_values.push((!invalid).then_some(accumulator_float).flatten());
        }
    }
    if integer {
        Ok(Int64Chunked::from_iter_options(name, integer_values.into_iter()).into_column())
    } else {
        Ok(Float64Chunked::from_iter_options(name, float_values.into_iter()).into_column())
    }
}

fn list_product_expr(list: Expr) -> Expr {
    list.map(
        |column| {
            let lists = column.list()?;
            let name = column.name().clone();
            let integer = lists.inner_dtype().is_integer();
            let mut int_values: Vec<Option<i64>> = Vec::with_capacity(column.len());
            let mut float_values: Vec<Option<f64>> = Vec::with_capacity(column.len());
            for list in lists.amortized_iter() {
                let Some(list) = list else {
                    if integer { int_values.push(None); } else { float_values.push(None); }
                    continue;
                };
                let mut product_int = 1_i64;
                let mut product_float = 1.0_f64;
                let mut invalid = false;
                for value in list.as_ref().iter() {
                    if value.is_null() {
                        invalid = true;
                        break;
                    }
                    if integer {
                        let Some(value) = any_integer(&value) else {
                            return Err(PolarsError::ComputeError("LIST_REDUCE product needs numeric list values".into()));
                        };
                        product_int = product_int.checked_mul(value).ok_or_else(|| {
                            PolarsError::ComputeError("LIST_REDUCE product overflowed the 64-bit integer range".into())
                        })?;
                    } else {
                        let Some(value) = any_float(&value) else {
                            return Err(PolarsError::ComputeError("LIST_REDUCE product needs numeric list values".into()));
                        };
                        product_float *= value;
                    }
                }
                if integer {
                    int_values.push((!invalid).then_some(product_int));
                } else {
                    float_values.push((!invalid).then_some(product_float));
                }
            }
            if integer {
                Ok(Int64Chunked::from_iter_options(name, int_values.into_iter()).into_column())
            } else {
                Ok(Float64Chunked::from_iter_options(name, float_values.into_iter()).into_column())
            }
        },
        |_, field| {
            let integer = matches!(field.dtype(), DataType::List(inner) if inner.is_integer());
            Ok(Field::new(field.name().clone(), if integer { DataType::Int64 } else { DataType::Float64 }))
        },
    )
}

fn lambda_argument2(arg: Option<&sqlparser::ast::FunctionArg>) -> Option<((&str, &str), &sqlparser::ast::Expr)> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::JsonAccess {
        left,
        operator: sqlparser::ast::JsonOperator::Arrow,
        right,
    })) = arg?
    else {
        return None;
    };
    let sqlparser::ast::Expr::Tuple(params) = left.as_ref() else { return None };
    let [sqlparser::ast::Expr::Identifier(first), sqlparser::ast::Expr::Identifier(second)] = params.as_slice() else {
        return None;
    };
    Some(((first.value.as_str(), second.value.as_str()), right.as_ref()))
}

fn translate_list_reduce(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 2 && func.args.len() != 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 2,
            actual: func.args.len(),
        });
    }
    let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(list))) = func.args.first() else {
        return Err(ExpressionError::UnsupportedOperation(format!("{name} takes a list and a lambda")));
    };
    let Some(((left, right), body)) = lambda_argument2(func.args.get(1)) else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} lambda must have the form (x, y) -> x + y"
        )));
    };
    let is_param = |expr: &sqlparser::ast::Expr| match expr {
        sqlparser::ast::Expr::Identifier(ident) => ident.value.eq_ignore_ascii_case(left) || ident.value.eq_ignore_ascii_case(right),
        _ => false,
    };
    let reducer = match body {
        sqlparser::ast::Expr::BinaryOp { left: lhs, op, right: rhs } if is_param(lhs) && is_param(rhs) => match op {
            sqlparser::ast::BinaryOperator::Plus => ListReducer::Sum,
            sqlparser::ast::BinaryOperator::Multiply => ListReducer::Product,
            sqlparser::ast::BinaryOperator::Divide => ListReducer::Divide,
            sqlparser::ast::BinaryOperator::Modulo => ListReducer::Modulo,
            sqlparser::ast::BinaryOperator::StringConcat => ListReducer::Concat,
            sqlparser::ast::BinaryOperator::BitwiseAnd => ListReducer::BitAnd,
            sqlparser::ast::BinaryOperator::BitwiseOr => ListReducer::BitOr,
            sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft => ListReducer::ShiftLeft,
            sqlparser::ast::BinaryOperator::PGBitwiseShiftRight => ListReducer::ShiftRight,
            sqlparser::ast::BinaryOperator::DuckIntegerDivide => ListReducer::IntegerDivide,
            sqlparser::ast::BinaryOperator::Minus
                if matches!(lhs.as_ref(), sqlparser::ast::Expr::Identifier(ident) if ident.value.eq_ignore_ascii_case(left))
                    && matches!(rhs.as_ref(), sqlparser::ast::Expr::Identifier(ident) if ident.value.eq_ignore_ascii_case(right)) =>
            {
                ListReducer::Minus
            }
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "{name} supports reducers x + y, x - y, x * y, x / y, x % y, x // y, x || y, x & y, x | y, x << y, x >> y, LEAST(x, y) and GREATEST(x, y)"
                )))
            }
        },
        sqlparser::ast::Expr::Function(function) => {
            let function_name = function.name.to_string().to_uppercase();
            let valid = matches!(function_name.as_str(), "LEAST" | "GREATEST")
                && matches!(function.args.as_slice(), [
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(a)),
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(b)),
                ] if is_param(a) && is_param(b));
            if !valid {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "{name} supports reducers x + y, x - y, x * y, x / y, x % y, x // y, x || y, x & y, x | y, x << y, x >> y, LEAST(x, y) and GREATEST(x, y)"
                )));
            }
            if function_name == "LEAST" { ListReducer::Min } else { ListReducer::Max }
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} supports reducers x + y, x - y, x * y, x / y, x % y, x // y, x || y, x & y, x | y, x << y, x >> y, LEAST(x, y) and GREATEST(x, y)"
            )))
        }
    };
    let list = translate_inner(list, now_utc)?;
    let initial = match func.args.get(2) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => Some(translate_inner(expr, now_utc)?),
        None => None,
        Some(_) => return Err(ExpressionError::UnsupportedOperation(format!("{name} initial value must be an expression"))),
    };
    let list = if initial.is_none() {
        list.map(
            |column| {
                for list in column.list()?.amortized_iter().flatten() {
                    if list.as_ref().is_empty() {
                        return Err(PolarsError::ComputeError("Cannot perform list_reduce on an empty input list".into()));
                    }
                }
                Ok(column)
            },
            |_, field| Ok(field.clone()),
        )
    } else {
        list
    };
    if matches!(reducer, ListReducer::Divide | ListReducer::Modulo | ListReducer::IntegerDivide) {
        let operation = match reducer {
            ListReducer::Divide => BinaryReducer::Divide,
            ListReducer::Modulo => BinaryReducer::Modulo,
            _ => BinaryReducer::IntegerDivide,
        };
        return Ok(list_reduce_binary_expr(list, initial, operation));
    }
    if matches!(reducer, ListReducer::BitAnd | ListReducer::BitOr | ListReducer::ShiftLeft | ListReducer::ShiftRight) {
        let operation = match reducer {
            ListReducer::BitAnd => BitwiseReducer::And,
            ListReducer::BitOr => BitwiseReducer::Or,
            ListReducer::ShiftLeft => BitwiseReducer::ShiftLeft,
            _ => BitwiseReducer::ShiftRight,
        };
        return Ok(list_reduce_bitwise_expr(list, initial, operation));
    }
    let has_null = list
        .clone()
        .list()
        .eval(polars_lazy::dsl::element().is_null().cast(DataType::Int64))
        .list()
        .sum()
        .cast(DataType::Int64)
        .gt(lit(0_i64));
    let empty = list.clone().list().len().eq(lit(0_i64));
    let total = list.clone().list().sum();
    let aggregate = match reducer {
        ListReducer::Sum => total.clone(),
        ListReducer::Minus => {
            let first = list.clone().list().first();
            first.clone() - (total.clone() - first)
        }
        ListReducer::Product => list_product_expr(list.clone()),
        ListReducer::Divide | ListReducer::Modulo | ListReducer::IntegerDivide => {
            return Err(ExpressionError::UnsupportedOperation("LIST_REDUCE division/modulo is handled separately".to_string()))
        }
        ListReducer::BitAnd | ListReducer::BitOr | ListReducer::ShiftLeft | ListReducer::ShiftRight => {
            return Err(ExpressionError::UnsupportedOperation("LIST_REDUCE bitwise reducers are handled separately".to_string()))
        }
        ListReducer::Concat => {
            let strings = list.clone().list().eval(polars_lazy::dsl::element().cast(DataType::String));
            join_string_lists(strings, lit(""), true)
        }
        ListReducer::Min => list.clone().list().min(),
        ListReducer::Max => list.clone().list().max(),
    };
    Ok(match initial {
        None => when(has_null).then(lit(NULL)).otherwise(aggregate),
        Some(initial) => {
            let combined = match reducer {
                ListReducer::Sum => initial.clone() + aggregate,
                ListReducer::Minus => initial.clone() - total,
                ListReducer::Product => initial.clone() * aggregate,
                ListReducer::Divide | ListReducer::Modulo | ListReducer::IntegerDivide => {
                    return Err(ExpressionError::UnsupportedOperation("LIST_REDUCE division/modulo is handled separately".to_string()))
                }
                ListReducer::BitAnd | ListReducer::BitOr | ListReducer::ShiftLeft | ListReducer::ShiftRight => {
                    return Err(ExpressionError::UnsupportedOperation("LIST_REDUCE bitwise reducers are handled separately".to_string()))
                }
                ListReducer::Concat => polars_lazy::dsl::concat_str(
                    [initial.clone().cast(DataType::String), aggregate],
                    "",
                    false,
                ),
                ListReducer::Min => polars_lazy::dsl::min_horizontal([initial.clone(), aggregate])
                    .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?,
                ListReducer::Max => polars_lazy::dsl::max_horizontal([initial.clone(), aggregate])
                    .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?,
            };
            let empty_value = if matches!(reducer, ListReducer::Concat) {
                initial.clone().cast(DataType::String)
            } else {
                initial.clone()
            };
            when(initial.clone().is_null().or(has_null))
                .then(lit(NULL))
                .when(empty)
                .then(empty_value)
                .otherwise(combined)
        }
    })
}

fn lambda_argument(arg: Option<&sqlparser::ast::FunctionArg>) -> Option<(&str, &sqlparser::ast::Expr)> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::JsonAccess {
        left,
        operator: sqlparser::ast::JsonOperator::Arrow,
        right,
    })) = arg?
    else {
        return None;
    };
    let sqlparser::ast::Expr::Identifier(parameter) = left.as_ref() else { return None };
    Some((parameter.value.as_str(), right.as_ref()))
}

/// DuckDB's `LIST_TRANSFORM(list, x -> body)` (also `LIST_APPLY`, `ARRAY_TRANSFORM`,
/// `ARRAY_APPLY`) and `LIST_FILTER(list, x -> predicate)` (`ARRAY_FILTER`): the body runs
/// once per element. It may read only its parameter; outer columns are refused because
/// Polars evaluates it per list. `None` when `func` is not such a call.
fn translate_list_lambda(func: &sqlparser::ast::Function, now_utc: Option<&DateTimeUtc>) -> Result<Option<Expr>> {
    let name = func.name.to_string().to_uppercase();
    if matches!(name.as_str(), "LIST_REDUCE" | "ARRAY_REDUCE" | "REDUCE") {
        return translate_list_reduce(func, &name, now_utc).map(Some);
    }
    let filter = match name.as_str() {
        "LIST_TRANSFORM" | "LIST_APPLY" | "ARRAY_TRANSFORM" | "ARRAY_APPLY" | "APPLY" => false,
        "LIST_FILTER" | "ARRAY_FILTER" | "FILTER" => true,
        _ => return Ok(None),
    };
    let (Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(list))), Some((parameter, body)), 2) =
        (func.args.first(), lambda_argument(func.args.get(1)), func.args.len())
    else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} takes a list and a lambda such as x -> x * 2"
        )));
    };
    // Rename the parameter to the marker column, translate, then make the marker the list element.
    struct Rename<'p>(&'p str);
    impl sqlparser::ast::VisitorMut for Rename<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if let sqlparser::ast::Expr::Identifier(ident) = expr {
                if ident.value.eq_ignore_ascii_case(self.0) {
                    *ident = sqlparser::ast::Ident::new(LAMBDA_ELEMENT_MARKER);
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut body = body.clone();
    let _ = sqlparser::ast::VisitMut::visit(&mut body, &mut Rename(parameter));
    let translated = translate_inner(&body, now_utc)?;
    let mut outer: Option<String> = None;
    let per_element = translated.map_expr(|expr| match expr {
        Expr::Column(column) if column.as_str() == LAMBDA_ELEMENT_MARKER => Expr::Element,
        Expr::Column(column) => {
            outer.get_or_insert_with(|| column.to_string());
            Expr::Column(column)
        }
        other => other,
    });
    if let Some(column) = outer {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} lambda may read only its parameter '{parameter}', not column '{column}'"
        )));
    }
    let list = translate_inner(list, now_utc)?;
    let evaluated = if filter { Expr::Element.filter(per_element) } else { per_element };
    Ok(Some(list.list().eval(evaluated)))
}

/// `{fmt}` writes a shortest-form exponent with a sign and at least two digits (`1e-05`,
/// `1e+20`); Rust writes `1e-5`, `1e20`.
fn fmt_exponent(text: &str) -> String {
    let Some((mantissa, exponent)) = text.split_once('e') else { return text.to_string() };
    let (sign, digits) = match exponent.strip_prefix('-') {
        Some(digits) => ('-', digits),
        None => ('+', exponent.trim_start_matches('+')),
    };
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// Alternate fixed precision always keeps one point, even when rounding to zero.
fn format_fixed_float(magnitude: f64, precision: usize, alternate: bool) -> String {
    if alternate && precision == 0 && magnitude.is_finite() {
        return format!("{magnitude:.0}.");
    }
    format!("{magnitude:.precision$}")
}

/// Shared fmt general notation: round significant digits before choosing notation.
/// Alternate form retains fractional zeros except on fmt's leading-zero path.
fn format_general_digits(magnitude: f64, precision: usize, alternate: bool) -> Result<String> {
    // Zero general precision means one significant digit, retaining fmt's
    // default fixed-notation boundary instead of using a zero-digit cutoff.
    let scientific_limit = if precision == 0 { 16 } else { precision };
    let trim = |mut text: String| -> String {
        if alternate {
            if !text.contains('.') { text.push_str(".0"); }
            return text;
        }
        if !text.contains('.') {
            return text;
        }
        let length = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(length);
        if text.is_empty() { text.push('0'); }
        text
    };
    let digits = if magnitude.is_finite() && magnitude != 0.0 {
        let mut digits = format!("{:.*e}", precision.saturating_sub(1), magnitude);
        let (mantissa, exponent) = digits.split_once('e').ok_or_else(|| {
            ExpressionError::EvaluationError("Scientific float formatter omitted its exponent".to_string())
        })?;
        let mut exponent_index = mantissa.len();
        let exponent = exponent.parse::<i32>().map_err(|error| ExpressionError::EvaluationError(error.to_string()))?;
        if exponent < -4 || exponent >= i32::try_from(scientific_limit).unwrap_or(i32::MAX) {
            if !alternate {
                let length = mantissa.trim_end_matches('0').trim_end_matches('.').len();
                drop(digits.drain(length..exponent_index));
                exponent_index = length;
            }
            if exponent >= 0 { digits.insert(exponent_index + 1, '+'); }
            if exponent.unsigned_abs() < 10 { digits.insert(exponent_index + 2, '0'); }
            digits
        } else {
            digits.truncate(exponent_index);
            digits.retain(|character| character != '.');
            if exponent < 0 {
                // fmt does not restore significant trailing zeros here.
                let length = digits.trim_end_matches('0').len();
                digits.truncate(length);
                digits.insert_str(0, "0.");
                for _ in 0..exponent.unsigned_abs().saturating_sub(1) { digits.insert(2, '0'); }
                digits
            } else {
                let point = usize::try_from(exponent).unwrap_or(0).saturating_add(1);
                if point < digits.len() {
                    digits.insert(point, '.');
                } else {
                    digits.extend(std::iter::repeat_n('0', point.saturating_sub(digits.len())));
                }
                trim(digits)
            }
        }
    } else if magnitude == 0.0 {
        if alternate {
            let decimals = precision.saturating_sub(1);
            trim(format!("{magnitude:.decimals$}"))
        } else {
            "0".to_string()
        }
    } else if magnitude.is_nan() {
        "nan".to_string()
    } else {
        format!("{magnitude}")
    };
    Ok(digits)
}

fn format_number_field(field: &FormatField, value: &AnyValue<'_>) -> Result<String> {
    let integer = value.dtype().is_integer() || value.dtype() == DataType::Boolean;
    let as_float = value.extract::<f64>().unwrap_or(f64::NAN);
    let integer_value = value
        .extract::<i128>()
        .or_else(|| match value {
            AnyValue::Boolean(flag) => Some(i128::from(*flag)),
            _ => None,
        });
    let negative = if integer { integer_value.is_some_and(|number| number < 0) } else { as_float.is_sign_negative() };
    let magnitude_int = match value {
        AnyValue::UInt128(number) => Some(*number),
        _ => integer_value.map(i128::unsigned_abs),
    };
    let (prefix, mut digits) = match (field.kind, integer, magnitude_int) {
        (kind, false, _) if !as_float.is_finite() => {
            let text = match (as_float.is_nan(), kind == Some('E')) {
                (true, true) => "NAN",
                (true, false) => "nan",
                (false, true) => "INF",
                (false, false) => "inf",
            };
            ("", text.to_string())
        }
        (Some(kind @ ('x' | 'X' | 'o' | 'b')), true, Some(magnitude)) => {
            let text = match kind {
                'x' => format!("{magnitude:x}"),
                'X' => format!("{magnitude:X}"),
                'o' => format!("{magnitude:o}"),
                _ => format!("{magnitude:b}"),
            };
            let prefix = if field.alternate {
                match kind {
                    'x' => "0x",
                    'X' => "0X",
                    // DuckDB omits the octal prefix for zero, unlike hex/binary.
                    'o' if magnitude != 0 => "0",
                    _ => if kind == 'o' { "" } else { "0b" },
                }
            } else {
                ""
            };
            (prefix, text)
        }
        (Some(kind @ ('e' | 'E')), _, _) => {
            // `{fmt}` writes the exponent with a sign and at least two digits: 3.14e+00.
            let precision = field.precision.unwrap_or(6);
            let text = format!("{:.precision$e}", as_float.abs());
            let (mantissa, exponent) = text.split_once('e').unwrap_or((text.as_str(), "0"));
            let exponent: i32 = exponent.parse().unwrap_or(0);
            let sign = if exponent < 0 { '-' } else { '+' };
            let marker = if kind == 'E' { 'E' } else { 'e' };
            ("", format!("{mantissa}{marker}{sign}{:02}", exponent.unsigned_abs()))
        }
        (_, true, Some(magnitude)) if field.precision.is_none() => ("", magnitude.to_string()),
        _ => {
            let magnitude = as_float.abs();
            let text = match (field.precision, field.kind) {
                (Some(precision), None) => format_general_digits(magnitude, precision, field.alternate || precision > 0)?,
                (precision, Some('f')) => format_fixed_float(magnitude, precision.unwrap_or(6), field.alternate),
                (Some(precision), _) => format!("{magnitude:.precision$}"),
                (None, _) => if magnitude.is_nan() { "nan".to_string() } else { fmt_exponent(&format!("{magnitude:?}")) },
            };
            ("", text)
        }
    };
    if field.thousands && !digits.contains(['e', 'E']) {
        let (whole, fraction) = digits.split_once('.').map_or((digits.as_str(), None), |(whole, fraction)| (whole, Some(fraction)));
        let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
        for (index, digit) in whole.chars().enumerate() {
            if index > 0 && (whole.len() - index) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        digits = match fraction {
            Some(fraction) => format!("{grouped}.{fraction}"),
            None => grouped,
        };
    }
    let sign = match (negative, field.sign) {
        (true, _) => "-",
        (false, Some('+')) => "+",
        (false, Some(' ')) => " ",
        _ => "",
    };
    let body_length = sign.len() + prefix.len() + digits.chars().count();
    // With implicit alignment, DuckDB zero-pads finite numbers on the left but
    // treats non-finite names as text and appends the zero fill.
    if field.zero && field.align.is_none() {
        let zeros = "0".repeat(field.width.saturating_sub(body_length));
        if !integer && !as_float.is_finite() {
            return Ok(format!("{sign}{prefix}{digits}{zeros}"));
        }
        return Ok(format!("{sign}{prefix}{zeros}{digits}"));
    }
    let body = format!("{sign}{prefix}{digits}");
    let fill = field.width.saturating_sub(body_length);
    let pad = |count: usize| field.fill.to_string().repeat(count);
    let default_align = if !integer && !as_float.is_finite() { '<' } else { '>' };
    Ok(match field.align.unwrap_or(default_align) {
        '<' => format!("{body}{}", pad(fill)),
        '^' => format!("{}{body}{}", pad(fill / 2), pad(fill - fill / 2)),
        '=' => format!("{sign}{prefix}{}{digits}", pad(fill)),
        _ => format!("{}{body}", pad(fill)),
    })
}

/// Running MIN / MAX in row order, NULLs skipped. Polars' `cum_min` / `cum_max` refuse
/// text, so a String column gets a direct running comparison. `apply` (not `map`) runs it
/// once per window partition, in the partition's sorted order.
fn running_extreme(values: Expr, minimum: bool) -> Expr {
    values.apply(
        move |column| {
            if column.dtype() != &DataType::String {
                let series = column.as_materialized_series();
                let running = if minimum { polars::prelude::cum_min(series, false)? } else { polars::prelude::cum_max(series, false)? };
                return Ok(running.into_column());
            }
            let mut best: Option<&str> = None;
            let values: StringChunked = column
                .str()?
                .iter()
                .map(|value| {
                    if let Some(value) = value {
                        if best.is_none_or(|current| if minimum { value < current } else { value > current }) {
                            best = Some(value);
                        }
                    }
                    value.and(best)
                })
                .collect();
            Ok(values.with_name(column.name().clone()).into_column())
        },
        |_, field| Ok(field.clone()),
    )
}
