//! Functions defined as rewrites to other SQL expressions, shared by the Polars
//! translator, the type checker, and the in-memory validation evaluator so they
//! agree on semantics.

use sqlparser::ast::{BinaryOperator, Expr, Function, FunctionArg, FunctionArgExpr, Value};

fn positional_args(func: &Function) -> Option<Vec<Expr>> {
    func.args
        .iter()
        .map(|arg| match arg {
            FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) => Some(expr.clone()),
            _ => None,
        })
        .collect()
}

fn invalid_count(name: &str, expected: &str, actual: usize) -> crate::error::ExpressionError {
    crate::error::ExpressionError::UnsupportedOperation(format!(
        "{name} expects {expected} arguments, got {actual}"
    ))
}

/// Scalar list functions other engines spell differently, mapped to this engine's name.
/// Only names whose results match the other engine (checked against DuckDB) belong here.
/// (`LIST_CONCAT` / `LIST_APPEND` are implemented directly with the same NULL-as-empty
/// rule as `ARRAY_CONCAT` / `ARRAY_APPEND`.)
const SCALAR_ALIASES: [(&str, &str); 11] = [
    ("STRLEN", "OCTET_LENGTH"),
    ("PREFIX", "STARTS_WITH"),
    ("SUFFIX", "ENDS_WITH"),
    ("STRING_TO_ARRAY", "STRING_SPLIT"),
    ("ORD", "UNICODE"),
    ("REGEXP_SPLIT_TO_ARRAY", "REGEX_SPLIT"),
    ("STRING_SPLIT_REGEX", "REGEX_SPLIT"),
    ("UNBIN", "FROM_BINARY"),
    ("GET_CURRENT_TIMESTAMP", "CURRENT_TIMESTAMP"),
    ("TRANSACTION_TIMESTAMP", "CURRENT_TIMESTAMP"),
    ("LIST_PREPEND", "ARRAY_PREPEND"),
];

/// Parse a rewrite template where `{0}`, `{1}` stand for the call's arguments.
fn expand_template(name: &str, func: &Function, arity: usize, template: &str) -> crate::error::Result<Expr> {
    let Some(args) = positional_args(func) else {
        return Err(invalid_count(name, &format!("{arity} positional"), func.args.len()));
    };
    if args.len() != arity {
        return Err(invalid_count(name, &arity.to_string(), args.len()));
    }
    let text = args
        .iter()
        .enumerate()
        .fold(template.to_string(), |text, (index, arg)| text.replace(&format!("{{{index}}}"), &format!("({arg})")));
    sqlparser::parser::Parser::new(&sqlparser::dialect::GenericDialect {})
        .try_with_sql(&text)
        .and_then(|mut parser| parser.parse_expr())
        .map_err(|error| crate::error::ExpressionError::SyntaxError(error.to_string()))
}

