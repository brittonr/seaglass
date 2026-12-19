// Pure numeric formatting helpers for PRINTF and FORMAT float/integer fields.

/// `{fmt}` writes a shortest-form exponent with a sign and at least two digits.
fn fmt_exponent(text: &str) -> String {
    let Some((mantissa, exponent)) = text.split_once('e') else {
        return text.to_string();
    };
    let (sign, digits) = match exponent.strip_prefix('-') {
        Some(digits) => ('-', digits),
        None => ('+', exponent.trim_start_matches('+')),
    };
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// Alternate fixed precision always keeps one point, even when rounding to zero.
fn format_fixed_float(magnitude: f64, precision_digits: usize, is_alternate: bool) -> String {
    if is_alternate && precision_digits == 0 && magnitude.is_finite() {
        return format!("{magnitude:.0}.");
    }
    format!("{magnitude:.precision_digits$}")
}

fn trim_general_digits(mut text: String, is_alternate: bool) -> String {
    if is_alternate {
        if !text.contains('.') {
            text.push_str(".0");
        }
        return text;
    }
    if !text.contains('.') {
        return text;
    }
    let trimmed_len = text.trim_end_matches('0').trim_end_matches('.').len();
    text.truncate(trimmed_len);
    if text.is_empty() {
        text.push('0');
    }
    text
}

fn format_general_scientific(
    mut digits: String,
    mut exp_idx: usize,
    exponent: i32,
    is_alternate: bool,
) -> String {
    if !is_alternate {
        let trimmed_len = digits[..exp_idx]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .len();
        drop(digits.drain(trimmed_len..exp_idx));
        exp_idx = trimmed_len;
    }
    if exponent >= 0 {
        digits.insert(exp_idx.saturating_add(1), '+');
    }
    if exponent.unsigned_abs() < 10 {
        digits.insert(exp_idx.saturating_add(2), '0');
    }
    digits
}

fn format_general_fixed(
    mut digits: String,
    exp_idx: usize,
    exponent: i32,
    is_alternate: bool,
) -> String {
    digits.truncate(exp_idx);
    digits.retain(|ch| ch != '.');
    if exponent < 0 {
        digits.truncate(digits.trim_end_matches('0').len());
        let zero_count = exponent.unsigned_abs().saturating_sub(1);
        let mut out = String::from("0.");
        for _ in 0..zero_count {
            out.push('0');
        }
        out.push_str(&digits);
        return out;
    }
    let exp_digits = match usize::try_from(exponent) {
        Ok(converted) => converted,
        Err(_) => 0,
    };
    let point_idx = exp_digits.saturating_add(1);
    if point_idx < digits.len() {
        digits.insert(point_idx, '.');
    } else {
        digits.extend(std::iter::repeat_n(
            '0',
            point_idx.saturating_sub(digits.len()),
        ));
    }
    debug_assert_ne!(digits.len(), 0);
    debug_assert!(point_idx > 0);
    trim_general_digits(digits, is_alternate)
}

/// Shared fmt general notation: round significant digits before choosing notation.
fn format_general_digits(
    magnitude: f64,
    precision_digits: usize,
    is_alternate: bool,
) -> Result<String> {
    let scientific_max_digits = if precision_digits == 0 {
        16_usize
    } else {
        precision_digits
    };
    if magnitude.is_nan() {
        return Ok("nan".to_string());
    }
    if !magnitude.is_finite() {
        return Ok(format!("{magnitude}"));
    }
    if magnitude == 0.0 {
        return Ok(if is_alternate {
            let dec_digits = precision_digits.saturating_sub(1);
            trim_general_digits(format!("{magnitude:.dec_digits$}"), true)
        } else {
            "0".to_string()
        });
    }
    let digits = format!("{:.*e}", precision_digits.saturating_sub(1), magnitude);
    let (mantissa, exponent_str) = digits.split_once('e').ok_or_else(|| {
        ExpressionError::EvaluationError(
            "Scientific float formatter omitted its exponent".to_string(),
        )
    })?;
    let exp_idx = mantissa.len();
    let exponent = exponent_str
        .parse::<i32>()
        .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?;
    let max_exp_digits = match i32::try_from(scientific_max_digits) {
        Ok(converted) => converted,
        Err(_) => i32::MAX,
    };
    debug_assert!(exp_idx > 0);
    debug_assert!(scientific_max_digits > 0);
    if exponent < -4 || exponent >= max_exp_digits {
        Ok(format_general_scientific(
            digits,
            exp_idx,
            exponent,
            is_alternate,
        ))
    } else {
        Ok(format_general_fixed(
            digits,
            exp_idx,
            exponent,
            is_alternate,
        ))
    }
}

fn format_number_body(
    field: &FormatField,
    is_integer: bool,
    as_float: f64,
    magnitude_int: Option<u128>,
) -> Result<(&'static str, String)> {
    if !is_integer && !as_float.is_finite() {
        let text = match (as_float.is_nan(), field.kind == Some('E')) {
            (true, true) => "NAN",
            (true, false) => "nan",
            (false, true) => "INF",
            (false, false) => "inf",
        };
        return Ok(("", text.to_string()));
    }
    if let (Some(kind @ ('x' | 'X' | 'o' | 'b')), true, Some(magnitude)) =
        (field.kind, is_integer, magnitude_int)
    {
        let text = match kind {
            'x' => format!("{magnitude:x}"),
            'X' => format!("{magnitude:X}"),
            'o' => format!("{magnitude:o}"),
            _ => format!("{magnitude:b}"),
        };
        let prefix = if field.is_alternate {
            match kind {
                'x' => "0x",
                'X' => "0X",
                'o' if magnitude != 0 => "0",
                'o' => "",
                _ => "0b",
            }
        } else {
            ""
        };
        return Ok((prefix, text));
    }
    if let Some(kind @ ('e' | 'E')) = field.kind {
        let precision_digits = field.precision_digits.unwrap_or(6);
        let text = format!("{:.precision_digits$e}", as_float.abs());
        let (mantissa, exp_str) = text.split_once('e').unwrap_or((text.as_str(), "0"));
        let exp_val: i32 = exp_str.parse().unwrap_or(0);
        let sign = if exp_val < 0 { '-' } else { '+' };
        let marker = if kind == 'E' { 'E' } else { 'e' };
        return Ok((
            "",
            format!("{mantissa}{marker}{sign}{:02}", exp_val.unsigned_abs()),
        ));
    }
    if let (true, Some(magnitude), None) = (is_integer, magnitude_int, field.precision_digits) {
        return Ok(("", magnitude.to_string()));
    }
    let magnitude = as_float.abs();
    let text = match (field.precision_digits, field.kind) {
        (Some(prec), None) => {
            format_general_digits(magnitude, prec, field.is_alternate || prec > 0)?
        }
        (prec, Some('f')) => format_fixed_float(magnitude, prec.unwrap_or(6), field.is_alternate),
        (Some(prec), _) => format!("{magnitude:.prec$}"),
        (None, _) => {
            if magnitude.is_nan() {
                "nan".to_string()
            } else {
                fmt_exponent(&format!("{magnitude:?}"))
            }
        }
    };
    debug_assert_ne!(text.len(), 0);
    Ok(("", text))
}

fn format_number_field(field: &FormatField, value: &AnyValue<'_>) -> Result<String> {
    let is_integer = value.dtype().is_integer() || value.dtype() == DataType::Boolean;
    let as_float = value.extract::<f64>().unwrap_or(f64::NAN);
    let integer_value = value.extract::<i128>().or_else(|| match value {
        AnyValue::Boolean(is_true) => Some(i128::from(*is_true)),
        _ => None,
    });
    let is_negative = if is_integer {
        integer_value.is_some_and(|num| num < 0)
    } else {
        as_float.is_sign_negative()
    };
    let magnitude_int = match value {
        AnyValue::UInt128(num) => Some(*num),
        _ => integer_value.map(i128::unsigned_abs),
    };
    let (prefix, mut digits) = format_number_body(field, is_integer, as_float, magnitude_int)?;
    if field.has_thousands && !digits.contains(['e', 'E']) {
        digits = group_thousands_digits(&digits);
    }
    let sign = match (is_negative, field.sign) {
        (true, _) => "-",
        (false, Some('+')) => "+",
        (false, Some(' ')) => " ",
        _ => "",
    };
    let body_len = sign
        .len()
        .saturating_add(prefix.len())
        .saturating_add(digits.chars().count());
    let fill_chars = field.width_chars.saturating_sub(body_len);
    debug_assert!(field.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    if field.is_zero && field.align.is_none() {
        let zeros = "0".repeat(fill_chars);
        return Ok(if !is_integer && !as_float.is_finite() {
            format!("{sign}{prefix}{digits}{zeros}")
        } else {
            format!("{sign}{prefix}{zeros}{digits}")
        });
    }
    let body = format!("{sign}{prefix}{digits}");
    let pad = |count: usize| field.fill.to_string().repeat(count);
    let default_align = if !is_integer && !as_float.is_finite() {
        '<'
    } else {
        '>'
    };
    Ok(match field.align.unwrap_or(default_align) {
        '<' => format!("{body}{}", pad(fill_chars)),
        '^' => {
            let left_pad = fill_chars / 2;
            let right_pad = fill_chars.saturating_sub(left_pad);
            format!("{}{body}{}", pad(left_pad), pad(right_pad))
        }
        '=' => format!("{sign}{prefix}{}{digits}", pad(fill_chars)),
        _ => format!("{}{body}", pad(fill_chars)),
    })
}
