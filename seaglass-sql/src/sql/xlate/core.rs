#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "translation recursion is guarded by validate_translation_budget before lowering"
    )
)]
/// SQL `IS DISTINCT FROM`: null equals only null.
fn is_distinct_from(left: Expr, right: Expr) -> Expr {
    let null_states_differ = left.clone().is_null().neq(right.clone().is_null());
    left.neq(right)
        .fill_null(lit(false))
        .or(null_states_differ)
}

/// A row compared with a scalar names the mismatch instead of failing on the tuple.
fn reject_row_scalar_distinct(
    left: &sqlparser::ast::Expr,
    right: &sqlparser::ast::Expr,
) -> Result<()> {
    let width = |expr: &sqlparser::ast::Expr| match expr {
        sqlparser::ast::Expr::Tuple(fields) => fields.len(),
        _ => 1,
    };
    let (left_row, right_row) = (
        matches!(left, sqlparser::ast::Expr::Tuple(_)),
        matches!(right, sqlparser::ast::Expr::Tuple(_)),
    );
    if left_row != right_row {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "row-value IS DISTINCT FROM compares {} values with {} values",
            width(left),
            width(right)
        )));
    }
    Ok(())
}

/// Row `IS DISTINCT FROM`: true when any field is distinct under null-safe equality, so
/// `(1, NULL)` is not distinct from `(1, NULL)` but is distinct from `(1, 2)`.
fn row_is_distinct_from(
    left: &[sqlparser::ast::Expr],
    right: &[sqlparser::ast::Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if left.len() != right.len() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "row-value IS DISTINCT FROM compares {} values with {} values",
            left.len(),
            right.len()
        )));
    }
    let mut same: Option<Expr> = None;
    for (left_field, right_field) in left.iter().zip(right) {
        reject_temporal_numeric_pair(left_field, right_field)?;
        let (left_value, right_value) = typed_operands(left_field, right_field, now_utc)?;
        let equal = is_distinct_from(left_value, right_value).not();
        same = Some(match same {
            None => equal,
            Some(previous) => previous.and(equal),
        });
    }
    Ok(same.map_or_else(|| lit(false), |same| same.not()))
}

/// SQL `POSITION(substring IN string)`: 1-based character position, 0 if absent.
fn translate_position(
    substring: &sqlparser::ast::Expr,
    haystack: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let needle = translate_inner(substring, now_utc)?;
    let haystack = translate_inner(haystack, now_utc)?;
    Ok(expression_position(haystack, needle))
}

fn expression_regex_position(haystack: Expr, pattern: Expr) -> Expr {
    let byte_offset = haystack.clone().str().find(pattern, true);
    position_from_byte_offset(haystack, byte_offset)
}

fn expression_position(haystack: Expr, needle: Expr) -> Expr {
    string_pattern_input(haystack).map_many(
        |columns| {
            let haystack = columns[0].str()?;
            let needle = columns[1].str()?;
            if haystack.len() != needle.len() && haystack.len() != 1 && needle.len() != 1 {
                return Err(PolarsError::ShapeMismatch("Search arguments must have matching lengths or be scalar".into()));
            }
            let positions: UInt32Chunked = polars::prelude::arity::broadcast_binary_elementwise(
                haystack, needle,
                |text: Option<&str>, needle: Option<&str>| {
                    let (Some(text), Some(needle)) = (text, needle) else { return None; };
                    Some(match text.find(needle) {
                        Some(offset) => u32::try_from(text[..offset].chars().count().saturating_add(1)).unwrap_or(u32::MAX),
                        None => 0,
                    })
                },
            );
            Ok(positions.into_column())
        },
        &[needle.cast(DataType::String)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::UInt32)),
    )
    // BIGINT, as DuckDB: a position minus an offset may go below zero.
    .cast(DataType::Int64)
}

/// Convert search byte offsets through a borrowed UTF-8 prefix, without materializing strings.
fn position_from_byte_offset(haystack: Expr, byte_offset: Expr) -> Expr {
    haystack.map_many(
        |columns| {
            let positions: UInt32Chunked = polars::prelude::arity::broadcast_try_binary_elementwise(
                columns[0].str()?, columns[1].u32()?,
                |text, offset| -> PolarsResult<Option<u32>> {
                    let (Some(text), Some(offset)) = (text, offset) else { return Ok(Some(0)); };
                    let offset = usize::try_from(offset).map_err(|_| PolarsError::ComputeError("Search byte offset exceeds platform bounds".into()))?;
                    let prefix = text.get(..offset).ok_or_else(|| PolarsError::ComputeError("Search byte offset is not a valid string boundary".into()))?;
                    Ok(Some(u32::try_from(prefix.chars().count().saturating_add(1)).unwrap_or(u32::MAX)))
                },
            )?;
            Ok(positions.into_column())
        },
        &[byte_offset],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::UInt32)),
    )
    // BIGINT, as DuckDB: a position minus an offset may go below zero.
    .cast(DataType::Int64)
}

/// SQL `IS TRUE`/`IS FALSE`: a null input answers false.
fn boolean_is(expr: Expr, expected: bool) -> Expr {
    expr.eq(lit(expected)).fill_null(lit(false))
}