/// The expression a rewrite function stands for, or `None` when `func` is not one.
///
/// - `DIV(a, b)` is `a // b`.
/// - `DECODE(x, s1, r1, ..., [default])` (Oracle) returns the result paired with the
///   first search value equal to `x`, where NULL matches NULL, else the default
///   (NULL when omitted).
/// - `CHOOSE(i, v1, v2, ...)` returns the `i`-th value (1-based), NULL out of range.
/// - `RATIO_TO_REPORT(x) OVER (...)` is `x / SUM(x) OVER (...)` as DOUBLE.
/// - `YEARWEEK(d)` is DuckDB's ISO year * 100 + ISO week (`202401` for 2024-01-01).
pub(crate) fn rewrite_function(func: &Function) -> crate::error::Result<Option<Expr>> {
    let name = func.name.to_string().to_uppercase();
    if let Some((_, canonical)) = SCALAR_ALIASES.iter().find(|(alias, _)| *alias == name) {
        let mut renamed = func.clone();
        renamed.name = sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new(*canonical)]);
        return Ok(Some(Expr::Function(renamed)));
    }
    // DuckDB's FILL(x) OVER (...) forward-fills NULLs in window order.
    if name == "FILL" && func.over.is_some() && func.args.len() == 1 {
        let Some(sqlparser::ast::WindowType::WindowSpec(spec)) = &func.over else {
            return Err(crate::error::ExpressionError::UnsupportedOperation(
                "FILL functions must have only one ORDER BY expression".to_string(),
            ));
        };
        if spec.order_by.len() != 1 {
            return Err(crate::error::ExpressionError::UnsupportedOperation(
                "FILL functions must have only one ORDER BY expression".to_string(),
            ));
        }
        let mut fill = func.clone();
        fill.name = sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new("LAST_VALUE")]);
        fill.null_treatment = Some(sqlparser::ast::NullTreatment::IgnoreNulls);
        if let Some(sqlparser::ast::WindowType::WindowSpec(spec)) = fill.over.as_mut() {
            // FILL ignores an explicit frame; LAST_VALUE's default growing frame
            // gives the forward-fill result.
            spec.window_frame = None;
        }
        return Ok(Some(Expr::Function(fill)));
    }
    // DuckDB's BIT_POSITION(needle, haystack) is STRPOS(haystack, needle).
    if name == "BIT_POSITION" && func.over.is_none() {
        return expand_template(&name, func, 2, "STRPOS({1}, {0})").map(Some);
    }
    // DuckDB's REGEXP_FULL_MATCH: the whole text must match.
    if name == "REGEXP_FULL_MATCH" && func.over.is_none() {
        return expand_template(&name, func, 2, "REGEXP_MATCHES({0}, CONCAT('^(?:', {1}, ')$'))").map(Some);
    }
    // REGEXP_MATCHES(text, pattern, flags): `i` is case-insensitive, `c` case-sensitive.
    if matches!(name.as_str(), "REGEXP_MATCHES" | "REGEXP_MATCH" | "REGEXP_LIKE") && func.args.len() == 3 {
        let flags = match func.args.get(2) {
            Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(Value::SingleQuotedString(flags))))) => flags.clone(),
            _ => {
                return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
                    "{name} flags must be a string literal such as 'i'"
                )))
            }
        };
        if let Some(flag) = flags.chars().find(|flag| !matches!(flag, 'i' | 'c')) {
            return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
                "{name} flag '{flag}' is not supported; use 'i' (case-insensitive) or 'c'"
            )));
        }
        let insensitive = flags.rfind('i').is_some_and(|i| flags.rfind('c').is_none_or(|c| i > c));
        let mut two = func.clone();
        two.args.truncate(2);
        let template = if insensitive { "REGEXP_MATCHES({0}, CONCAT('(?i)', {1}))" } else { "REGEXP_MATCHES({0}, {1})" };
        return expand_template(&name, &two, 2, template).map(Some);
    }
    // DuckDB's FLATTEN skips NULL sublists, where ARRAY_FLATTEN keeps a NULL element.
    if name == "FLATTEN" && func.over.is_none() {
        return expand_template(&name, func, 1, "ARRAY_FLATTEN(LIST_DROP_NULLS({0}))").map(Some);
    }
    // DuckDB's list membership tests ignore NULL elements.
    if matches!(name.as_str(), "LIST_HAS_ANY" | "ARRAY_HAS_ANY") && func.over.is_none() {
        return expand_template(&name, func, 2, "ARRAY_LENGTH(LIST_INTERSECT(LIST_DROP_NULLS({0}), LIST_DROP_NULLS({1}))) > 0").map(Some);
    }
    if matches!(name.as_str(), "LIST_HAS_ALL" | "ARRAY_HAS_ALL") && func.over.is_none() {
        return expand_template(&name, func, 2, "ARRAY_LENGTH(LIST_DIFFERENCE(LIST_DROP_NULLS({1}), {0})) = 0").map(Some);
    }
    // DuckDB's ADD / SUBTRACT / MULTIPLY are the arithmetic operators by name.
    if matches!(name.as_str(), "ADD" | "SUBTRACT" | "MULTIPLY") && func.over.is_none() {
        let Some(args) = positional_args(func) else {
            return Err(invalid_count(&name, "2 positional", func.args.len()));
        };
        let [left, right] = <[Expr; 2]>::try_from(args).map_err(|args| invalid_count(&name, "2", args.len()))?;
        let op = match name.as_str() {
            "ADD" => BinaryOperator::Plus,
            "SUBTRACT" => BinaryOperator::Minus,
            _ => BinaryOperator::Multiply,
        };
        return Ok(Some(Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right) }));
    }
    // DuckDB's LIKE_ESCAPE / ILIKE_ESCAPE are LIKE / ILIKE with an explicit escape.
    if matches!(name.as_str(), "LIKE_ESCAPE" | "ILIKE_ESCAPE" | "NOT_LIKE_ESCAPE" | "NOT_ILIKE_ESCAPE") && func.over.is_none() {
        let negated = name.starts_with("NOT_");
        let Some(args) = positional_args(func) else {
            return Err(invalid_count(&name, "3 positional", func.args.len()));
        };
        let [value, pattern, escape] = <[Expr; 3]>::try_from(args).map_err(|args| invalid_count(&name, "3", args.len()))?;
        let escape = match escape {
            Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) => {
                let mut characters = text.chars();
                match (characters.next(), characters.next()) {
                    (None, _) => None,
                    (Some(character), None) => Some(character),
                    _ => {
                        return Err(crate::error::ExpressionError::UnsupportedOperation(
                            "Invalid escape string. Escape string must be empty or one character.".to_string(),
                        ))
                    }
                }
            }
            Expr::Value(sqlparser::ast::Value::Null) => return Ok(Some(Expr::Value(sqlparser::ast::Value::Null))),
            _ => {
                return Err(crate::error::ExpressionError::UnsupportedOperation(
                    "LIKE_ESCAPE/ILIKE_ESCAPE escape must be a literal string".to_string(),
                ))
            }
        };
        let like = if name.contains("ILIKE_ESCAPE") {
            Expr::ILike { negated, expr: Box::new(value), pattern: Box::new(pattern), escape_char: escape }
        } else {
            Expr::Like { negated, expr: Box::new(value), pattern: Box::new(pattern), escape_char: escape }
        };
        return Ok(Some(like));
    }
    // DuckDB's LIST_EXTRACT / LIST_ELEMENT are `list[i]`, with its negative-index rules.
    if matches!(name.as_str(), "LIST_EXTRACT" | "LIST_ELEMENT" | "ARRAY_EXTRACT") && func.over.is_none() {
        let Some(args) = positional_args(func) else {
            return Err(invalid_count(&name, "2 positional", func.args.len()));
        };
        let [list, index] = <[Expr; 2]>::try_from(args).map_err(|args| invalid_count(&name, "2", args.len()))?;
        return Ok(Some(Expr::ArrayIndex { obj: Box::new(Expr::Nested(Box::new(list))), indexes: vec![index] }));
    }
    if name == "RATIO_TO_REPORT" {
        return ratio_to_report(func).map(Some);
    }
    if name == "YEARWEEK" && func.over.is_none() {
        let Some(args) = positional_args(func) else {
            return Err(invalid_count(&name, "1 positional", func.args.len()));
        };
        let [date] = <[Expr; 1]>::try_from(args).map_err(|args| invalid_count(&name, "1", args.len()))?;
        let text = format!("(EXTRACT(isoyear FROM ({date})) * 100 + EXTRACT(week FROM ({date})))");
        let parsed = sqlparser::parser::Parser::new(&sqlparser::dialect::GenericDialect {})
            .try_with_sql(&text)
            .and_then(|mut parser| parser.parse_expr())
            .map_err(|error| crate::error::ExpressionError::SyntaxError(error.to_string()))?;
        return Ok(Some(parsed));
    }
    if !matches!(name.as_str(), "DIV" | "DECODE" | "CHOOSE") || func.over.is_some() {
        return Ok(None);
    }
    let Some(args) = positional_args(func) else {
        return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
            "{name} takes positional arguments only"
        )));
    };
    if name == "DECODE" && args.len() == 1 {
        return Ok(None);
    }
    let case = |operand: Option<Expr>, branches: Vec<(Expr, Expr)>, default: Option<Expr>| {
        let (conditions, results) = branches.into_iter().unzip();
        Expr::Case { operand: operand.map(Box::new), conditions, results, else_result: default.map(Box::new) }
    };
    Ok(Some(match name.as_str() {
        "DIV" => {
            let [left, right] = <[Expr; 2]>::try_from(args).map_err(|args| invalid_count(&name, "2", args.len()))?;
            Expr::BinaryOp { left: Box::new(Expr::Nested(Box::new(left))), op: BinaryOperator::DuckIntegerDivide, right: Box::new(Expr::Nested(Box::new(right))) }
        }
        "DECODE" => {
            if args.len() < 3 {
                return Err(invalid_count(&name, "at least 3", args.len()));
            }
            let subject = Expr::Nested(Box::new(args[0].clone()));
            let pairs = &args[1..];
            let default = (pairs.len() % 2 == 1).then(|| pairs[pairs.len() - 1].clone());
            let branches = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| {
                    let matches = Expr::BinaryOp {
                        left: Box::new(subject.clone()),
                        op: BinaryOperator::Spaceship,
                        right: Box::new(Expr::Nested(Box::new(pair[0].clone()))),
                    };
                    (matches, pair[1].clone())
                })
                .collect();
            case(None, branches, default)
        }
        _ => {
            if args.len() < 2 {
                return Err(invalid_count(&name, "at least 2", args.len()));
            }
            let branches = args[1..]
                .iter()
                .enumerate()
                .map(|(index, value)| (Expr::Value(Value::Number((index + 1).to_string(), false)), value.clone()))
                .collect();
            case(Some(Expr::Nested(Box::new(args[0].clone()))), branches, None)
        }
    }))
}

