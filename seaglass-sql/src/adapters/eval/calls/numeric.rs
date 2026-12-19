// Pure decimal, unsigned math, float spelling, AST helper, and iterative ordering utilities.

/// Find an identifier in a lambda body that is not a lambda parameter.
struct LambdaOuterColumn<'a> {
    parameters: &'a [String],
    found: Option<String>,
}

impl sqlparser::ast::Visitor for LambdaOuterColumn<'_> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
        let column = if let sqlparser::ast::Expr::Identifier(identifier) = expr {
            Some(identifier.value.clone())
        } else if let sqlparser::ast::Expr::CompoundIdentifier(parts) = expr {
            parts.first().map(|identifier| identifier.value.clone())
        } else {
            None
        };
        if let Some(column) = column {
            if !self.parameters.iter().any(|parameter| parameter == &column) {
                self.found = Some(column);
                return std::ops::ControlFlow::Break(());
            }
        }
        std::ops::ControlFlow::Continue(())
    }
}

fn lambda_outer_column(body: &sqlparser::ast::Expr, parameters: &[String]) -> Option<String> {
    let mut scan = LambdaOuterColumn {
        parameters,
        found: None,
    };
    let _flow = sqlparser::ast::Visit::visit(body, &mut scan);
    scan.found
}

fn function_argument<'a>(
    func: &'a sqlparser::ast::Function,
    arg_idx: usize,
    function_name: &str,
) -> Result<&'a sqlparser::ast::Expr> {
    if let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) =
        func.args.get(arg_idx)
    {
        return Ok(expr);
    }
    Err(ExpressionError::SyntaxError(format!(
        "{function_name} requires simple expression arguments"
    )))
}

/// Validated native decimal precision/scale for a direct cast target.
fn decimal_parts(data_type: &sqlparser::ast::DataType) -> Option<(usize, usize)> {
    let info = if let sqlparser::ast::DataType::Decimal(info)
    | sqlparser::ast::DataType::Numeric(info)
    | sqlparser::ast::DataType::Dec(info) = data_type
    {
        info
    } else {
        return None;
    };
    let (precision, scale) = match info {
        sqlparser::ast::ExactNumberInfo::PrecisionAndScale(precision, scale) => (
            usize::try_from(*precision).ok()?,
            usize::try_from(*scale).ok()?,
        ),
        sqlparser::ast::ExactNumberInfo::Precision(precision) => {
            (usize::try_from(*precision).ok()?, 0)
        }
        sqlparser::ast::ExactNumberInfo::None => (18, 3),
    };
    let is_valid = (1..=38).contains(&precision) && scale <= precision;
    debug_assert!(!is_valid || (1..=38).contains(&precision));
    debug_assert!(!is_valid || scale <= precision);
    is_valid.then_some((precision, scale))
}

/// Convert a scalar value to a decimal's unscaled integer at `scale_digits` places.
fn decimal_unscaled(value: AdapterValue, scale_digits: usize) -> Result<Option<i128>> {
    let scale_u32 = u32::try_from(scale_digits)
        .map_err(|_| ExpressionError::EvaluationError("DECIMAL scale is too large".to_string()))?;
    let factor = 10_i128.checked_pow(scale_u32).ok_or_else(|| {
        ExpressionError::EvaluationError("DECIMAL scale is too large".to_string())
    })?;
    let scale_exact = |raw: i128| -> Result<Option<i128>> {
        raw.checked_mul(factor)
            .ok_or_else(|| {
                ExpressionError::EvaluationError("DECIMAL value is out of range".to_string())
            })
            .map(Some)
    };
    if matches!(value, AdapterValue::Null) {
        return Ok(None);
    }
    if let AdapterValue::Integer(num) = value {
        return scale_exact(i128::from(num));
    }
    if let AdapterValue::Unsigned(num) = value {
        return scale_exact(i128::from(num));
    }
    if let AdapterValue::Unsigned128(num) = value {
        let signed = i128::try_from(num).map_err(|_| {
            ExpressionError::EvaluationError("DECIMAL value is out of range".to_string())
        })?;
        return scale_exact(signed);
    }
    if let AdapterValue::Boolean(is_true) = value {
        return scale_exact(i128::from(is_true));
    }
    let parsed_float = if let AdapterValue::Float(num) = value {
        Some(num)
    } else if let AdapterValue::String(text) = value {
        text.trim().parse::<f64>().ok()
    } else {
        return Err(ExpressionError::TypeMismatch(
            "HASH cannot convert this value to DECIMAL".to_string(),
        ));
    };
    let Some(number) = parsed_float else {
        return Ok(None);
    };
    debug_assert!(factor >= 1);
    let scaled = number * factor as f64;
    if !scaled.is_finite() || scaled < i128::MIN as f64 || scaled >= i128::MAX as f64 {
        return Err(ExpressionError::EvaluationError(
            "DECIMAL value is out of range".to_string(),
        ));
    }
    debug_assert!(scaled.is_finite());
    Ok(Some(scaled.round_ties_even() as i128))
}