fn translate_inner(expr: &sqlparser::ast::Expr, now_utc: Option<&DateTimeUtc>) -> Result<Expr> {
    match expr {
        // Simple expressions
        sqlparser::ast::Expr::Identifier(_)
        | sqlparser::ast::Expr::CompoundIdentifier(_)
        | sqlparser::ast::Expr::Value(_)
        | sqlparser::ast::Expr::Nested(_) => translate_simple_expr(expr, now_utc),

        // Binary and unary operations
        sqlparser::ast::Expr::BinaryOp { left, op, right } => match crate::decimal_fold::fold_decimal_literals(expr) {
            Some(folded) => translate_value(&sqlparser::ast::Value::Number(folded, false)),
            None => translate_binary_op(left, op, right, now_utc),
        },
        sqlparser::ast::Expr::UnaryOp { op, expr } => translate_unary_op(op, expr, now_utc),
        sqlparser::ast::Expr::JsonAccess { left, operator, right } => {
            translate_json_access(left, operator, right, now_utc)
        }

        // Comparison expressions
        sqlparser::ast::Expr::IsNull(_)
        | sqlparser::ast::Expr::IsNotNull(_)
        | sqlparser::ast::Expr::Between { .. }
        | sqlparser::ast::Expr::InList { .. }
        | sqlparser::ast::Expr::Like { .. }
        | sqlparser::ast::Expr::ILike { .. }
        | sqlparser::ast::Expr::SimilarTo { .. } => translate_comparison_expr(expr, now_utc),
        // MySQL `s REGEXP p` / `s RLIKE p`: an unanchored regex match like `~`.
        sqlparser::ast::Expr::ArrayIndex { obj, indexes } => translate_list_subscripts(obj, indexes, now_utc),
        sqlparser::ast::Expr::RLike { negated, expr: operand, pattern, .. } => {
            let op = if *negated {
                sqlparser::ast::BinaryOperator::PGRegexNotMatch
            } else {
                sqlparser::ast::BinaryOperator::PGRegexMatch
            };
            translate_binary_op(operand, &op, pattern, now_utc)
        }

        // Parser-special scalar functions
        sqlparser::ast::Expr::Ceil { .. }
        | sqlparser::ast::Expr::Floor { .. }
        | sqlparser::ast::Expr::Substring { .. }
        | sqlparser::ast::Expr::Trim { .. }
        | sqlparser::ast::Expr::Overlay { .. } => translate_special_scalar_expr(expr, now_utc),

        // Complex expressions
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => translate_case(operand, conditions, results, else_result, now_utc),
        sqlparser::ast::Expr::Function(func) => translate_function(func, now_utc),
        sqlparser::ast::Expr::ArrayAgg(array_agg) => {
            translate_array_agg(array_agg, None, now_utc)
        }
        sqlparser::ast::Expr::Array(array) => {
            if array.elem.is_empty() {
                let empty = Series::new_empty(PlSmallStr::EMPTY, &DataType::Null);
                return Ok(lit(ListChunked::from_iter([Some(empty)]).into_series()));
            }
            // `concat_list` concatenates list inputs; a list element must stay one element,
            // so `[[1, 2], [3]]` is a list of lists, not `[1, 2, 3]`.
            let elements = array
                .elem
                .iter()
                .map(|element| translate_inner(element, now_utc).map(nest_list_element))
                .collect::<Result<Vec<_>>>()?;
            polars_lazy::dsl::concat_list(elements).map_err(|error| {
                ExpressionError::EvaluationError(format!("array literal failed: {error}"))
            })
        }
        sqlparser::ast::Expr::TryCast {
            expr,
            data_type,
            format,
        } => {
            if format.is_some() {
                return Err(ExpressionError::UnsupportedOperation(
                    "TRY_CAST ... FORMAT is not supported; use ParseDate with a format"
                        .to_string(),
                ));
            }
            translate_try_cast(expr, data_type, now_utc)
        }
        sqlparser::ast::Expr::Cast {
            expr,
            data_type,
            format,
        } => {
            // `CAST(x AS DATE FORMAT '...')` would otherwise read the text with the
            // default pattern and never look at the one the author wrote.
            if format.is_some() {
                return Err(ExpressionError::UnsupportedOperation(
                    "CAST ... FORMAT is not supported; use the ParseDate transformation with a format"
                        .to_string(),
                ));
            }
            translate_cast(expr, data_type, false, now_utc)
        }
        sqlparser::ast::Expr::TypedString { data_type, value } => {
            translate_typed_string(data_type, value)
        }
        sqlparser::ast::Expr::Extract { field, expr } => {
            translate_extract_expr(field, expr, now_utc)
        }

        // Null-safe equality. A plain `!=` is null when either side is null; the
        // distinct test compares the null states separately.
        sqlparser::ast::Expr::IsDistinctFrom(left, right) => {
            if let (sqlparser::ast::Expr::Tuple(lefts), sqlparser::ast::Expr::Tuple(rights)) =
                (left.as_ref(), right.as_ref())
            {
                return row_is_distinct_from(lefts, rights, now_utc);
            }
            reject_row_scalar_distinct(left, right)?;
            reject_temporal_numeric_pair(left, right)?;
            let (left, right) = typed_operands(left, right, now_utc)?;
            Ok(is_distinct_from(left, right))
        }
        sqlparser::ast::Expr::IsNotDistinctFrom(left, right) => {
            if let (sqlparser::ast::Expr::Tuple(lefts), sqlparser::ast::Expr::Tuple(rights)) =
                (left.as_ref(), right.as_ref())
            {
                return Ok(row_is_distinct_from(lefts, rights, now_utc)?.not());
            }
            reject_row_scalar_distinct(left, right)?;
            reject_temporal_numeric_pair(left, right)?;
            let (left, right) = typed_operands(left, right, now_utc)?;
            Ok(is_distinct_from(left, right).not())
        }

        sqlparser::ast::Expr::Position { expr, r#in } => {
            translate_position(expr, r#in, now_utc)
        }

        // Boolean test expressions. `IS TRUE`/`IS FALSE` answer false for NULL,
        // unlike a plain equality, which would answer NULL.
        sqlparser::ast::Expr::IsUnknown(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_null())
        }
        sqlparser::ast::Expr::IsNotUnknown(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_not_null())
        }
        sqlparser::ast::Expr::IsFalse(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(boolean_is(e, false))
        }
        sqlparser::ast::Expr::IsTrue(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(boolean_is(e, true))
        }
        sqlparser::ast::Expr::IsNotFalse(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(boolean_is(e, false).not())
        }
        sqlparser::ast::Expr::IsNotTrue(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(boolean_is(e, true).not())
        }

        // sqlparser reads `INTERVAL '1 day' + d` as one interval whose amount is
        // `'1 day' + d`; split it back into the interval and the value it shifts.
        sqlparser::ast::Expr::Interval(interval) => match interval.value.as_ref() {
            sqlparser::ast::Expr::BinaryOp { left, op: sqlparser::ast::BinaryOperator::Plus, right } => {
                let mut amount = interval.clone();
                amount.value = left.clone();
                translate_binary_op(right, &sqlparser::ast::BinaryOperator::Plus, &sqlparser::ast::Expr::Interval(amount), now_utc)
            }
            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "{expr} is not a value on its own; add it to or subtract it from a date or timestamp"
            ))),
        },

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported expression type: {expr}"
        ))),
    }
}

fn json_access_call(
    left: &sqlparser::ast::Expr,
    operator: &sqlparser::ast::JsonOperator,
    right: &sqlparser::ast::Expr,
) -> Result<sqlparser::ast::Expr> {
    let function = match operator {
        sqlparser::ast::JsonOperator::Arrow => "JSON_EXTRACT",
        sqlparser::ast::JsonOperator::LongArrow => "JSON_EXTRACT_STRING",
        other => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "JSON operator {other} is not supported"
            )))
        }
    };
    let path = match right {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) => sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::SingleQuotedString(text.clone()),
        ),
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::SingleQuotedString(format!("[{text}]")),
        ),
        other => other.clone(),
    };
    Ok(sqlparser::ast::Expr::Function(sqlparser::ast::Function {
        name: sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new(function)]),
        args: vec![
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(left.clone())),
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(path)),
        ],
        over: None,
        distinct: false,
        special: false,
        order_by: Vec::new(),
        filter: None,
        null_treatment: None,
    }))
}

/// sqlparser parses `value -> 'a' -> 'b'` right-associatively, with the second
/// access under `right`; flatten it into nested JSON_EXTRACT calls.
fn translate_json_chain(
    left: &sqlparser::ast::Expr,
    operator: &sqlparser::ast::JsonOperator,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if let sqlparser::ast::Expr::JsonAccess { left: key, operator: next_operator, right: rest } = right {
        let call = json_access_call(left, operator, key)?;
        return translate_json_chain(&call, next_operator, rest, now_utc);
    }
    let call = json_access_call(left, operator, right)?;
    translate_inner(&call, now_utc)
}

fn translate_json_access(
    left: &sqlparser::ast::Expr,
    operator: &sqlparser::ast::JsonOperator,
    right: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    translate_json_chain(left, operator, right, now_utc)
}

fn translate_extract_expr(
    field: &sqlparser::ast::DateTimeField,
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    use sqlparser::ast::DateTimeField;
    let function = match field {
        DateTimeField::Year => "YEAR",
        DateTimeField::Month => "MONTH",
        DateTimeField::Week | DateTimeField::IsoWeek => "WEEK",
        DateTimeField::Isoyear => "ISOYEAR",
        DateTimeField::Day => "DAY",
        DateTimeField::DayOfWeek => "DAYOFWEEK",
        DateTimeField::Dow => "DOW",
        DateTimeField::Isodow => "ISODOW",
        DateTimeField::DayOfYear | DateTimeField::Doy => "DAYOFYEAR",
        DateTimeField::Hour => "HOUR",
        DateTimeField::Minute => "MINUTE",
        DateTimeField::Second => "SECOND",
        DateTimeField::Millisecond | DateTimeField::Milliseconds => "MILLISECOND",
        DateTimeField::Microsecond | DateTimeField::Microseconds => "MICROSECOND",
        DateTimeField::Quarter => "QUARTER",
        DateTimeField::Epoch => "EPOCH",
        DateTimeField::Century => "CENTURY",
        DateTimeField::Decade => "DECADE",
        DateTimeField::Millennium => "MILLENNIUM",
        _ => {
            return Err(unsupported_feature(UnsupportedFeature {
                function_name: "EXTRACT",
                detail: "this date part is not implemented in the Polars-backed expression translator yet",
            }));
        }
    };
    let value = translate_inner(expr, now_utc)?;
    translate_function_date(function, &[value], now_utc, None)
}

/// Handle simple expression types
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "simple expression translation allocates Polars expressions through external APIs"
    )
)]
fn translate_simple_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => Ok(col(&ident.value)),

        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            // table.column — use full dotted name or just column
            let name = parts
                .iter()
                .map(|p| p.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            Ok(col(&name))
        }

        sqlparser::ast::Expr::Value(val) => translate_value(val),

        sqlparser::ast::Expr::Nested(inner) => translate_inner(inner, now_utc),

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "not a simple expression: {expr}"
        ))),
    }
}

