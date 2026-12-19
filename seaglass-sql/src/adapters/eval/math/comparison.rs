trait ValidationComparison {
    fn values_equal(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_lt(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_lte(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_gt(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
    fn value_gte(left: &AdapterValue, right: &AdapterValue) -> Result<bool>;
}

fn parse_comparison_date(text: &str) -> Option<chrono::NaiveDate> {
    parse_date_with_auto_layout(text)
}

fn parse_comparison_datetime(text: &str) -> Option<chrono::NaiveDateTime> {
    parse_datetime_with_auto_layout(text).or_else(|| {
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|value| value.naive_local())
    })
}

fn comparison_datetime(value: &AdapterValue) -> Option<chrono::NaiveDateTime> {
    match value {
        AdapterValue::Date(text) => parse_comparison_date(text)
            .and_then(|date| date.and_hms_opt(0, 0, 0)),
        AdapterValue::DateTime(text) => parse_comparison_datetime(text),
        AdapterValue::String(text) => parse_comparison_datetime(text),
        _ => None,
    }
}

fn comparison_time(value: &AdapterValue) -> Option<chrono::NaiveTime> {
    match value {
        AdapterValue::Time(text) => parse_validation_time(text),
        _ => None,
    }
}

fn is_time_comparison(left: &AdapterValue, right: &AdapterValue) -> bool {
    matches!(left, AdapterValue::Time(_)) || matches!(right, AdapterValue::Time(_))
}

fn is_temporal_comparison(left: &AdapterValue, right: &AdapterValue) -> bool {
    matches!(
        left,
        AdapterValue::Date(_) | AdapterValue::DateTime(_)
    ) || matches!(
        right,
        AdapterValue::Date(_) | AdapterValue::DateTime(_)
    )
}

// Match native Polars: exact equality, signed zeros equal, all NaNs equal and last.
const fn float_values_equal(left: f64, right: f64) -> bool {
    if left.is_nan() {
        right.is_nan()
    } else {
        left == right
    }
}

const fn float_value_lt(left: f64, right: f64) -> bool {
    !(left.is_nan() || left >= right)
}

impl ValidationComparison for ValidationEvaluator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "comparison uses non-const string equality, temporal parsing and typed error construction"
        )
    )]
    fn values_equal(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        match (left, right) {
            _ if is_time_comparison(left, right) => {
                match (comparison_time(left), comparison_time(right)) {
                    (Some(left), Some(right)) => Ok(left == right),
                    _ => Err(ExpressionError::TypeMismatch(
                        "Cannot compare these time values".to_string(),
                    )),
                }
            }
            _ if is_temporal_comparison(left, right) => {
                match (comparison_datetime(left), comparison_datetime(right)) {
                    (Some(left), Some(right)) => Ok(left == right),
                    _ => Err(ExpressionError::TypeMismatch(
                        "Cannot compare these date values".to_string(),
                    )),
                }
            }
            (AdapterValue::Null, AdapterValue::Null) => Ok(true),
            (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => Ok(l == r),
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => Ok(l == r),
            (AdapterValue::Unsigned(l), AdapterValue::Unsigned(r)) => Ok(l == r),
            (AdapterValue::Unsigned128(l), AdapterValue::Unsigned128(r)) => Ok(l == r),
            (AdapterValue::Unsigned128(l), AdapterValue::Unsigned(r)) => Ok(*l == u128::from(*r)),
            (AdapterValue::Unsigned(l), AdapterValue::Unsigned128(r)) => Ok(u128::from(*l) == *r),
            (AdapterValue::Unsigned128(l), AdapterValue::Integer(r)) => Ok(*r >= 0 && *l == *r as u128),
            (AdapterValue::Integer(l), AdapterValue::Unsigned128(r)) => Ok(*l >= 0 && *l as u128 == *r),
            (AdapterValue::Unsigned128(l), AdapterValue::Float(r)) => Ok(float_values_equal(*l as f64, *r)),
            (AdapterValue::Float(l), AdapterValue::Unsigned128(r)) => Ok(float_values_equal(*l, *r as f64)),
            (AdapterValue::Unsigned(l), AdapterValue::Integer(r)) => Ok(i128::from(*l) == i128::from(*r)),
            (AdapterValue::Integer(l), AdapterValue::Unsigned(r)) => Ok(i128::from(*l) == i128::from(*r)),
            (AdapterValue::Unsigned(l), AdapterValue::Float(r)) => Ok(float_values_equal(*l as f64, *r)),
            (AdapterValue::Float(l), AdapterValue::Unsigned(r)) => Ok(float_values_equal(*l, *r as f64)),
            (AdapterValue::Float(l), AdapterValue::Float(r)) => Ok(float_values_equal(*l, *r)),
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => {
                Ok(float_values_equal(*l as f64, *r))
            }
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => {
                Ok(float_values_equal(*l, *r as f64))
            }
            (AdapterValue::String(l), AdapterValue::String(r)) => Ok(l == r),
            (AdapterValue::List(l), AdapterValue::List(r)) => {
                if l.len() != r.len() {
                    return Ok(false);
                }
                for (left, right) in l.iter().zip(r.iter()) {
                    if !Self::values_equal(left, right)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (AdapterValue::List(_), _) | (_, AdapterValue::List(_)) => Err(
                ExpressionError::TypeMismatch("Cannot compare list and non-list values".to_string()),
            ),
            // Native SQL refuses to compare numbers with text instead of answering false.
            (
                AdapterValue::Integer(_)
                | AdapterValue::Unsigned(_)
                | AdapterValue::Unsigned128(_)
                | AdapterValue::Float(_),
                AdapterValue::String(_),
            )
            | (
                AdapterValue::String(_),
                AdapterValue::Integer(_)
                | AdapterValue::Unsigned(_)
                | AdapterValue::Unsigned128(_)
                | AdapterValue::Float(_),
            ) => Err(ExpressionError::TypeMismatch(
                "Cannot compare these types".to_string(),
            )),
            // Native casts Boolean to 0/1 when it meets a number.
            (AdapterValue::Boolean(flag), number @ (AdapterValue::Integer(_) | AdapterValue::Float(_)))
            | (number @ (AdapterValue::Integer(_) | AdapterValue::Float(_)), AdapterValue::Boolean(flag)) => {
                Self::values_equal(&AdapterValue::Integer(i64::from(*flag)), number)
            }
            (AdapterValue::Boolean(flag), AdapterValue::String(text))
            | (AdapterValue::String(text), AdapterValue::Boolean(flag)) => Ok(flag.to_string() == *text),
            _ => Ok(false),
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
            _ if is_time_comparison(left, right) => {
                match (comparison_time(left), comparison_time(right)) {
                    (Some(left), Some(right)) => Ok(left < right),
                    _ => Err(ExpressionError::TypeMismatch(
                        "Cannot compare these time values".to_string(),
                    )),
                }
            }
            _ if is_temporal_comparison(left, right) => {
                match (comparison_datetime(left), comparison_datetime(right)) {
                    (Some(left), Some(right)) => Ok(left < right),
                    _ => Err(ExpressionError::TypeMismatch(
                        "Cannot compare these date values".to_string(),
                    )),
                }
            }
            (AdapterValue::Integer(l), AdapterValue::Integer(r)) => Ok(l < r),
            (AdapterValue::Unsigned(l), AdapterValue::Unsigned(r)) => Ok(l < r),
            (AdapterValue::Unsigned128(l), AdapterValue::Unsigned128(r)) => Ok(l < r),
            (AdapterValue::Unsigned128(l), AdapterValue::Unsigned(r)) => Ok(*l < u128::from(*r)),
            (AdapterValue::Unsigned(l), AdapterValue::Unsigned128(r)) => Ok(u128::from(*l) < *r),
            (AdapterValue::Unsigned128(l), AdapterValue::Integer(r)) => Ok(*r < 0 || *l < *r as u128),
            (AdapterValue::Integer(l), AdapterValue::Unsigned128(r)) => Ok(*l >= 0 && (*l as u128) < *r),
            (AdapterValue::Unsigned128(l), AdapterValue::Float(r)) => Ok(float_value_lt(*l as f64, *r)),
            (AdapterValue::Float(l), AdapterValue::Unsigned128(r)) => Ok(float_value_lt(*l, *r as f64)),
            (AdapterValue::Unsigned(l), AdapterValue::Integer(r)) => Ok(i128::from(*l) < i128::from(*r)),
            (AdapterValue::Integer(l), AdapterValue::Unsigned(r)) => Ok(i128::from(*l) < i128::from(*r)),
            (AdapterValue::Unsigned(l), AdapterValue::Float(r)) => Ok(float_value_lt(*l as f64, *r)),
            (AdapterValue::Float(l), AdapterValue::Unsigned(r)) => Ok(float_value_lt(*l, *r as f64)),
            (AdapterValue::Float(l), AdapterValue::Float(r)) => Ok(float_value_lt(*l, *r)),
            (AdapterValue::Integer(l), AdapterValue::Float(r)) => Ok(float_value_lt(*l as f64, *r)),
            (AdapterValue::Float(l), AdapterValue::Integer(r)) => Ok(float_value_lt(*l, *r as f64)),
            (AdapterValue::String(l), AdapterValue::String(r)) => Ok(l < r),
            (AdapterValue::Boolean(l), AdapterValue::Boolean(r)) => Ok(l < r),
            // Native casts Boolean to 0/1 beside numbers and to `true`/`false` beside text.
            (AdapterValue::Boolean(flag), number @ (AdapterValue::Integer(_) | AdapterValue::Float(_))) => {
                Self::value_lt(&AdapterValue::Integer(i64::from(*flag)), number)
            }
            (number @ (AdapterValue::Integer(_) | AdapterValue::Float(_)), AdapterValue::Boolean(flag)) => {
                Self::value_lt(number, &AdapterValue::Integer(i64::from(*flag)))
            }
            (AdapterValue::Boolean(flag), AdapterValue::String(text)) => Ok(flag.to_string().as_str() < text.as_str()),
            (AdapterValue::String(text), AdapterValue::Boolean(flag)) => Ok(text.as_str() < flag.to_string().as_str()),
            _ => Err(ExpressionError::TypeMismatch(
                "Cannot compare these types".to_string(),
            )),
        }
    }

    fn value_lte(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(Self::value_lt(left, right)? || Self::values_equal(left, right)?)
    }

    fn value_gt(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(!Self::value_lte(left, right)?)
    }

    fn value_gte(left: &AdapterValue, right: &AdapterValue) -> Result<bool> {
        Ok(!Self::value_lt(left, right)?)
    }
}