/// GCD/LCM for unsigned operands, preserving UBIGINT/UHUGEINT width.
fn unsigned_gcd_lcm(
    left: &AdapterValue,
    right: &AdapterValue,
    is_lcm: bool,
) -> Result<AdapterValue> {
    let is_wide = matches!(left, AdapterValue::Unsigned128(_))
        || matches!(right, AdapterValue::Unsigned128(_));
    let read_unsigned = |value: &AdapterValue| -> Result<Option<u128>> {
        if let AdapterValue::Boolean(is_true) = value {
            Ok(Some(u128::from(*is_true)))
        } else {
            adapter_unsigned(value)
        }
    };
    let (Some(left_val), Some(right_val)) = (read_unsigned(left)?, read_unsigned(right)?) else {
        return Ok(AdapterValue::Null);
    };
    let (mut cur_a, mut cur_b) = (left_val, right_val);
    let mut step_count: u32 = 0;
    while cur_b != 0 {
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= 256);
        let rem = cur_a.checked_rem(cur_b).unwrap_or(0);
        cur_a = cur_b;
        cur_b = rem;
    }
    let gcd = cur_a;
    let result = if is_lcm {
        match left_val.checked_div(gcd) {
            None => 0,
            Some(quotient) => quotient.checked_mul(right_val).ok_or_else(|| {
                let bit_width = if is_wide { 128 } else { 64 };
                ExpressionError::EvaluationError(format!(
                    "LCM overflowed the {bit_width}-bit integer range"
                ))
            })?,
        }
    } else {
        gcd
    };
    debug_assert_eq!(cur_b, 0);
    if is_wide {
        Ok(AdapterValue::Unsigned128(result))
    } else {
        u64::try_from(result)
            .map(AdapterValue::Unsigned)
            .map_err(|_| {
                ExpressionError::EvaluationError(
                    "LCM overflowed the 64-bit integer range".to_string(),
                )
            })
    }
}

fn round_unsigned_to_tens(value: u128, power_digits: u32, is_truncate: bool) -> Option<u128> {
    let factor = 10_u128.checked_pow(power_digits)?;
    if is_truncate {
        return value.checked_div(factor)?.checked_mul(factor);
    }
    let half = factor / 2;
    value
        .checked_add(half)?
        .checked_div(factor)?
        .checked_mul(factor)
}

fn native_float_text(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    zmij::Buffer::new().format(value).to_owned()
}

const MAX_ORDER_COMPARE_NODES: usize = 65_536;

fn adapter_scalar_order(left: &AdapterValue, right: &AdapterValue) -> std::cmp::Ordering {
    match (left, right) {
        (AdapterValue::Integer(l), AdapterValue::Integer(r)) => l.cmp(r),
        (AdapterValue::Float(l), AdapterValue::Float(r)) => {
            l.partial_cmp(r).unwrap_or(std::cmp::Ordering::Equal)
        }
        (AdapterValue::Integer(l), AdapterValue::Float(r)) => (*l as f64)
            .partial_cmp(r)
            .unwrap_or(std::cmp::Ordering::Equal),
        (AdapterValue::Float(l), AdapterValue::Integer(r)) => l
            .partial_cmp(&(*r as f64))
            .unwrap_or(std::cmp::Ordering::Equal),
        (AdapterValue::String(l), AdapterValue::String(r)) => l.cmp(r),
        (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => l.cmp(r),
        (AdapterValue::Date(l), AdapterValue::Date(r))
        | (AdapterValue::DateTime(l), AdapterValue::DateTime(r))
        | (AdapterValue::Time(l), AdapterValue::Time(r)) => l.cmp(r),
        _ => std::cmp::Ordering::Equal,
    }
}

/// Iterative lexicographic comparison across nested lists without recursion.
fn adapter_value_order(left: &AdapterValue, right: &AdapterValue) -> std::cmp::Ordering {
    enum CompareTask<'a> {
        Pair(&'a AdapterValue, &'a AdapterValue),
        LenOrder(std::cmp::Ordering),
    }
    let mut stack = Vec::with_capacity(8);
    stack.push(CompareTask::Pair(left, right));
    let mut visited_count: usize = 0;
    while let Some(task) = stack.pop() {
        visited_count = visited_count.saturating_add(1);
        debug_assert!(visited_count <= MAX_ORDER_COMPARE_NODES);
        if visited_count > MAX_ORDER_COMPARE_NODES {
            return std::cmp::Ordering::Equal;
        }
        if let CompareTask::LenOrder(ord) = task {
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
            continue;
        }
        let CompareTask::Pair(l_val, r_val) = task else {
            continue;
        };
        if let (AdapterValue::List(l_items), AdapterValue::List(r_items)) = (l_val, r_val) {
            let len_ord = l_items.len().cmp(&r_items.len());
            let pair_len = l_items.len().min(r_items.len());
            stack.reserve(pair_len.saturating_add(1));
            stack.push(CompareTask::LenOrder(len_ord));
            for idx in (0..pair_len).rev() {
                stack.push(CompareTask::Pair(&l_items[idx], &r_items[idx]));
            }
            continue;
        }
        let ord = adapter_scalar_order(l_val, r_val);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    debug_assert_eq!(stack.len(), 0);
    std::cmp::Ordering::Equal
}