/// Handle comparison expression types
fn translate_comparison_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match expr {
        sqlparser::ast::Expr::IsNull(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_null())
        }

        sqlparser::ast::Expr::IsNotNull(inner) => {
            let e = translate_inner(inner, now_utc)?;
            Ok(e.is_not_null())
        }

        sqlparser::ast::Expr::Between {
            expr,
            negated,
            low,
            high,
        } => {
            reject_temporal_numeric_pair(expr, low)?;
            reject_temporal_numeric_pair(expr, high)?;
            let e = translate_inner(expr, now_utc)?;
            let lo = match typed_string_literal(low, expr, &e) {
                Some(typed) => typed,
                None => translate_inner(low, now_utc)?,
            };
            let hi = match typed_string_literal(high, expr, &e) {
                Some(typed) => typed,
                None => translate_inner(high, now_utc)?,
            };
            let between = e.clone().gt_eq(lo).and(e.lt_eq(hi));
            if *negated {
                Ok(between.not())
            } else {
                Ok(between)
            }
        }

        sqlparser::ast::Expr::InList {
            expr,
            list,
            negated,
        } => match super::expression::row_in_list_comparisons(expr, list, *negated) {
            Some(Ok(rewritten)) => translate_inner(&rewritten, now_utc),
            Some(Err(message)) => Err(ExpressionError::UnsupportedOperation(message)),
            None => translate_in_list(expr, list, *negated, now_utc),
        },

        sqlparser::ast::Expr::Like { .. } | sqlparser::ast::Expr::ILike { .. }
            if super::expression::quantified_like(expr).is_some() =>
        {
            let rewritten = super::expression::quantified_like(expr).ok_or_else(|| {
                ExpressionError::UnsupportedOperation(format!("not a quantified LIKE: {expr}"))
            })?;
            translate_inner(&rewritten, now_utc)
        }

        sqlparser::ast::Expr::Like {
            expr,
            negated,
            pattern,
            escape_char,
        } => translate_like(expr, pattern, *negated, *escape_char, false, now_utc),

        sqlparser::ast::Expr::ILike {
            expr,
            negated,
            pattern,
            escape_char,
        } => translate_like(expr, pattern, *negated, *escape_char, true, now_utc),

        sqlparser::ast::Expr::SimilarTo {
            expr,
            negated,
            pattern,
            escape_char,
        } => translate_similar_to(expr, pattern, *negated, *escape_char, now_utc),

        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "not a comparison expression: {expr}"
        ))),
    }
}

fn translate_like(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    negated: bool,
    escape_char: Option<char>,
    case_insensitive: bool,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let value_expr = translate_inner(expr, now_utc)?;
    let operator = if case_insensitive { "ILIKE" } else { "LIKE" };
    let Some(pattern_text) = literal_string_pattern(pattern, operator, now_utc)? else {
        return Ok(null_pattern_result(value_expr));
    };
    let regex_pattern = like_pattern_to_regex(&pattern_text, escape_char, case_insensitive)?;
    Regex::new(&regex_pattern)
        .map_err(|error| ExpressionError::SyntaxError(format!("Invalid LIKE pattern: {error}")))?;
    let like_expr = string_pattern_input(value_expr).str().contains(lit(regex_pattern), true);
    if negated {
        Ok(like_expr.not())
    } else {
        Ok(like_expr)
    }
}

fn translate_similar_to(
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
    negated: bool,
    escape_char: Option<char>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let value_expr = translate_inner(expr, now_utc)?;
    // The AST says `SimilarTo` for both `SIMILAR TO` and `MATCHES` (the normalizer rewrites
    // the latter), so name the construct, not an operator the caller may not have written.
    let Some(pattern_text) = literal_string_pattern(pattern, "A pattern match", now_utc)? else {
        return Ok(null_pattern_result(value_expr));
    };
    let regex_pattern = similar_to_pattern_to_regex(&pattern_text, escape_char)?;
    Regex::new(&regex_pattern).map_err(|error| {
        ExpressionError::SyntaxError(format!("Invalid regex pattern: {error}"))
    })?;
    let similar_expr = string_pattern_input(value_expr).str().contains(lit(regex_pattern), true);
    if negated {
        Ok(similar_expr.not())
    } else {
        Ok(similar_expr)
    }
}

/// NULL is polymorphic, but other non-string types must still fail at execution.
fn string_pattern_input(value: Expr) -> Expr {
    value.map(
        |column| match column.dtype() {
            DataType::String => Ok(column),
            DataType::Null => column.cast(&DataType::String),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected String type, got: {dtype}").into())),
        },
        |_, field| match field.dtype().clone().materialize_unknown(false)? {
            DataType::String | DataType::Null => Ok(Field::new(field.name().clone(), DataType::String)),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected String type, got: {dtype}").into())),
        },
    )
}

/// A condition for CASE/WHERE/HAVING/QUALIFY. An expression already known to be Boolean
/// is left untouched (so predicate pushdown keeps working); anything else goes through the
/// Boolean cast rules (zero false, nonzero and NaN true, NULL unknown, text refused).
pub(crate) fn condition_expression(ast: &sqlparser::ast::Expr, translated: Expr) -> Expr {
    if is_obviously_boolean(ast) {
        translated
    } else {
        translated.cast(DataType::Boolean)
    }
}

/// Expressions whose SQL type is Boolean by syntax (comparisons, predicates, AND/OR/NOT).
fn is_obviously_boolean(expr: &sqlparser::ast::Expr) -> bool {
    use sqlparser::ast::{BinaryOperator, Expr};
    match expr {
        Expr::Value(sqlparser::ast::Value::Boolean(_)) => true,
        Expr::Nested(inner) => is_obviously_boolean(inner),
        Expr::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Not,
            ..
        } => true,
        Expr::BinaryOp { op, .. } => matches!(
            op,
            BinaryOperator::Eq
                | BinaryOperator::NotEq
                | BinaryOperator::Lt
                | BinaryOperator::LtEq
                | BinaryOperator::Gt
                | BinaryOperator::GtEq
                | BinaryOperator::And
                | BinaryOperator::Or
                | BinaryOperator::Spaceship
                | BinaryOperator::PGRegexMatch
                | BinaryOperator::PGRegexNotMatch
                | BinaryOperator::PGRegexIMatch
                | BinaryOperator::PGRegexNotIMatch
        ),
        Expr::IsNull(_)
        | Expr::IsNotNull(_)
        | Expr::IsTrue(_)
        | Expr::IsNotTrue(_)
        | Expr::IsFalse(_)
        | Expr::IsNotFalse(_)
        | Expr::IsUnknown(_)
        | Expr::IsNotUnknown(_)
        | Expr::IsDistinctFrom(_, _)
        | Expr::IsNotDistinctFrom(_, _)
        | Expr::InList { .. }
        | Expr::InSubquery { .. }
        | Expr::Between { .. }
        | Expr::Like { .. }
        | Expr::ILike { .. }
        | Expr::SimilarTo { .. }
        | Expr::AnyOp { .. }
        | Expr::AllOp { .. }
        | Expr::Exists { .. } => true,
        _ => false,
    }
}

/// `LENGTH`/`LEN`/`CHAR_LENGTH`: characters of text, elements of a list, NULL otherwise
/// refused, as DuckDB (`LENGTH([1,NULL,3])` is 3, and NULL elements still count).
fn length_input(value: Expr) -> Expr {
    value.map(
        |column| match column.dtype() {
            DataType::String => column
                .str()?
                .str_len_chars()
                .into_series()
                .cast(&DataType::Int64)
                .map(|values| values.into_column()),
            DataType::List(_) => {
                let mut lengths = Vec::with_capacity(column.len());
                for row in 0..column.len() {
                    lengths.push(match column.get(row)? {
                        AnyValue::List(values) => Some(values.len() as i64),
                        AnyValue::Null => None,
                        other => {
                            return Err(PolarsError::SchemaMismatch(
                                format!("expected List value, got: {other:?}").into(),
                            ));
                        }
                    });
                }
                Ok(Int64Chunked::from_iter_options(column.name().clone(), lengths.into_iter()).into_column())
            }
            DataType::Null => Ok(Column::full_null(column.name().clone(), column.len(), &DataType::Int64)),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected String or List type, got: {dtype}").into())),
        },
        |_, field| match field.dtype().clone().materialize_unknown(false)? {
            DataType::String | DataType::List(_) | DataType::Null => {
                Ok(Field::new(field.name().clone(), DataType::Int64))
            }
            dtype => Err(PolarsError::SchemaMismatch(format!("expected String or List type, got: {dtype}").into())),
        },
    )
}

/// Preserve list element types while normalizing polymorphic NULL inputs.
fn nullable_list_input(value: Expr) -> Expr {
    value.map(
        |column| match column.dtype() {
            DataType::List(_) => Ok(column),
            DataType::Null => column.cast(&DataType::List(Box::new(DataType::Null))),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected List type, got: {dtype}").into())),
        },
        |_, field| match field.dtype().clone().materialize_unknown(false)? {
            dtype @ DataType::List(_) => Ok(Field::new(field.name().clone(), dtype)),
            DataType::Null => Ok(Field::new(field.name().clone(), DataType::List(Box::new(DataType::Null)))),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected List type, got: {dtype}").into())),
        },
    )
}

/// Share the native Array-to-List cast while accepting a polymorphic NULL source.
fn array_to_list_dtype(dtype: DataType) -> PolarsResult<DataType> {
    match dtype {
        DataType::Array(inner, _) => Ok(DataType::List(inner)),
        DataType::Null => Ok(DataType::List(Box::new(DataType::Null))),
        dtype => Err(PolarsError::SchemaMismatch(format!("expected Array type, got: {dtype}").into())),
    }
}

