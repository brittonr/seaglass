// Pure PRINTF value formatting, row evaluation, and SQL expression translation helpers.

fn printf_sign_prefix(spec: &PrintfSpec, is_negative: bool) -> &'static str {
    if is_negative {
        "-"
    } else if spec.is_plus_sign {
        "+"
    } else if spec.is_space_sign {
        " "
    } else {
        ""
    }
}

fn printf_radix_prefix(conversion: char, is_alternate: bool, bits: u128) -> &'static str {
    if !is_alternate || bits == 0 {
        return "";
    }
    match conversion {
        'x' => "0x",
        'X' => "0X",
        'o' => "0",
        'b' => "0b",
        _ => "",
    }
}

fn printf_format_integer(
    spec: &PrintfSpec,
    value: &AnyValue<'_>,
) -> Result<(&'static str, String)> {
    let unsigned = match value {
        AnyValue::UInt64(num) => Some(u128::from(*num)),
        AnyValue::UInt128(num) => Some(*num),
        _ => None,
    };
    let number = value
        .extract::<i128>()
        .or_else(|| unsigned.map(|num| num as i128))
        .or_else(|| match value {
            AnyValue::Boolean(is_true) => Some(i128::from(*is_true)),
            _ => None,
        })
        .ok_or_else(|| {
            ExpressionError::UnsupportedOperation(
                "PRINTF cannot read this integer value".to_string(),
            )
        })?;
    let bits = unsigned.unwrap_or_else(|| {
        if matches!(value, AnyValue::Int128(_)) {
            number as u128
        } else {
            (number as u128) & u128::from(u64::MAX)
        }
    });
    let radix_prefix = printf_radix_prefix(spec.conversion, spec.is_alternate, bits);
    let pair = match spec.conversion {
        'u' | 'n' => (printf_sign_prefix(spec, false), bits.to_string()),
        'x' => (radix_prefix, format!("{bits:x}")),
        'X' => (radix_prefix, format!("{bits:X}")),
        'o' => (radix_prefix, format!("{bits:o}")),
        'b' => (radix_prefix, format!("{bits:b}")),
        _ => unsigned.map_or_else(
            || {
                (
                    printf_sign_prefix(spec, number < 0),
                    number.unsigned_abs().to_string(),
                )
            },
            |num| (printf_sign_prefix(spec, false), num.to_string()),
        ),
    };
    debug_assert_ne!(pair.1.len(), 0);
    Ok(pair)
}

fn format_printf_scientific(magnitude: f64, precision_digits: usize) -> String {
    let rust_sci = format!("{magnitude:.precision_digits$e}");
    let Some((mantissa, exp_str)) = rust_sci.split_once('e') else {
        return rust_sci;
    };
    let exp_val: i32 = exp_str.parse().unwrap_or(0);
    let exp_sign = if exp_val < 0 { '-' } else { '+' };
    format!("{mantissa}e{exp_sign}{:02}", exp_val.unsigned_abs())
}

fn printf_format_float(spec: &PrintfSpec, value: &AnyValue<'_>) -> Result<(&'static str, String)> {
    let number = value.extract::<f64>().unwrap_or(f64::NAN);
    let sign = printf_sign_prefix(spec, number.is_sign_negative());
    if spec.conversion == 'g' {
        let precision_digits = spec.precision_digits.unwrap_or(6).max(1);
        let digits = format_general_digits(number.abs(), precision_digits, spec.is_alternate)?;
        return Ok((sign, digits));
    }
    let precision_digits = spec.precision_digits.unwrap_or(6);
    let magnitude = number.abs();
    let digits = if number.is_nan() {
        "nan".to_string()
    } else if spec.conversion == 'f' {
        format_fixed_float(magnitude, precision_digits, spec.is_alternate)
    } else {
        format_printf_scientific(magnitude, precision_digits)
    };
    debug_assert_ne!(digits.len(), 0);
    Ok((sign, digits))
}

fn printf_validate_value_type(spec: &PrintfSpec, value: &AnyValue<'_>) -> Result<()> {
    let is_boolean = value.dtype() == DataType::Boolean;
    let is_temporal = matches!(
        value.dtype(),
        DataType::Date | DataType::Datetime(_, _) | DataType::Time
    );
    let is_allowed = match spec.conversion {
        'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c' => {
            value.dtype().is_integer() || is_boolean
        }
        'f' | 'e' | 'g' => matches!(value.dtype(), DataType::Float32 | DataType::Float64),
        _ => matches!(value.dtype(), DataType::String) || is_boolean || is_temporal,
    };
    debug_assert!(spec.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    debug_assert!(spec.conversion.is_ascii());
    if !is_allowed {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "PRINTF %{} does not format a {} value",
            spec.conversion,
            value.dtype()
        )));
    }
    Ok(())
}

fn printf_pad_value(spec: &PrintfSpec, value: &AnyValue<'_>, prefix: &str, body: &str) -> String {
    let char_len = prefix.chars().count().saturating_add(body.chars().count());
    let fill_chars = spec.width_chars.saturating_sub(char_len);
    debug_assert!(spec.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    debug_assert!(fill_chars <= spec.width_chars);
    if spec.is_zero_pad && spec.conversion != 's' {
        let zeros = "0".repeat(fill_chars);
        let is_nonfinite = match value {
            AnyValue::Float32(num) => !num.is_finite(),
            AnyValue::Float64(num) => !num.is_finite(),
            _ => false,
        };
        return if is_nonfinite {
            format!("{prefix}{body}{zeros}")
        } else {
            format!("{prefix}{zeros}{body}")
        };
    }
    if spec.is_left_align && spec.conversion != 'c' {
        format!("{prefix}{body}{}", " ".repeat(fill_chars))
    } else {
        format!("{}{prefix}{body}", " ".repeat(fill_chars))
    }
}

/// Pure: one formatted value, padded to the spec's width.
fn printf_value(spec: &PrintfSpec, value: &AnyValue<'_>) -> Result<String> {
    printf_validate_value_type(spec, value)?;
    let (prefix, raw_body) = match spec.conversion {
        'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' => printf_format_integer(spec, value)?,
        'c' => {
            let code = value
                .extract::<i128>()
                .or_else(|| value.extract::<u128>().map(|num| num as i128))
                .or_else(|| match value {
                    AnyValue::Boolean(is_true) => Some(i128::from(*is_true)),
                    _ => None,
                })
                .ok_or_else(|| {
                    ExpressionError::UnsupportedOperation(
                        "PRINTF cannot read this character code".to_string(),
                    )
                })?;
            ("", char::from(code.to_le_bytes()[0]).to_string())
        }
        'f' | 'e' | 'g' => printf_format_float(spec, value)?,
        _ => {
            let text = match value {
                AnyValue::String(s) => (*s).to_string(),
                AnyValue::StringOwned(s) => s.to_string(),
                other => other.to_string(),
            };
            let truncated = match spec.precision_digits {
                Some(limit_chars) => text.chars().take(limit_chars).collect(),
                None => text,
            };
            ("", truncated)
        }
    };
    let is_int_conv = matches!(
        spec.conversion,
        'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b'
    );
    let body = if is_int_conv {
        if let Some(prec) = spec.precision_digits {
            if raw_body.len() < prec {
                format!("{raw_body:0>prec$}")
            } else {
                raw_body
            }
        } else {
            raw_body
        }
    } else {
        raw_body
    };
    debug_assert!(spec.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    debug_assert!(spec.conversion.is_ascii());
    Ok(printf_pad_value(spec, value, prefix, &body))
}
