// Pure JSON path extraction, wildcard array rendering, and iterative JSON operator rewriting.

const MAX_JSON_CHAIN_DEPTH: usize = 256;

fn json_step_dot<'a>(
    after_dot: &'a str,
    values: Vec<serde_json::Value>,
    name: &str,
    is_wildcard: &mut bool,
) -> Result<(Vec<serde_json::Value>, &'a str)> {
    let end_idx = after_dot.find(['.', '[']).unwrap_or(after_dot.len());
    let key = &after_dot[..end_idx];
    if key.is_empty() {
        return Err(ExpressionError::EvaluationError(format!(
            "{name} path has an empty object key; use bracket quotes for an empty key"
        )));
    }
    let mut next_values = Vec::with_capacity(values.len());
    if key == "*" {
        *is_wildcard = true;
        for value in values {
            if let serde_json::Value::Object(object) = value {
                next_values.extend(object.into_values());
            }
        }
    } else {
        for value in values {
            if let serde_json::Value::Object(mut object) = value {
                if let Some(found) = object.remove(key) {
                    next_values.push(found);
                }
            }
        }
    }
    debug_assert!(end_idx <= after_dot.len());
    debug_assert_ne!(key.len(), 0);
    Ok((next_values, &after_dot[end_idx..]))
}

fn json_step_bracket<'a>(
    after_bracket: &'a str,
    full_path: &str,
    values: Vec<serde_json::Value>,
    name: &str,
    is_wildcard: &mut bool,
) -> Result<(Vec<serde_json::Value>, &'a str)> {
    let quoted = after_bracket.trim_start();
    if quoted.starts_with('"') {
        let invalid_key =
            || ExpressionError::EvaluationError(format!("{name} path key is invalid"));
        let mut stream = serde_json::Deserializer::from_str(quoted).into_iter::<String>();
        let key = stream
            .next()
            .ok_or_else(invalid_key)?
            .map_err(|_| invalid_key())?;
        let rest = quoted[stream.byte_offset()..]
            .trim_start()
            .strip_prefix(']')
            .ok_or_else(invalid_key)?;
        let mut next_values = Vec::with_capacity(values.len());
        for value in values {
            if let serde_json::Value::Object(mut object) = value {
                if let Some(found) = object.remove(&key) {
                    next_values.push(found);
                }
            }
        }
        return Ok((next_values, rest));
    }
    let Some(end_idx) = after_bracket.find(']') else {
        return Err(ExpressionError::EvaluationError(format!(
            "{name} path has an unterminated index"
        )));
    };
    let token = after_bracket[..end_idx].trim();
    let mut next_values = Vec::with_capacity(values.len());
    if token == "*" {
        *is_wildcard = true;
        for value in values {
            if let serde_json::Value::Array(array) = value {
                next_values.extend(array);
            }
        }
    } else {
        if token.bytes().any(|byte| !byte.is_ascii_digit()) {
            return Err(ExpressionError::EvaluationError(format!(
                "{name} path '{full_path}': index must contain decimal digits only"
            )));
        }
        let target_idx = token.parse::<usize>().map_err(|_| {
            ExpressionError::EvaluationError(format!(
                "{name} path '{full_path}': index must be a non-negative integer"
            ))
        })?;
        for value in values {
            if let serde_json::Value::Array(mut array) = value {
                if target_idx < array.len() {
                    next_values.push(array.swap_remove(target_idx));
                }
            }
        }
    }
    let rest_start = end_idx.saturating_add(1);
    debug_assert!(rest_start <= after_bracket.len());
    debug_assert_ne!(name.len(), 0);
    Ok((next_values, &after_bracket[rest_start..]))
}