/// Match native containment's numeric promotion without coercing unrelated types.
fn list_position_element_dtype(list: &DataType, needle: &DataType) -> PolarsResult<DataType> {
    let inner = match list {
        DataType::List(inner) => inner.as_ref(),
        DataType::Null => &DataType::Null,
        dtype => return Err(PolarsError::SchemaMismatch(format!("expected List type, got: {dtype}").into())),
    };
    if inner == needle || *needle == DataType::Null { return Ok(inner.clone()); }
    if *inner == DataType::Null { return Ok(needle.clone()); }
    if inner.is_primitive_numeric() && needle.is_primitive_numeric() {
        return polars_core::utils::get_numeric_upcast_supertype_lossless(inner, needle)
            .map_or_else(|| polars_core::utils::try_get_supertype(inner, needle), Ok);
    }
    if matches!((inner, needle), (DataType::Datetime(_, left), DataType::Datetime(_, right)) if left == right)
        || matches!((inner, needle), (DataType::Duration(_), DataType::Duration(_)))
    {
        return polars_core::utils::try_get_supertype(inner, needle);
    }
    Err(PolarsError::SchemaMismatch(format!("cannot search {list} for {needle}").into()))
}

/// Search borrowed list rows once, without allocating a comparison mask per row.
fn list_position(values: Expr, needle: Expr) -> Expr {
    list_position_impl(values, needle, true)
}

/// DuckDB's `LIST_INDEXOF` shares the NULL-matching lookup.
fn list_indexof(values: Expr, needle: Expr) -> Expr {
    list_position_impl(values, needle, true)
}

fn list_position_impl(values: Expr, needle: Expr, match_missing: bool) -> Expr {
    values.map_many(
        move |columns| {
            let dtype = list_position_element_dtype(columns[0].dtype(), columns[1].dtype())?;
            let lists = columns[0].cast(&DataType::List(Box::new(dtype.clone())))?;
            let lists = lists.list()?;
            let needles = columns[1].cast(&dtype)?;
            let length = if lists.len() == 1 { needles.len() } else { lists.len() };
            if needles.len() != length && needles.len() != 1 {
                return Err(PolarsError::ShapeMismatch("list and search value lengths must match or be scalar".into()));
            }
            if lists.null_count() == lists.len() || (!match_missing && needles.null_count() == needles.len()) {
                return Ok(Column::new_scalar(lists.name().clone(), Scalar::null(DataType::Int64), length));
            }
            let find = |list: Option<&Series>, index: usize| -> PolarsResult<Option<i64>> {
                let needle = needles.get(if needles.len() == 1 { 0 } else { index })?;
                let Some(list) = list.filter(|_| match_missing || !needle.is_null()) else { return Ok(None); };
                list.iter().position(|value| value.eq_missing(&needle, match_missing))
                    .map(|index| i64::try_from(index).ok().and_then(|index| index.checked_add(1))
                        .ok_or_else(|| PolarsError::ComputeError("list position exceeds BIGINT".into())))
                    .transpose()
            };
            let mut output = PrimitiveChunkedBuilder::<Int64Type>::new(lists.name().clone(), length);
            if lists.len() == 1 {
                let list = lists.amortized_iter().next().flatten();
                for index in 0..length { output.append_option(find(list.as_ref().map(|list| list.as_ref()), index)?); }
            } else {
                for (index, list) in lists.amortized_iter().enumerate() {
                    output.append_option(find(list.as_ref().map(|list| list.as_ref()), index)?);
                }
            }
            Ok(output.finish().into_column())
        },
        &[needle],
        |_, fields| {
            let list = fields[0].dtype().clone().materialize_unknown(false)?;
            let needle = fields[1].dtype().clone().materialize_unknown(false)?;
            list_position_element_dtype(&list, &needle)?;
            Ok(Field::new(fields[0].name().clone(), DataType::Int64))
        },
    )
}

/// Apply a typed native kernel to borrowed list rows with scalar broadcasting.
fn map_list_binary<D, F>(values: Expr, needle: Expr, output_dtype: D, operation: F) -> Expr
where
    D: Fn(&DataType, &DataType) -> PolarsResult<DataType> + Copy + Send + Sync + 'static,
    F: Fn(&Series, &Series) -> PolarsResult<Option<Series>> + Copy + Send + Sync + 'static,
{
    use polars_core::utils::arrow::array::ValueSize;
    nullable_list_input(values).map_many(
        move |columns| {
            let lists = columns[0].list()?;
            let needles = &columns[1];
            let length = if lists.len() == 1 { needles.len() } else { lists.len() };
            if needles.len() != length && needles.len() != 1 {
                return Err(PolarsError::ShapeMismatch("list and scalar argument lengths must match or be scalar".into()));
            }
            let dtype = output_dtype(lists.inner_dtype(), needles.dtype())?;
            if lists.null_count() == lists.len() {
                return Ok(Column::new_scalar(lists.name().clone(), Scalar::null(DataType::List(Box::new(dtype))), length));
            }
            // Do not reserve the Cartesian product for a scalar list: matches may remove it all.
            let capacity = lists.get_values_size();
            let mut output = polars_core::chunked_array::builder::get_list_builder(&dtype, capacity, length, lists.name().clone());
            let mut append = |list: Option<&Series>, index: usize| -> PolarsResult<()> {
                let Some(list) = list else { output.append_null(); return Ok(()); };
                let offset = if needles.len() == 1 { 0 } else {
                    i64::try_from(index).map_err(|_| PolarsError::ComputeError("list row exceeds addressable offset".into()))?
                };
                let needle = needles.slice(offset, 1);
                output.append_opt_series(operation(list, needle.as_materialized_series())?.as_ref())
            };
            if lists.len() == 1 {
                let list = lists.amortized_iter().next().flatten();
                for index in 0..length { append(list.as_ref().map(|list| list.as_ref()), index)?; }
            } else {
                for (index, list) in lists.amortized_iter().enumerate() {
                    append(list.as_ref().map(|list| list.as_ref()), index)?;
                }
            }
            Ok(output.finish().into_column())
        },
        &[needle],
        move |_, fields| {
            let list = fields[0].dtype().clone().materialize_unknown(false)?;
            let needle = fields[1].dtype().clone().materialize_unknown(false)?;
            // The native kernel owns coercion policy; validate it even without rows.
            let DataType::List(inner) = &list else {
                return Err(PolarsError::SchemaMismatch(format!("expected List type, got: {list}").into()));
            };
            let dtype = output_dtype(inner, &needle)?;
            drop(operation(&Series::new_empty(PlSmallStr::EMPTY, inner), &Series::new_empty(PlSmallStr::EMPTY, &needle))?);
            Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(dtype))))
        },
    )
}

/// Keep native scalar counting, but pair column needles with their borrowed list rows.
fn sql_list_count(values: Expr, needle: Expr) -> Expr {
    nullable_list_input(values).map_many(
        |columns| {
            let lists = columns[0].list()?;
            let needles = &columns[1];
            if needles.len() == 1 {
                return polars::prelude::list_count_matches(lists, needles.get(0)?).map(IntoColumn::into_column);
            }
            let length = if lists.len() == 1 { needles.len() } else { lists.len() };
            if needles.len() != length {
                return Err(PolarsError::ShapeMismatch("list and count needle lengths must match or be scalar".into()));
            }
            let mut output = Vec::with_capacity(length);
            let mut append = |list: Option<&Series>, index: usize| -> PolarsResult<()> {
                let Some(list) = list else { output.push(None); return Ok(()); };
                let offset = i64::try_from(index).map_err(|_| PolarsError::ComputeError("count needle row exceeds addressable offset".into()))?;
                let needle = needles.slice(offset, 1);
                output.push(Some(list.equal_missing(needle.as_materialized_series())?.sum().unwrap_or(0)));
                Ok(())
            };
            if lists.len() == 1 {
                let list = lists.amortized_iter().next().flatten();
                for index in 0..length { append(list.as_ref().map(|list| list.as_ref()), index)?; }
            } else {
                for (index, list) in lists.amortized_iter().enumerate() {
                    append(list.as_ref().map(|list| list.as_ref()), index)?;
                }
            }
            Ok(IdxCa::from_iter_options(lists.name().clone(), output.into_iter()).into_column())
        },
        &[needle],
        |_, fields| {
            let list = fields[0].dtype().clone().materialize_unknown(false)?;
            let needle = fields[1].dtype().clone().materialize_unknown(false)?;
            let DataType::List(inner) = &list else {
                return Err(PolarsError::SchemaMismatch(format!("expected List type, got: {list}").into()));
            };
            drop(Series::new_empty(PlSmallStr::EMPTY, inner).equal_missing(&Series::new_empty(PlSmallStr::EMPTY, &needle))?);
            Ok(Field::new(fields[0].name().clone(), IDX_DTYPE))
        },
    )
}

