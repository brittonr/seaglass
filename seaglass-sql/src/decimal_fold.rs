//! Exact folding of arithmetic over decimal literals, shared by the Polars
//! translator and the in-memory validation evaluator.

/// An exact decimal: `mantissa / 10^scale`.
#[derive(Clone, Copy)]
struct DecimalLiteral {
    mantissa: i128,
    scale: u32,
    fractional: bool,
}

/// Most fractional digits folded exactly; longer literals stay floats.
const MAX_FOLDED_DECIMAL_SCALE: u32 = 18;

fn decimal_literal(expr: &sqlparser::ast::Expr) -> Option<DecimalLiteral> {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            let (whole, fraction) = text.split_once('.').unwrap_or((text.as_str(), ""));
            if whole.is_empty() && fraction.is_empty()
                || !whole.bytes().chain(fraction.bytes()).all(|byte| byte.is_ascii_digit())
            {
                return None;
            }
            let scale = u32::try_from(fraction.len()).ok().filter(|scale| *scale <= MAX_FOLDED_DECIMAL_SCALE)?;
            let digits = format!("{whole}{fraction}");
            let mantissa = if digits.is_empty() { 0 } else { digits.parse::<i128>().ok()? };
            Some(DecimalLiteral { mantissa, scale, fractional: text.contains('.') })
        }
        sqlparser::ast::Expr::Nested(inner) => decimal_literal(inner),
        sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Minus, expr } => {
            decimal_literal(expr).and_then(|value| Some(DecimalLiteral { mantissa: value.mantissa.checked_neg()?, ..value }))
        }
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            let (left, right) = (decimal_literal(left)?, decimal_literal(right)?);
            let fractional = left.fractional || right.fractional;
            match op {
                sqlparser::ast::BinaryOperator::Plus | sqlparser::ast::BinaryOperator::Minus => {
                    let scale = left.scale.max(right.scale);
                    let lift = |value: DecimalLiteral| value.mantissa.checked_mul(10_i128.checked_pow(scale - value.scale)?);
                    let (left, right) = (lift(left)?, lift(right)?);
                    let mantissa = if *op == sqlparser::ast::BinaryOperator::Plus {
                        left.checked_add(right)?
                    } else {
                        left.checked_sub(right)?
                    };
                    Some(DecimalLiteral { mantissa, scale, fractional })
                }
                sqlparser::ast::BinaryOperator::Multiply => {
                    let scale = left.scale.checked_add(right.scale).filter(|scale| *scale <= MAX_FOLDED_DECIMAL_SCALE)?;
                    Some(DecimalLiteral { mantissa: left.mantissa.checked_mul(right.mantissa)?, scale, fractional })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Fold `+`, `-`, and `*` over decimal literals exactly, as SQL's DECIMAL
/// literals do: `0.06 + 0.01` is `0.07`, not the float `0.06999999999999999`
/// that would exclude rows equal to 0.07. Integer-only arithmetic is left to the
/// translator's checked integer path. Returns the result as literal text.
pub(crate) fn fold_decimal_literals(expr: &sqlparser::ast::Expr) -> Option<String> {
    if !matches!(expr, sqlparser::ast::Expr::BinaryOp { .. }) {
        return None;
    }
    let value = decimal_literal(expr).filter(|value| value.fractional)?;
    Some(decimal_text(value.mantissa, value.scale))
}

/// Exact `ROUND(<decimal literal>, <positive precision>)` using half-away-from-zero, as
/// SQL DECIMAL literals do: `ROUND(1.005, 2)` is `1.01`, not the float `1.0`.
pub(crate) fn fold_round_function(func: &sqlparser::ast::Function) -> Option<String> {
    let value = match func.args.first()? {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr)) => expr,
        _ => return None,
    };
    let precision = match func.args.get(1) {
        None => return None,
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)),
        ))) => text.parse::<u32>().ok()?,
        Some(_) => return None,
    };
    if precision == 0 {
        return None;
    }
    let value = decimal_literal(value)?;
    if value.scale <= precision {
        return None;
    }
    let drop = value.scale - precision;
    let divisor = 10_u128.checked_pow(drop)?;
    let magnitude = value.mantissa.unsigned_abs();
    let mut rounded = magnitude / divisor;
    if (magnitude % divisor).checked_mul(2)? >= divisor {
        rounded = rounded.checked_add(1)?;
    }
    let mantissa = i128::try_from(rounded).ok()?;
    let mantissa = if value.mantissa < 0 { mantissa.checked_neg()? } else { mantissa };
    Some(decimal_text(mantissa, precision))
}

fn decimal_text(mantissa: i128, scale: u32) -> String {
    let magnitude = mantissa.unsigned_abs().to_string();
    let scale = usize::try_from(scale).unwrap_or(0);
    let padded = format!("{magnitude:0>width$}", width = scale + 1);
    let (whole, fraction) = padded.split_at(padded.len() - scale);
    let sign = if mantissa < 0 { "-" } else { "" };
    if fraction.is_empty() { format!("{sign}{whole}.0") } else { format!("{sign}{whole}.{fraction}") }
}