/// Resolve a basic JSON path (`$`, `.key`, `[index]`, `["key"]`) or None when absent.
fn json_path_value(
    text: &str,
    path: &str,
    name: &str,
) -> Result<Option<(serde_json::Value, bool)>> {
    let root = serde_json::from_str::<serde_json::Value>(text).map_err(|error| {
        ExpressionError::EvaluationError(format!("{name} cannot parse JSON: {error}"))
    })?;
    let normalized;
    let effective_path = if path.starts_with('$') {
        path
    } else if path.starts_with('[') {
        normalized = format!("${path}");
        normalized.as_str()
    } else {
        normalized = format!("$.{path}");
        normalized.as_str()
    };
    let mut rest = effective_path.strip_prefix('$').ok_or_else(|| {
        ExpressionError::EvaluationError(format!("{name} path must start with '$'"))
    })?;
    let mut values = vec![root];
    let mut is_wildcard = false;
    let max_steps = effective_path.len().saturating_add(1);
    let mut step_count: usize = 0;
    while !rest.is_empty() {
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= max_steps);
        if let Some(after_dot) = rest.strip_prefix('.') {
            let (next_vals, next_rest) = json_step_dot(after_dot, values, name, &mut is_wildcard)?;
            values = next_vals;
            rest = next_rest;
        } else if let Some(after_bracket) = rest.strip_prefix('[') {
            let (next_vals, next_rest) = json_step_bracket(
                after_bracket,
                effective_path,
                values,
                name,
                &mut is_wildcard,
            )?;
            values = next_vals;
            rest = next_rest;
        } else {
            return Err(ExpressionError::EvaluationError(format!(
                "{name} path is invalid"
            )));
        }
    }
    debug_assert_eq!(rest.len(), 0);
    if is_wildcard {
        Ok(Some((serde_json::Value::Array(values), true)))
    } else {
        Ok(values.into_iter().next().map(|value| (value, false)))
    }
}

/// Native wildcard extraction spells its result array with `, ` separators.
fn json_spaced_array(value: &serde_json::Value) -> Option<String> {
    let serde_json::Value::Array(items) = value else {
        return None;
    };
    let mut output = Vec::with_capacity(items.len().saturating_mul(4).saturating_add(2));
    output.push(b'[');
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            output.extend_from_slice(b", ");
        }
        serde_json::to_writer(&mut output, item).ok()?;
    }
    output.push(b']');
    String::from_utf8(output).ok()
}

fn validation_json_call(
    left: &sqlparser::ast::Expr,
    operator: &sqlparser::ast::JsonOperator,
    right: &sqlparser::ast::Expr,
) -> Result<sqlparser::ast::Expr> {
    let function_name = if matches!(operator, sqlparser::ast::JsonOperator::Arrow) {
        "JSON_EXTRACT"
    } else if matches!(operator, sqlparser::ast::JsonOperator::LongArrow) {
        "JSON_EXTRACT_STRING"
    } else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "JSON operator {operator} is not supported in validation"
        )));
    };
    let path_expr =
        if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = right {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(format!(
                "$[{text}]"
            )))
        } else if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) =
            right
        {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(
                normalize_json_arrow_path(text),
            ))
        } else {
            right.clone()
        };
    debug_assert_ne!(function_name.len(), 0);
    debug_assert!(matches!(
        operator,
        sqlparser::ast::JsonOperator::Arrow | sqlparser::ast::JsonOperator::LongArrow
    ));
    Ok(sqlparser::ast::Expr::Function(sqlparser::ast::Function {
        name: sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new(function_name)]),
        args: vec![
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                left.clone(),
            )),
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(path_expr)),
        ],
        over: None,
        distinct: false,
        special: false,
        order_by: Vec::new(),
        filter: None,
        null_treatment: None,
    }))
}

fn normalize_json_arrow_path(text: &str) -> String {
    if text.starts_with('$') {
        text.to_string()
    } else if text.starts_with('[') {
        format!("${text}")
    } else {
        format!("$.{text}")
    }
}

fn validation_json_chain(
    left: &sqlparser::ast::Expr,
    operator: &sqlparser::ast::JsonOperator,
    right: &sqlparser::ast::Expr,
) -> Result<sqlparser::ast::Expr> {
    let mut current_left = left.clone();
    let mut current_op = operator;
    let mut current_right = right;
    let mut depth_count: usize = 0;
    while let sqlparser::ast::Expr::JsonAccess {
        left: key,
        operator: next_op,
        right: rest,
    } = current_right
    {
        depth_count = depth_count.saturating_add(1);
        debug_assert!(depth_count <= MAX_JSON_CHAIN_DEPTH);
        if depth_count > MAX_JSON_CHAIN_DEPTH {
            return Err(ExpressionError::EvaluationError(
                "JSON access chain exceeds maximum nesting depth".to_string(),
            ));
        }
        current_left = validation_json_call(&current_left, current_op, key)?;
        current_op = next_op;
        current_right = rest;
    }
    debug_assert!(depth_count <= MAX_JSON_CHAIN_DEPTH);
    validation_json_call(&current_left, current_op, current_right)
}