/// Split borrowed strings consistently for scalar and per-row delimiters.
fn sql_split(text: Expr, delimiter: Expr) -> Expr {
    use polars_core::utils::arrow::array::ValueSize;
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let delimiter = columns[1].str()?;
            let length = if text.len() == 1 { delimiter.len() } else { text.len() };
            if delimiter.len() != length && delimiter.len() != 1 {
                return Err(PolarsError::ShapeMismatch("SPLIT arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_delimiter = if delimiter.len() == 1 { Some(delimiter.get(0)) } else { None };
            let mut texts = text.iter();
            let mut delimiters = delimiter.iter();
            let mut output = ListStringChunkedBuilder::new(text.name().clone(), length, text.get_values_size());
            for _ in 0..length {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let delimiter = scalar_delimiter.unwrap_or_else(|| delimiters.next().flatten());
                match (text, delimiter) {
                    (Some(text), Some("")) => {
                        if text.is_empty() {
                            output.append_values_iter(std::iter::once(""));
                        } else {
                            output.append_values_iter(text.split("").filter(|part| !part.is_empty()));
                        }
                    }
                    (Some(text), Some(delimiter)) => output.append_values_iter(text.split(delimiter)),
                    // DuckDB splits on nothing when the delimiter is NULL.
                    (Some(text), None) => output.append_values_iter(std::iter::once(text)),
                    _ => output.append_null(),
                }
            }
            Ok(output.finish().into_column())
        },
        &[string_pattern_input(delimiter)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(DataType::String)))),
    )
}

fn sql_regex_split(text: Expr, pattern: Expr) -> Expr {
    use polars_core::utils::arrow::array::ValueSize;
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let pattern = columns[1].str()?;
            let length = if text.len() == 1 { pattern.len() } else { text.len() };
            if pattern.len() != length && pattern.len() != 1 {
                return Err(PolarsError::ShapeMismatch("REGEXP_SPLIT arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_pattern = if pattern.len() == 1 { Some(pattern.get(0)) } else { None };
            let mut texts = text.iter();
            let mut patterns = pattern.iter();
            let mut output = ListStringChunkedBuilder::new(text.name().clone(), length, text.get_values_size());
            for _ in 0..length {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let pattern = scalar_pattern.unwrap_or_else(|| patterns.next().flatten());
                match (text, pattern) {
                    (Some(text), Some("")) => {
                        if text.is_empty() {
                            output.append_values_iter(std::iter::once(""));
                        } else {
                            output.append_values_iter(text.split("").filter(|part| !part.is_empty()));
                        }
                    }
                    (Some(text), Some(pattern)) => {
                        let regex = regex::Regex::new(pattern).map_err(|error| PolarsError::ComputeError(format!("invalid REGEXP_SPLIT pattern: {error}").into()))?;
                        output.append_values_iter(regex.split(text));
                    }
                    // DuckDB splits on nothing when the pattern is NULL.
                    (Some(text), None) => output.append_values_iter(std::iter::once(text)),
                    _ => output.append_null(),
                }
            }
            Ok(output.finish().into_column())
        },
        &[string_pattern_input(pattern)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(DataType::String)))),
    )
}

