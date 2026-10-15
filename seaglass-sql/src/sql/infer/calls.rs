fn check_function(
    func: &sqlparser::ast::Function,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));

    let raw_name = func.name.to_string();
    debug_assert!(!raw_name.is_empty());

    let name = raw_name.to_uppercase();
    let arg_types = check_function_args(func, schema, depth)?;

    match name.as_str() {
        // String functions → String
        "UPPER" | "LOWER" | "TRIM" | "LTRIM" | "RTRIM" => {
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::String)
        }
        "CONCAT" => {
            // CONCAT accepts mixed types in many SQL dialects — be permissive
            Ok(ExprType::String)
        }
        "SUBSTRING" | "SUBSTR" => {
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::String)
        }
        "REPLACE" => {
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::String)
        }

        // String → Integer
        "LENGTH" | "LEN" | "CHAR_LENGTH" => {
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Integer)
        }

        // Math functions → Numeric
        "ABS" | "FLOOR" | "CEIL" => {
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(first_numeric_type(&arg_types))
        }
        "ROUND" => {
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }
        "SQRT" | "POWER" | "POW" | "LOG" | "LN" | "LOG10" | "LOG2" => {
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }

        // Aggregate functions
        "COUNT" => Ok(ExprType::Integer),
        "SUM" | "AVG" => {
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }
        "MIN" | "MAX" => {
            if arg_types.is_empty() {
                return Ok(ExprType::Unknown);
            }
            Ok(arg_types[0].clone())
        }
        "STDDEV" | "STDDEV_POP" | "VARIANCE" | "VAR_POP" | "MEDIAN" => {
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }

        // Conditional
        "COALESCE" => {
            if arg_types.is_empty() {
                return Ok(ExprType::Null);
            }
            let mut result = arg_types[0].clone();
            for t in &arg_types[1..] {
                result = unify_types(&result, t)?;
            }
            Ok(result)
        }

        // Date functions
        "NOW" | "CURRENT_TIMESTAMP" => Ok(ExprType::DateTime),
        "CURRENT_DATE" => Ok(ExprType::Date),

        // Unknown function: return Unknown to avoid false positives
        _ => Ok(ExprType::Unknown),
    }
}

fn check_function_args(
    func: &sqlparser::ast::Function,
    schema: &Schema,
    depth: u32,
) -> Result<Vec<ExprType>, TypeError> {
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));
    debug_assert!(!func.name.to_string().is_empty());

    let mut types = Vec::with_capacity(func.args.len());
    for arg in &func.args {
        match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                types.push(check_with_depth(e, schema, depth)?);
            }
            sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
                ..
            } => {
                types.push(check_with_depth(e, schema, depth)?);
            }
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
                types.push(ExprType::Unknown);
            }
            _ => {
                types.push(ExprType::Unknown);
            }
        }
    }
    Ok(types)
}

fn check_cast(data_type: &sqlparser::ast::DataType) -> Result<ExprType, TypeError> {
    Ok(sql_dtype_to_expr_type(data_type))
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Check that function arg at `idx` is a string type.
fn check_string_arg(func_name: &str, args: &[ExprType], idx: usize) -> Result<(), TypeError> {
    if let Some(t) = args.get(idx) {
        if *t != ExprType::Unknown && *t != ExprType::Null && *t != ExprType::String {
            return Err(TypeError {
                message: format!("{func_name} expects a String argument, but got {t}"),
                suggestion: suggest_cast(t, "String"),
            });
        }
    }
    Ok(())
}

/// Check that function arg at `idx` is a numeric type.
fn check_numeric_arg(func_name: &str, args: &[ExprType], idx: usize) -> Result<(), TypeError> {
    if let Some(t) = args.get(idx) {
        if *t != ExprType::Unknown && *t != ExprType::Null && !t.is_numeric() {
            return Err(TypeError {
                message: format!("{func_name} expects a numeric argument, but got {t}"),
                suggestion: suggest_cast(t, "numeric"),
            });
        }
    }
    Ok(())
}

/// Unify two types for CASE/COALESCE branches.
fn unify_types(a: &ExprType, b: &ExprType) -> Result<ExprType, TypeError> {
    debug_assert!(a.is_compatible_with(a));
    debug_assert!(b.is_compatible_with(b));

    if *a == ExprType::Unknown || *b == ExprType::Unknown {
        // Return the known one if possible
        return Ok(if *a == ExprType::Unknown {
            b.clone()
        } else {
            a.clone()
        });
    }
    if *a == ExprType::Null {
        return Ok(b.clone());
    }
    if *b == ExprType::Null {
        return Ok(a.clone());
    }
    if a == b {
        return Ok(a.clone());
    }
    if a.is_numeric() && b.is_numeric() {
        return Ok(promote_numeric(a, b));
    }
    if a.is_temporal() && b.is_temporal() {
        return Ok(ExprType::DateTime); // widen to DateTime
    }
    Err(TypeError {
        message: format!("Incompatible types in CASE/COALESCE: {a} vs {b}"),
        suggestion: None,
    })
}

/// Numeric promotion: if either side is Float, result is Float.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "derived enum equality is not const on the pinned toolchain"
    )
)]
fn promote_numeric(a: &ExprType, b: &ExprType) -> ExprType {
    if *a == ExprType::Float || *b == ExprType::Float {
        ExprType::Float
    } else {
        ExprType::Integer
    }
}

/// Return the first numeric type from args, defaulting to Float.
fn first_numeric_type(args: &[ExprType]) -> ExprType {
    args.first()
        .filter(|t| t.is_numeric())
        .cloned()
        .unwrap_or(ExprType::Float)
}

/// Human-readable name for an expression (for error messages).
fn expr_display_name(expr: &sqlparser::ast::Expr) -> std::string::String {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => ident.value.clone(),
        sqlparser::ast::Expr::CompoundIdentifier(parts) => parts
            .iter()
            .map(|p| p.value.as_str())
            .collect::<Vec<_>>()
            .join("."),
        _ => format!("{expr}"),
    }
}

/// Suggest a cast function based on source type and target category.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "cast suggestions allocate owned strings through non-const APIs"
    )
)]
fn suggest_cast(source: &ExprType, target: &str) -> Option<std::string::String> {
    match (source, target) {
        (ExprType::String, "numeric") => {
            Some("Use TO_INT(column) or TO_FLOAT(column) to convert".to_string())
        }
        (ExprType::Integer | ExprType::Float, "String") => {
            Some("Use TO_STRING(column) to convert".to_string())
        }
        (ExprType::Boolean, "numeric") => Some("Use CAST(column AS INT) to convert".to_string()),
        _ => None,
    }
}
