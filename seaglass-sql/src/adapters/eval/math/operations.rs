trait ValidationArithmetic {
    fn is_aggregate_function(func_name: &str) -> bool;

    fn numeric_op<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> i64,
        G: Fn(f64, f64) -> f64;

    fn numeric_divide(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue>;

    fn numeric_modulo(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue>;

    fn numeric_op_checked<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> Result<i64>,
        G: Fn(f64, f64) -> Result<f64>;
}

impl ValidationArithmetic for ValidationEvaluator {
    fn is_aggregate_function(func_name: &str) -> bool {
        matches!(
            func_name,
            "SUM"
                | "AVG"
                | "COUNT"
                | "MIN"
                | "MAX"
                | "STDDEV"
                | "VARIANCE"
                | "MEDIAN"
                | "MODE"
                | "PERCENTILE"
                | "QUARTILE"
                | "COUNT_DISTINCT"
                | "COUNT_NULL"
                | "NULL_RATE"
                | "CORR"
                | "COVAR"
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "numeric dispatch invokes non-const trait closures on the pinned toolchain"
        )
    )]
    fn numeric_op<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> i64,
        G: Fn(f64, f64) -> f64,
    {
        debug_assert!(
            matches!(left, AdapterValue::Integer(_) | AdapterValue::Float(_))
                || matches!(right, AdapterValue::Integer(_) | AdapterValue::Float(_)),
            "at least one operand should be numeric"
        );
        debug_assert!(
            !matches!(left, AdapterValue::Float(f) if f.is_nan() || f.is_infinite())
                && !matches!(right, AdapterValue::Float(f) if f.is_nan() || f.is_infinite()),
            "numeric operands should be finite"
        );

        match (left, right) {
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => {
                Ok(AdapterValue::Integer(int_op(l, r)))
            }
            (AdapterValue::Float(l), AdapterValue::Float(r)) => {
                Ok(AdapterValue::Float(float_op(l, r)))
            }
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => {
                Ok(AdapterValue::Float(float_op(l as f64, r)))
            }
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => {
                Ok(AdapterValue::Float(float_op(l, r as f64)))
            }
            _ => Err(ExpressionError::TypeMismatch(
                "Numeric operation requires numeric operands".to_string(),
            )),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked division invokes non-const closure and error APIs on the pinned toolchain"
        )
    )]
    fn numeric_divide(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue> {
        Self::numeric_op_checked(
            left,
            right,
            |l, r| {
                if r == 0 {
                    Err(ExpressionError::EvaluationError(
                        "Division by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    Ok(l / r)
                }
            },
            |l, r| {
                if r == 0.0 {
                    Err(ExpressionError::EvaluationError(
                        "Division by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    Ok(l / r)
                }
            },
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked modulo invokes non-const closure and error APIs on the pinned toolchain"
        )
    )]
    fn numeric_modulo(left: AdapterValue, right: AdapterValue) -> Result<AdapterValue> {
        Self::numeric_op_checked(
            left,
            right,
            |l, r| {
                if r == 0 {
                    Err(ExpressionError::EvaluationError(
                        "Modulo by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    Ok(l % r)
                }
            },
            |l, r| {
                if r == 0.0 {
                    Err(ExpressionError::EvaluationError(
                        "Modulo by zero in validation arithmetic".to_string(),
                    ))
                } else {
                    Ok(l % r)
                }
            },
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "checked numeric dispatch invokes non-const trait closures on the pinned toolchain"
        )
    )]
    fn numeric_op_checked<F, G>(
        left: AdapterValue,
        right: AdapterValue,
        int_op: F,
        float_op: G,
    ) -> Result<AdapterValue>
    where
        F: Fn(i64, i64) -> Result<i64>,
        G: Fn(f64, f64) -> Result<f64>,
    {
        match (left, right) {
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => {
                int_op(l, r).map(AdapterValue::Integer)
            }
            (AdapterValue::Float(l), AdapterValue::Float(r)) => {
                float_op(l, r).map(AdapterValue::Float)
            }
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => {
                float_op(l as f64, r).map(AdapterValue::Float)
            }
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => {
                float_op(l, r as f64).map(AdapterValue::Float)
            }
            _ => Err(ExpressionError::TypeMismatch(
                "Numeric operation requires numeric operands".to_string(),
            )),
        }
    }
}