/// Select a borrowed field without allocating the complete split list. The index is normalized to zero-based.
fn sql_split_part(text: Expr, delimiter: Expr, index: Expr) -> Expr {
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let delimiter = columns[1].str()?;
            let index = columns[2].i64()?;
            let lengths = [text.len(), delimiter.len(), index.len()];
            let length = lengths.into_iter().find(|length| *length != 1).unwrap_or(1);
            if lengths.into_iter().any(|size| size != length && size != 1) {
                return Err(PolarsError::ShapeMismatch("SPLIT_PART arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_delimiter = if delimiter.len() == 1 { Some(delimiter.get(0)) } else { None };
            let scalar_index = if index.len() == 1 { Some(index.get(0)) } else { None };
            let mut texts = text.iter();
            let mut delimiters = delimiter.iter();
            let mut indices = index.iter();
            let mut output: StringChunked = (0..length).map(|_| {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let delimiter = scalar_delimiter.unwrap_or_else(|| delimiters.next().flatten());
                let index = scalar_index.unwrap_or_else(|| indices.next().flatten());
                let (Some(text), Some(delimiter), Some(index)) = (text, delimiter, index) else { return None; };
                if delimiter.is_empty() {
                    let character = match index.cmp(&0) {
                        std::cmp::Ordering::Greater => text.chars().nth(usize::try_from(index - 1).ok()?),
                        std::cmp::Ordering::Less => text.chars().rev().nth(usize::try_from(index.unsigned_abs() - 1).ok()?),
                        std::cmp::Ordering::Equal => None,
                    };
                    return Some(character.map_or_else(String::new, |character| character.to_string()));
                }
                if index > 0 {
                    return text.split(delimiter).nth(usize::try_from(index - 1).ok()?).map(str::to_string);
                }
                if index == 0 {
                    return None;
                }
                let mut parts = text.split(delimiter);
                let position = parts.clone().count().checked_sub(usize::try_from(index.unsigned_abs()).ok()?)?;
                parts.nth(position).map(str::to_string)
            }).collect();
            output.rename(text.name().clone());
            Ok(output.into_column())
        },
        &[string_pattern_input(delimiter), index],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
    )
}

/// Preserve native scalar-pattern extraction, pairing column patterns with borrowed rows.
fn sql_regex_extract_all(text: Expr, pattern: Expr) -> Expr {
    use polars_core::utils::arrow::array::ValueSize;
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let patterns = columns[1].str()?;
            if patterns.len() == 1 {
                return match patterns.get(0) {
                    Some(pattern) => polars::prelude::StringNameSpaceImpl::extract_all(text, pattern).map(IntoColumn::into_column),
                    None => Ok(ListChunked::full_null_with_dtype(text.name().clone(), text.len(), &DataType::String).into_column()),
                };
            }
            let length = if text.len() == 1 { patterns.len() } else { text.len() };
            if patterns.len() != length {
                return Err(PolarsError::ShapeMismatch("regex extraction arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let mut texts = text.iter();
            let mut output = ListStringChunkedBuilder::new(text.name().clone(), length, text.get_values_size());
            polars_utils::regex_cache::with_regex_cache(|cache| {
                for pattern in patterns.iter() {
                    let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                    let (Some(text), Some(pattern)) = (text, pattern) else { output.append_null(); continue; };
                    let regex = cache.compile(pattern)
                        .map_err(|error| PolarsError::ComputeError(format!("invalid extraction regex: {error}").into()))?;
                    output.append_values_iter(regex.find_iter(text).map(|matched| matched.as_str()));
                }
                Ok(output.finish().into_column())
            })
        },
        &[string_pattern_input(pattern)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::List(Box::new(DataType::String)))),
    )
}

/// Count without materializing match lists or expanding a scalar text column.
fn sql_regex_count(text: Expr, pattern: Expr) -> Expr {
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let patterns = columns[1].str()?;
            if patterns.len() == 1 {
                return match patterns.get(0) {
                    Some(pattern) => polars::prelude::StringNameSpaceImpl::count_matches(text, pattern, false)?
                        .into_column().cast(&DataType::Int64),
                    None => Ok(Int64Chunked::full_null(text.name().clone(), text.len()).into_column()),
                };
            }
            let length = if text.len() == 1 { patterns.len() } else { text.len() };
            if patterns.len() != length {
                return Err(PolarsError::ShapeMismatch("regex count arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let mut texts = text.iter();
            let mut counts = polars_utils::regex_cache::with_regex_cache(|cache| {
                patterns.iter().map(|pattern| {
                    let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                    let (Some(text), Some(pattern)) = (text, pattern) else { return Ok(None); };
                    let regex = cache.compile(pattern)
                        .map_err(|error| PolarsError::ComputeError(format!("invalid count regex: {error}").into()))?;
                    i64::try_from(regex.find_iter(text).count()).map(Some)
                        .map_err(|_| PolarsError::ComputeError("regex match count exceeds BIGINT".into()))
                }).collect::<PolarsResult<Int64Chunked>>()
            })?;
            counts.rename(text.name().clone());
            Ok(counts.into_column())
        },
        &[string_pattern_input(pattern)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Int64)),
    )
}

fn sql_regex_replace(text: Expr, pattern: Expr, replacement: Expr) -> Expr {
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let patterns = columns[1].str()?;
            let replacements = columns[2].str()?;
            let lengths = [text.len(), patterns.len(), replacements.len()];
            let length = lengths.into_iter().find(|length| *length != 1).unwrap_or(1);
            if lengths.into_iter().any(|size| size != length && size != 1) {
                return Err(PolarsError::ShapeMismatch("regex replacement arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_replacement = if replacements.len() == 1 { Some(replacements.get(0)) } else { None };
            let converted_scalar_replacement = scalar_replacement.flatten().map(crate::adapters::postgres_replacement);
            let mut texts = text.iter();
            let mut replacements = replacements.iter();
            let mut next_values = || (
                scalar_text.unwrap_or_else(|| texts.next().flatten()),
                scalar_replacement.unwrap_or_else(|| replacements.next().flatten()),
            );
            let mut output = StringChunkedBuilder::new(text.name().clone(), length);
            polars_utils::regex_cache::with_regex_cache(|cache| {
                let mut append = |regex: Option<&Regex>, text: Option<&str>, replacement: Option<&str>| {
                    match (regex, text, replacement) {
                        (Some(regex), Some(text), Some(replacement)) => {
                            let converted;
                            let replacement = if let Some(replacement) = &converted_scalar_replacement {
                                replacement.as_ref()
                            } else {
                                converted = crate::adapters::postgres_replacement(replacement);
                                converted.as_ref()
                            };
                            output.append_value(regex.replace_all(text, replacement).as_ref());
                        }
                        _ => output.append_null(),
                    }
                };
                if patterns.len() == 1 {
                    // Compile once, including on empty/NULL text, preserving invalid-pattern errors.
                    let regex = patterns.get(0).map(|pattern| cache.compile(pattern)).transpose()
                        .map_err(|error| PolarsError::ComputeError(format!("invalid replacement regex: {error}").into()))?;
                    for _ in 0..length {
                        let (text, replacement) = next_values();
                        append(regex, text, replacement);
                    }
                } else {
                    for pattern in patterns.iter() {
                        let (text, replacement) = next_values();
                        let regex = pattern.map(|pattern| cache.compile(pattern)).transpose()
                            .map_err(|error| PolarsError::ComputeError(format!("invalid replacement regex: {error}").into()))?;
                        append(regex, text, replacement);
                    }
                }
                Ok(output.finish().into_column())
            })
        },
        &[pattern.cast(DataType::String), replacement.cast(DataType::String)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
    )
}

enum TranslationMapping {
    Linear(Vec<(char, Option<char>)>),
    Indexed(std::collections::HashMap<char, Option<char>>),
}

impl TranslationMapping {
    fn new(from: &str, to: &str) -> Self {
        let count = from.chars().count();
        let mut targets = to.chars();
        // Small maps avoid hashing; large maps must not scan every key for every text character.
        if count <= 64 {
            let mut mapping = Vec::with_capacity(count);
            for source in from.chars() { mapping.push((source, targets.next())); }
            Self::Linear(mapping)
        } else {
            let mut mapping = std::collections::HashMap::with_capacity(count);
            for source in from.chars() {
                let replacement = targets.next();
                // Consume every target position, but retain the first mapping for duplicate sources.
                mapping.entry(source).or_insert(replacement);
            }
            Self::Indexed(mapping)
        }
    }

    fn translate(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        match self {
            Self::Linear(mapping) => {
                for character in text.chars() {
                    match mapping.iter().find(|(source, _)| *source == character) {
                        Some((_, Some(replacement))) => result.push(*replacement),
                        Some((_, None)) => {},
                        None => result.push(character),
                    }
                }
            }
            Self::Indexed(mapping) => {
                for character in text.chars() {
                    match mapping.get(&character) {
                        Some(Some(replacement)) => result.push(*replacement),
                        Some(None) => {},
                        None => result.push(character),
                    }
                }
            }
        }
        result
    }
}

fn sql_translate(text: Expr, from: Expr, to: Expr) -> Expr {
    string_pattern_input(text).map_many(
        |columns| {
            let text = columns[0].str()?;
            let from = columns[1].str()?;
            let to = columns[2].str()?;
            let lengths = [text.len(), from.len(), to.len()];
            let length = lengths.into_iter().find(|length| *length != 1).unwrap_or(1);
            if lengths.into_iter().any(|size| size != length && size != 1) {
                return Err(PolarsError::ShapeMismatch("TRANSLATE arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_from = if from.len() == 1 { Some(from.get(0)) } else { None };
            let scalar_to = if to.len() == 1 { Some(to.get(0)) } else { None };
            let scalar_mapping = match (scalar_from, scalar_to) {
                (Some(Some(from)), Some(Some(to))) => Some(TranslationMapping::new(from, to)),
                _ => None,
            };
            let mut texts = text.iter();
            let mut sources = from.iter();
            let mut targets = to.iter();
            let mut output: StringChunked = (0..length).map(|_| {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let from = scalar_from.unwrap_or_else(|| sources.next().flatten());
                let to = scalar_to.unwrap_or_else(|| targets.next().flatten());
                let (Some(text), Some(from), Some(to)) = (text, from, to) else { return None; };
                let dynamic_mapping;
                let mapping = match &scalar_mapping {
                    Some(mapping) => mapping,
                    None => { dynamic_mapping = TranslationMapping::new(from, to); &dynamic_mapping },
                };
                Some(mapping.translate(text))
            }).collect();
            output.rename(text.name().clone());
            Ok(output.into_column())
        },
        &[string_pattern_input(from), string_pattern_input(to)],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
    )
}

/// Truncate/pad in characters, reserving the exact UTF-8 byte capacity fallibly.
fn sql_pad(text: Expr, width: Expr, fill: String, left: bool) -> Expr {
    let widest_fill = fill.chars().map(char::len_utf8).max().unwrap_or(1);
    string_pattern_input(text).map_many(
        move |columns| {
            let text = columns[0].str()?;
            let widths = columns[1].as_materialized_series().strict_cast(&DataType::UInt64)?;
            let widths = widths.u64()?;
            let length = if text.len() == 1 { widths.len() } else { text.len() };
            if widths.len() != length && widths.len() != 1 {
                return Err(PolarsError::ShapeMismatch("padding arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_width = if widths.len() == 1 { Some(widths.get(0)) } else { None };
            let mut texts = text.iter();
            let mut widths = widths.iter();
            let mut buffer = String::new();
            let mut output = StringChunkedBuilder::new(text.name().clone(), length);
            for _ in 0..length {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let width = scalar_width.unwrap_or_else(|| widths.next().flatten());
                let (Some(text), Some(width)) = (text, width) else { output.append_null(); continue; };
                let width = usize::try_from(width).map_err(|_| PolarsError::ComputeError("SQL padding width exceeds addressable capacity".into()))?;
                let mut characters = 0;
                let end = text.char_indices().find_map(|(index, _)| {
                    if characters == width { Some(index) } else { characters += 1; None }
                }).unwrap_or(text.len());
                let prefix = &text[..end];
                let padding = width - characters;
                if padding == 0 { output.append_value(prefix); continue; }
                if fill.is_empty() {
                    return Err(PolarsError::ComputeError("Insufficient padding".into()));
                }
                let capacity = padding.checked_mul(widest_fill).and_then(|bytes| bytes.checked_add(prefix.len()))
                    .filter(|bytes| isize::try_from(*bytes).is_ok() && u32::try_from(*bytes).is_ok())
                    .ok_or_else(|| PolarsError::ComputeError("SQL padding result exceeds maximum string capacity".into()))?;
                buffer.clear();
                buffer.try_reserve_exact(capacity)
                    .map_err(|_| PolarsError::ComputeError("cannot allocate SQL padding result".into()))?;
                if !left { buffer.push_str(prefix); }
                buffer.extend(fill.chars().cycle().take(padding));
                if left { buffer.push_str(prefix); }
                output.append_value(&buffer);
            }
            Ok(output.finish().into_column())
        },
        &[width],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
    )
}

/// Reserve once fallibly, then copy whole UTF-8 repetitions by doubling initialized bytes.
fn checked_string_repeat(text: &str, count: usize) -> PolarsResult<String> {
    if text.is_empty() || count == 0 { return Ok(String::new()); }
    let capacity = text.len().checked_mul(count).filter(|bytes| isize::try_from(*bytes).is_ok() && u32::try_from(*bytes).is_ok())
        .ok_or_else(|| PolarsError::ComputeError("SQL string result exceeds maximum capacity".into()))?;
    let mut output = String::new();
    output.try_reserve_exact(capacity)
        .map_err(|_| PolarsError::ComputeError("cannot allocate SQL string result".into()))?;
    output.push_str(text);
    let mut copies = 1;
    while copies < count {
        let additional = copies.min(count - copies);
        // The prefix contains whole copies of text, so this is always a UTF-8 boundary.
        output.extend_from_within(..additional * text.len());
        copies += additional;
    }
    Ok(output)
}

fn substring_index_value<'a>(text: &'a str, delimiter: &str, count: i64, reverse_search: bool) -> &'a str {
    if count == 0 || delimiter.is_empty() { return ""; }
    let Ok(magnitude) = usize::try_from(count.unsigned_abs()) else { return text; };
    if count > 0 {
        return text.match_indices(delimiter).nth(magnitude - 1).map_or(text, |(index, _)| &text[..index]);
    }
    if reverse_search {
        return text.rmatch_indices(delimiter).nth(magnitude - 1)
            .map_or(text, |(index, _)| &text[index + delimiter.len()..]);
    }
    // Multi-character patterns can overlap differently in reverse; retain their forward boundaries.
    let matches = text.match_indices(delimiter).count();
    if magnitude > matches { return text; }
    text.match_indices(delimiter).nth(matches - magnitude).map_or(text, |(index, _)| &text[index + delimiter.len()..])
}

fn sql_substring_index(text: Expr, delimiter: String, count: Expr) -> Expr {
    string_pattern_input(text).map_many(
        move |columns| {
            let text = columns[0].str()?;
            if !columns[1].dtype().is_integer() && columns[1].dtype() != &DataType::Null {
                return Err(PolarsError::SchemaMismatch("SUBSTRING_INDEX count must be an integer or NULL".into()));
            }
            let counts = columns[1].as_materialized_series().strict_cast(&DataType::Int64)?;
            let counts = counts.i64()?;
            let length = if text.len() == 1 { counts.len() } else { text.len() };
            if counts.len() != length && counts.len() != 1 {
                return Err(PolarsError::ShapeMismatch("SUBSTRING_INDEX arguments must have matching lengths or be scalar".into()));
            }
            let scalar_text = if text.len() == 1 { Some(text.get(0)) } else { None };
            let scalar_count = if counts.len() == 1 { Some(counts.get(0)) } else { None };
            let reverse_search = delimiter.chars().nth(1).is_none();
            let mut texts = text.iter();
            let mut counts = counts.iter();
            let mut output: StringChunked = (0..length).map(|_| {
                let text = scalar_text.unwrap_or_else(|| texts.next().flatten());
                let count = scalar_count.unwrap_or_else(|| counts.next().flatten());
                match (text, count) {
                    (Some(text), Some(count)) => Some(substring_index_value(text, &delimiter, count, reverse_search).to_owned()),
                    _ => None,
                }
            }).collect();
            output.rename(text.name().clone());
            Ok(output.into_column())
        },
        &[count],
        |_, fields| {
            let dtype = fields[1].dtype().clone().materialize_unknown(false)?;
            if !dtype.is_integer() && dtype != DataType::Null {
                return Err(PolarsError::SchemaMismatch("SUBSTRING_INDEX count must be an integer or NULL".into()));
            }
            Ok(Field::new(fields[0].name().clone(), DataType::String))
        },
    )
}

/// Run the native set kernel on equal-length single rows, including all-NULL leaves.
fn sql_list_set(values: Expr, other: Expr, set_type: polars::prelude::SetOperation) -> Expr {
    map_list_binary(values, nullable_list_input(other),
        |inner, other| {
            let DataType::List(other) = other else {
                return Err(PolarsError::SchemaMismatch("expected List set operand".into()));
            };
            polars_core::utils::try_get_supertype(inner, other)
        },
        move |list, other| {
            let Some(other) = other.list()?.amortized_iter().next().flatten() else { return Ok(None); };
            let dtype = polars_core::utils::try_get_supertype(list.dtype(), other.as_ref().dtype())?;
            if matches!(dtype, DataType::List(_)) {
                return Err(PolarsError::ComputeError("list set operations do not support nested lists".into()));
            }
            // The kernel lacks Null/Boolean support; 0/1 plus validity is lossless for both.
            let physical = if matches!(dtype, DataType::Null | DataType::Boolean) { DataType::UInt32 } else { dtype.clone() };
            let left = Series::new(PlSmallStr::EMPTY, [list.cast(&physical)?]);
            let right = Series::new(PlSmallStr::EMPTY, [other.as_ref().cast(&physical)?]);
            let output = polars::prelude::list_set_operation(left.list()?, right.list()?, set_type)?;
            let result = output.amortized_iter().next().flatten()
                .map(|row| row.as_ref().cast(&dtype)).transpose();
            result
        })
}

/// Reserve the exact UTF-8 output before any writes; Arrow string views also have a u32 byte limit.
fn checked_list_join<'a>(
    strings: Option<&StringChunked>, separator: Option<&str>, ignore_nulls: bool, buffer: &'a mut String,
) -> PolarsResult<Option<&'a str>> {
    let (Some(strings), Some(separator)) = (strings, separator) else { return Ok(None); };
    let nulls = strings.null_count();
    if !ignore_nulls && nulls != 0 { return Ok(None); }
    let capacity_error = || PolarsError::ComputeError("list join result exceeds maximum string capacity".into());
    let values = strings.len() - nulls;
    let value_bytes = strings.iter().flatten().try_fold(0_usize, |bytes, value| {
        bytes.checked_add(value.len()).ok_or_else(capacity_error)
    })?;
    let separator_bytes = separator.len().checked_mul(values.saturating_sub(1)).ok_or_else(capacity_error)?;
    let capacity = value_bytes.checked_add(separator_bytes)
        .filter(|bytes| isize::try_from(*bytes).is_ok() && u32::try_from(*bytes).is_ok())
        .ok_or_else(capacity_error)?;
    buffer.clear();
    buffer.try_reserve_exact(capacity)
        .map_err(|_| PolarsError::ComputeError("cannot allocate list join result".into()))?;
    for (index, value) in strings.iter().flatten().enumerate() {
        if index != 0 { buffer.push_str(separator); }
        buffer.push_str(value);
    }
    Ok(Some(buffer.as_str()))
}

/// Join through one checked writer for scalar and per-row lists and separators.
fn join_string_lists(values: Expr, separator: Expr, ignore_nulls: bool) -> Expr {
    values.map_many(
        move |columns| {
            let lists = columns[0].list()?;
            let separators = columns[1].str()?;
            let length = if lists.len() == 1 { separators.len() } else { lists.len() };
            if lists.len() != separators.len() && lists.len() != 1 && separators.len() != 1 {
                return Err(PolarsError::ShapeMismatch("list join arguments must have matching lengths or be scalar".into()));
            }
            let scalar_list = if lists.len() == 1 { lists.get_as_series(0) } else { None };
            let scalar_strings = scalar_list.as_ref().map(|series| series.str()).transpose()?;
            if lists.len() == 1 && scalar_strings.as_ref().is_none_or(|strings| !(ignore_nulls || strings.null_count() == 0)) {
                return Ok(Column::full_null(lists.name().clone(), length, &DataType::String));
            }
            let mut buffer = String::new();
            let mut output = StringChunkedBuilder::new(lists.name().clone(), length);
            let mut append = |strings: Option<&StringChunked>, separator: Option<&str>| -> PolarsResult<()> {
                output.append_option(checked_list_join(strings, separator, ignore_nulls, &mut buffer)?);
                Ok(())
            };
            if lists.len() == 1 {
                for separator in separators.iter() { append(scalar_strings, separator)?; }
            } else {
                let scalar_separator = if separators.len() == 1 { Some(separators.get(0)) } else { None };
                let mut separators = separators.iter();
                for list in lists.amortized_iter() {
                    let separator = scalar_separator.unwrap_or_else(|| separators.next().flatten());
                    let strings = list.as_ref().map(|series| series.as_ref().str()).transpose()?;
                    append(strings, separator)?;
                }
            }
            Ok(output.finish().into_column())
        },
        &[separator],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::String)),
    )
}

/// Validate predicate types even on empty input, then apply native Boolean casts.
fn boolean_predicate_input(value: Expr) -> Expr {
    value.map(
        |column| match column.dtype() {
            DataType::Boolean => Ok(column),
            DataType::Null => column.cast(&DataType::Boolean),
            dtype if dtype.is_numeric() => column.cast(&DataType::Boolean),
            dtype => Err(PolarsError::SchemaMismatch(format!("expected Boolean or numeric predicate, got: {dtype}").into())),
        },
        |_, field| {
            let dtype = field.dtype().clone().materialize_unknown(false)?;
            if matches!(dtype, DataType::Boolean | DataType::Null) || dtype.is_numeric() {
                Ok(Field::new(field.name().clone(), DataType::Boolean))
            } else {
                Err(PolarsError::SchemaMismatch(format!("expected Boolean or numeric predicate, got: {dtype}").into()))
            }
        },
    )
}

/// Keep string validation and value dependencies when a NULL pattern produces a NULL Boolean.
fn null_pattern_result(value: Expr) -> Expr {
    string_pattern_input(value).map(
        |column| Ok(Column::full_null(column.name().clone(), column.len(), &DataType::Boolean)),
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "literal extraction constructs typed errors for unsupported pattern variants"
    )
)]
fn literal_string_pattern<'a>(
    pattern: &'a sqlparser::ast::Expr,
    operator: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<std::borrow::Cow<'a, str>>> {
    let mut pattern = pattern;
    while let sqlparser::ast::Expr::Nested(inner) = pattern {
        pattern = inner;
    }
    match pattern {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null) => Ok(None),
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text))
        | sqlparser::ast::Expr::Value(sqlparser::ast::Value::DoubleQuotedString(text)) => {
            Ok(Some(std::borrow::Cow::Borrowed(text.as_str())))
        }
        _ => {
            // Validate modifiers before folding; scalar evaluation alone does not inspect them.
            let translated = translate_inner(pattern, now_utc)?;
            use crate::adapters::{validation_adapter::ValidationEvaluator, AdapterValue};
            let value = if expression_is_constant(pattern) {
                let field = translated.to_field(&Default::default()).map_err(|error| {
                    ExpressionError::EvaluationError(format!("{operator} pattern type inference failed: {error}"))
                })?;
                if !matches!(field.dtype(), DataType::String | DataType::Null) {
                    return Err(ExpressionError::TypeMismatch(format!(
                        "{operator} requires a String or NULL pattern, got {}", field.dtype()
                    )));
                }
                ValidationEvaluator::evaluate(pattern, &std::collections::HashMap::new()).ok()
            } else {
                None
            };
            match value {
                Some(AdapterValue::String(text)) => Ok(Some(std::borrow::Cow::Owned(text))),
                Some(AdapterValue::Null) => Ok(None),
                _ => Err(ExpressionError::UnsupportedOperation(format!(
                    "{operator} requires a constant string or NULL pattern to preserve exact SQL semantics"
                ))),
            }
        }
    }
}