/// `RATIO_TO_REPORT(x) OVER (PARTITION BY ...)`: each value's share of its partition's
/// total, as DOUBLE (integer `/` would floor). NULL where `x` or the total is NULL.
fn ratio_to_report(func: &Function) -> crate::error::Result<Expr> {
    let Some(over) = func.over.clone() else {
        return Err(crate::error::ExpressionError::UnsupportedOperation(
            "RATIO_TO_REPORT is a window function; add OVER (...), for example OVER () or OVER (PARTITION BY g)".to_string(),
        ));
    };
    let args = positional_args(func).unwrap_or_default();
    let [value] = <[Expr; 1]>::try_from(args).map_err(|args| invalid_count("RATIO_TO_REPORT", "1", args.len()))?;
    let as_double = |expr: Expr| Expr::Cast {
        expr: Box::new(expr),
        data_type: sqlparser::ast::DataType::Double,
        format: None,
    };
    let total = Expr::Function(Function {
        name: sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new("SUM")]),
        args: vec![FunctionArg::Unnamed(FunctionArgExpr::Expr(value.clone()))],
        over: Some(over),
        distinct: false,
        special: false,
        order_by: Vec::new(),
        filter: None,
        null_treatment: None,
    });
    Ok(Expr::BinaryOp { left: Box::new(as_double(value)), op: BinaryOperator::Divide, right: Box::new(as_double(total)) })
}
