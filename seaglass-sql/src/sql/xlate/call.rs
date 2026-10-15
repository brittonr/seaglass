/// Translate a SQL function call to a Polars expression.
///
/// Maps standard SQL functions to their Polars equivalents.
/// Custom Seaglass functions (IS_EMAIL, FUZZY_MATCH, etc.) are
/// handled as special cases.

fn translate_function(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let name = func.name.to_string().to_uppercase();
    let args = translate_function_extract_args(func, now_utc)?;

    match name.as_str() {
        // ROUND needs the original AST to read its literal precision.
        "ROUND" => translate_function_round(func, now_utc),
        // DATE_TRUNC and STRFTIME read literal unit/format arguments.
        "DATE_TRUNC" => translate_function_date_trunc(func, now_utc),
        "STRFTIME" => translate_function_strftime(func, now_utc),
        // Try aggregate functions first
        name if translate_function_is_aggregate(name) => {
            translate_function_aggregate(func, name, &args)
        }
        // Try string functions
        name if translate_function_is_string(name) => translate_function_string(name, &args),
        // Try date functions
        name if translate_function_is_date(name) => translate_function_date(name, &args, now_utc),
        // Try math functions
        name if translate_function_is_math(name) => translate_function_math(name, &args),
        // Try conditional functions
        name if translate_function_is_conditional(name) => {
            translate_function_conditional(name, &args)
        }
        _ => translate_unknown_or_registry_only_function(&name),
    }
}

fn translate_unknown_or_registry_only_function(name: &str) -> Result<Expr> {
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
            sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
                ..
            } => Some(translate_inner(e, now_utc)),
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
                Some(Ok(lit(1)))
            }
            _ => None,
        })
        .collect()
}

/// Check if function name is an aggregate function
fn translate_function_is_aggregate(name: &str) -> bool {
    matches!(
        name,
        "COUNT"
            | "SUM"
            | "AVG"
            | "MIN"
            | "MAX"
            | "STDDEV"
            | "STDDEV_POP"
            | "VARIANCE"
            | "VAR_POP"
            | "MEDIAN"
    )
}

/// Handle aggregate function translation
fn translate_function_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    args: &[Expr],
) -> Result<Expr> {
    match name {
        "COUNT" => {
            if func.args.iter().any(|a| {
                matches!(
                    a,
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard)
                )
            }) {
                Ok(len())
            } else {
                require_args(name, args, 1)?;
                if func.distinct {
                    Ok(args[0].clone().n_unique())
                } else {
                    Ok(args[0].clone().count())
                }
            }
        }
        "SUM" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().sum())
        }
        "AVG" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().mean())
        }
        "MIN" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().min())
        }
        "MAX" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().max())
        }
        "STDDEV" | "STDDEV_POP" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().std(1))
        }
        "VARIANCE" | "VAR_POP" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().var(1))
        }
        "MEDIAN" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().median())
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Check if function name is a string function
fn translate_function_is_string(name: &str) -> bool {
    matches!(
        name,
        "UPPER"
            | "LOWER"
            | "LENGTH"
            | "LEN"
            | "CHAR_LENGTH"
            | "TRIM"
            | "LTRIM"
            | "RTRIM"
            | "REPLACE"
            | "SUBSTRING"
            | "SUBSTR"
            | "CONCAT"
    )
}

/// Handle string function translation
fn translate_function_string(name: &str, args: &[Expr]) -> Result<Expr> {
    match name {
        "UPPER" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().to_uppercase())
        }
        "LOWER" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().to_lowercase())
        }
        "LENGTH" | "LEN" | "CHAR_LENGTH" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().len_chars())
        }
        "TRIM" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().strip_chars(lit(" ")))
        }
        "LTRIM" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().strip_chars_start(lit(" ")))
        }
        "RTRIM" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().str().strip_chars_end(lit(" ")))
        }
        "REPLACE" => {
            require_args(name, args, 3)?;
            Ok(args[0]
                .clone()
                .str()
                .replace_all(args[1].clone(), args[2].clone(), false))
        }
        "SUBSTRING" | "SUBSTR" => {
            if args.len() == 2 {
                Ok(args[0]
                    .clone()
                    .str()
                    .slice(args[1].clone() - lit(1_i64), lit(NULL)))
            } else if args.len() == 3 {
                Ok(args[0]
                    .clone()
                    .str()
                    .slice(args[1].clone() - lit(1_i64), args[2].clone()))
            } else {
                Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                })
            }
        }
        "CONCAT" => {
            if args.len() < 2 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            Ok(polars_lazy::dsl::concat_str(args, "", false))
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
            | "SQRT"
            | "POWER"
            | "POW"
            | "LOG"
            | "LN"
            | "LOG10"
            | "LOG2"
    )
}

/// Handle math function translation
fn translate_function_math(name: &str, args: &[Expr]) -> Result<Expr> {
    match name {
        "ABS" => {
            require_args(name, args, 1)?;
            let a = args[0].clone();
            Ok(when(a.clone().lt(lit(0))).then(-a.clone()).otherwise(a))
        }
        "FLOOR" => {
            require_args(name, args, 1)?;
            Ok(floor_via_truncation(args[0].clone()))
        }
        "CEIL" => {
            require_args(name, args, 1)?;
            Ok(ceil_via_truncation(args[0].clone()))
        }
        "SQRT" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().cast(DataType::Float64).sqrt())
        }
        "POWER" | "POW" => {
            require_args(name, args, 2)?;
            Ok(args[0]
                .clone()
                .cast(DataType::Float64)
                .pow(args[1].clone().cast(DataType::Float64)))
        }
        "LOG" | "LN" | "LOG10" | "LOG2" => {
            Err(unsupported_feature(UnsupportedFeature {
                function_name: name,
                detail: "logarithm functions are not wired through the Polars-backed expression translator yet",
            }))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}