pub(crate) fn like_pattern_to_regex(
    pattern: &str,
    escape_char: Option<char>,
    case_insensitive: bool,
) -> Result<String> {
    debug_assert!(pattern.is_char_boundary(pattern.len()));

    let mut regex_pattern = String::from(if case_insensitive { "(?is)^" } else { "(?s)^" });
    let mut is_escaped = false;

    for ch in pattern.chars() {
        if let Some(escape) = escape_char {
            if is_escaped {
                regex_pattern.push_str(&regex::escape(&ch.to_string()));
                is_escaped = false;
                continue;
            }
            if ch == escape {
                is_escaped = true;
                continue;
            }
        }

        match ch {
            '%' => regex_pattern.push_str(".*"),
            '_' => regex_pattern.push('.'),
            _ => regex_pattern.push_str(&regex::escape(&ch.to_string())),
        }
    }

    if is_escaped {
        return Err(ExpressionError::UnsupportedOperation(
            "LIKE escape character cannot terminate the pattern".to_string(),
        ));
    }

    regex_pattern.push('$');
    Ok(regex_pattern)
}

/// Copy a bracket expression whose opening `[` is already written.
///
/// Inside a class `%` and `_` are plain members, so `[a-z_]` keeps its underscore,
/// and a backslash escapes the next character.
fn copy_bracket_expression(chars: &mut std::str::Chars<'_>, regex_pattern: &mut String) {
    let mut depth = 1_u32;
    let mut at_start = true;
    while let Some(ch) = chars.next() {
        regex_pattern.push(ch);
        match ch {
            '\\' => regex_pattern.extend(chars.next()),
            // A leading caret negates the class; `]` first in a class is a member.
            '^' if at_start => continue,
            ']' if at_start => {}
            '[' => depth = depth.saturating_add(1),
            ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        at_start = false;
        if depth == 0 {
            return;
        }
    }
}

/// Anchored regex for a `SIMILAR TO` pattern (`MATCHES` normalizes to it).
///
/// `%` and `_` are wildcards and the rest is regex syntax. A bracket expression and
/// a backslash escape pass through untouched, so `[A-Za-z0-9_]` still holds an
/// underscore and `\_` is a literal one; an explicit SQL ESCAPE character marks the
/// next character literal.
pub(crate) fn similar_to_pattern_to_regex(
    pattern: &str,
    escape_char: Option<char>,
) -> Result<String> {
    debug_assert!(pattern.is_char_boundary(pattern.len()));

    let mut regex_pattern = String::from("(?s)^(?:");
    debug_assert!(regex_pattern.starts_with("(?s)^(?:"));
    let mut is_escaped = false;
    let mut chars = pattern.chars();

    while let Some(ch) = chars.next() {
        if let Some(escape) = escape_char {
            if is_escaped {
                regex_pattern.push_str(&regex::escape(&ch.to_string()));
                is_escaped = false;
                continue;
            }
            if ch == escape {
                is_escaped = true;
                continue;
            }
        }

        match ch {
            '%' => regex_pattern.push_str(".*"),
            '_' => regex_pattern.push('.'),
            '[' => {
                regex_pattern.push(ch);
                copy_bracket_expression(&mut chars, &mut regex_pattern);
            }
            '\\' => {
                regex_pattern.push(ch);
                regex_pattern.extend(chars.next());
            }
            _ => regex_pattern.push(ch),
        }
    }

    if is_escaped {
        return Err(ExpressionError::UnsupportedOperation(
            "SIMILAR TO escape character cannot terminate the pattern".to_string(),
        ));
    }

    regex_pattern.push_str(")$");
    Ok(regex_pattern)
}

/// `list[i]` and `list[a:b]`, as in DuckDB: indexes count from 1, negative ones from the
/// end (`[-1]` is the last element), and `[0]` or an index past either end is NULL. A
/// slice keeps elements `a` through `b` inclusive, with the same index rules.
fn translate_list_subscripts(
    obj: &sqlparser::ast::Expr,
    indexes: &[sqlparser::ast::Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let mut list = translate_inner(obj, now_utc)?;
    for index in indexes {
        list = match index {
            sqlparser::ast::Expr::JsonAccess { left, operator: sqlparser::ast::JsonOperator::Colon, right } => {
                let length = list.clone().list().len().cast(DataType::Int64);
                // A negative bound counts from the end: -1 is the last position.
                let position = |bound: Expr| {
                    when(bound.clone().lt(lit(0_i64))).then(length.clone() + bound.clone() + lit(1_i64)).otherwise(bound)
                };
                let start = position(translate_inner(left, now_utc)?.cast(DataType::Int64));
                let end = position(translate_inner(right, now_utc)?.cast(DataType::Int64));
                // Positions before 1 clamp to 1; a reversed range is empty.
                let first = when(start.clone().lt(lit(1_i64))).then(lit(1_i64)).otherwise(start);
                let count = when(end.clone().lt(first.clone())).then(lit(0_i64)).otherwise(end - first.clone() + lit(1_i64));
                list.list().slice(first - lit(1_i64), count)
            }
            _ => {
                let position = translate_inner(index, now_utc)?.cast(DataType::Int64);
                let zero_based = when(position.clone().gt(lit(0_i64)))
                    .then(position.clone() - lit(1_i64))
                    .when(position.clone().lt(lit(0_i64)))
                    .then(position)
                    .otherwise(lit(NULL).cast(DataType::Int64));
                list.list().get(zero_based, true)
            }
        };
    }
    Ok(list)
}

/// Wrap a list-typed array-literal element in a one-element list, so `concat_list`
/// appends it whole; other elements pass through.
fn nest_list_element(element: Expr) -> Expr {
    element.map(
        |column| {
            // A bare NULL beside lists is one NULL element, not a NULL row.
            if column.dtype() == &DataType::Null {
                let name = column.name().clone();
                let nulls: ListChunked = (0..column.len())
                    .map(|_| Some(Series::full_null(PlSmallStr::EMPTY, 1, &DataType::Null)))
                    .collect();
                return Ok(nulls.with_name(name).into_column());
            }
            if !matches!(column.dtype(), DataType::List(_) | DataType::Array(..)) {
                return Ok(column);
            }
            let name = column.name().clone();
            let dtype = DataType::List(Box::new(column.dtype().clone()));
            let element_dtype = match column.dtype() {
                DataType::Array(inner, _) => DataType::List(inner.clone()),
                other => other.clone(),
            };
            let lists = if let DataType::Array(inner, _) = column.dtype() {
                column.cast(&DataType::List(inner.clone()))?
            } else {
                column
            };
            // Each row becomes a one-element list holding that row's list (NULL stays NULL).
            let wrapped: ListChunked = lists
                .list()?
                .amortized_iter()
                .map(|row| match row {
                    Some(value) => value.as_ref().clone().implode().map(|one| Some(one.into_series())),
                    // A NULL list is one NULL element of the outer list.
                    None => Ok(Some(Series::full_null(PlSmallStr::EMPTY, 1, &element_dtype))),
                })
                .collect::<PolarsResult<_>>()?;
            Ok(wrapped.with_name(name).into_series().cast(&dtype)?.into_column())
        },
        |_, field| {
            let dtype = field.dtype().clone().materialize_unknown(false)?;
            Ok(match dtype {
                DataType::List(_) | DataType::Array(..) => Field::new(field.name().clone(), DataType::List(Box::new(dtype))),
                other => Field::new(field.name().clone(), other),
            })
        },
    )
}

