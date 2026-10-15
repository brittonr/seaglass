trait ValidationComparison {
    fn values_equal(left: &AdapterValue, right: &AdapterValue) -> bool;
    fn value_lt(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_lte(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_gt(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_gte(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
}

impl ValidationComparison for ValidationEvaluator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "comparison uses non-const string and floating-point APIs on the pinned toolchain"
        )
    )]
    fn values_equal(left: &AdapterValue, right: &AdapterValue) -> bool {
        match (left, right) {
            (AdapterValue::Null, AdapterValue::Null) => true,
            (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => l == r,
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => l == r,
            (AdapterValue::Float(l), AdapterValue::Float(r)) => (l - r).abs() < f64::EPSILON,
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => {
                (*l as f64 - r).abs() < f64::EPSILON
            }
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => {
                (l - *r as f64).abs() < f64::EPSILON
            }
            (AdapterValue::String(l), AdapterValue::String(r)) => l == r,
            _ => false,
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "comparison constructs typed errors with non-const allocation on the pinned toolchain"
        )
    )]
    fn value_lt(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        match (left, right) {
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => Ok(l < r),
            (AdapterValue::Float(l), AdapterValue::Float(r)) => Ok(l < r),
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => Ok((*l as f64) < *r),
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => Ok(*l < (*r as f64)),
            (AdapterValue::String(l), AdapterValue::String(r)) => Ok(l < r),
            _ => Err(ExpressionError::TypeMismatch(
                "Cannot compare these types".to_string(),
            )),
        }
    }

    fn value_lte(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(Self::value_lt(left, right)? || Self::values_equal(left, right))
    }

    fn value_gt(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(!Self::value_lte(left, right)?)
    }

    fn value_gte(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(!Self::value_lt(left, right)?)
    }
}
