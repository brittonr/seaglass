// Pure C-style PRINTF format string parser and spec definitions.

const MAX_FORMAT_WIDTH_CHARS: usize = 1024;

/// One `%` conversion of a `PRINTF` format.
#[derive(Clone, Debug)]
struct PrintfSpec {
    is_left_align: bool,
    is_zero_pad: bool,
    is_plus_sign: bool,
    is_space_sign: bool,
    is_alternate: bool,
    width_chars: usize,
    width_arg: Option<usize>,
    precision_digits: Option<usize>,
    precision_arg: Option<usize>,
    value_arg: usize,
    conversion: char,
}

/// A `PRINTF` format split into literal text and conversions.
#[derive(Clone, Debug)]
enum PrintfPiece {
    Text(String),
    Value(PrintfSpec),
}

fn format_size_integer(value: &AnyValue<'_>) -> Option<i128> {
    if let AnyValue::UInt128(raw) = value {
        return Some(match i128::try_from(*raw) {
            Ok(converted) => converted,
            Err(_) => i128::MAX,
        });
    }
    value.extract::<i128>()
}

fn parse_printf_positional_index(
    format: &str,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<Option<usize>> {
    if !chars.peek().is_some_and(char::is_ascii_digit) {
        return Ok(None);
    }
    let max_steps = format.len().saturating_add(1);
    let mut look = chars.clone();
    let mut parsed_idx: Option<usize> = Some(0);
    let mut digit_count: usize = 0;
    for _ in 0..max_steps {
        let Some(digit) = look.peek().and_then(|ch| ch.to_digit(10)) else {
            break;
        };
        let digit_val = usize::try_from(digit).ok();
        parsed_idx = parsed_idx
            .and_then(|cur| cur.checked_mul(10))
            .and_then(|cur| digit_val.and_then(|d| cur.checked_add(d)));
        digit_count = digit_count.saturating_add(1);
        look.next();
    }
    if look.peek() != Some(&'$') {
        return Ok(None);
    }
    for _ in 0..digit_count {
        chars.next();
    }
    chars.next();
    let raw_idx = parsed_idx.ok_or_else(|| {
        ExpressionError::UnsupportedOperation(format!(
            "PRINTF format '{format}': positional argument index is too large"
        ))
    })?;
    let zero_based = raw_idx.checked_sub(1).ok_or_else(|| {
        ExpressionError::UnsupportedOperation(format!(
            "PRINTF format '{format}': positional argument indices start at 1"
        ))
    })?;
    debug_assert_eq!(zero_based.saturating_add(1), raw_idx);
    Ok(Some(zero_based))
}

fn parse_printf_digits(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    max_steps: usize,
) -> usize {
    let mut value: usize = 0;
    for _ in 0..max_steps {
        let Some(digit) = chars.peek().and_then(|ch| ch.to_digit(10)) else {
            break;
        };
        let digit_count = match usize::try_from(digit) {
            Ok(converted) => converted,
            Err(_) => 0,
        };
        value = value.saturating_mul(10).saturating_add(digit_count);
        chars.next();
    }
    value.min(MAX_FORMAT_WIDTH_CHARS)
}

fn consume_printf_flags(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    spec: &mut PrintfSpec,
    max_steps: usize,
) {
    for _ in 0..max_steps {
        let Some(&flag) = chars.peek() else {
            break;
        };
        match flag {
            '-' => spec.is_left_align = true,
            '0' => spec.is_zero_pad = true,
            '+' => spec.is_plus_sign = true,
            ' ' => spec.is_space_sign = true,
            '#' => spec.is_alternate = true,
            _ => break,
        }
        chars.next();
    }
}

fn consume_printf_width_or_prec(
    format: &str,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    next_arg_idx: &mut usize,
    max_steps: usize,
) -> Result<(usize, Option<usize>)> {
    if chars.peek() == Some(&'*') {
        chars.next();
        let arg_idx = *next_arg_idx;
        *next_arg_idx = next_arg_idx.checked_add(1).ok_or_else(|| {
            ExpressionError::UnsupportedOperation(format!(
                "PRINTF format '{format}': argument index is too large"
            ))
        })?;
        return Ok((0, Some(arg_idx)));
    }
    Ok((parse_printf_digits(chars, max_steps), None))
}

fn parse_printf_spec(
    format: &str,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    next_arg_idx: &mut usize,
) -> Result<PrintfSpec> {
    let max_steps = format.len().saturating_add(1);
    let refuse = |detail: String| {
        ExpressionError::UnsupportedOperation(format!("PRINTF format '{format}': {detail}"))
    };
    let positional = parse_printf_positional_index(format, chars)?;
    if let Some(pos_idx) = positional {
        *next_arg_idx = (*next_arg_idx).max(pos_idx.saturating_add(1));
    }
    let mut spec = PrintfSpec {
        is_left_align: false,
        is_zero_pad: false,
        is_plus_sign: false,
        is_space_sign: false,
        is_alternate: false,
        width_chars: 0,
        width_arg: None,
        precision_digits: None,
        precision_arg: None,
        value_arg: 0,
        conversion: 's',
    };
    consume_printf_flags(chars, &mut spec, max_steps);
    let (width_chars, width_arg) =
        consume_printf_width_or_prec(format, chars, next_arg_idx, max_steps)?;
    spec.width_chars = width_chars;
    spec.width_arg = width_arg;
    if chars.peek() == Some(&'.') {
        chars.next();
        let (prec_digits, prec_arg) =
            consume_printf_width_or_prec(format, chars, next_arg_idx, max_steps)?;
        spec.precision_arg = prec_arg;
        if prec_arg.is_none() {
            spec.precision_digits = Some(prec_digits);
        }
    }
    for _ in 0..max_steps {
        if chars.peek() != Some(&'l') {
            break;
        }
        chars.next();
    }
    match chars.next() {
        Some(
            conv @ ('s' | 'd' | 'i' | 'u' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c' | 'f' | 'e' | 'g'),
        ) => {
            spec.conversion = conv;
        }
        Some(other) => return Err(refuse(format!("unsupported conversion %{other}"))),
        None => return Err(refuse("ends inside a conversion".to_string())),
    }
    spec.value_arg = if let Some(pos_idx) = positional {
        pos_idx
    } else {
        let assigned = *next_arg_idx;
        *next_arg_idx = next_arg_idx
            .checked_add(1)
            .ok_or_else(|| refuse("argument index is too large".to_string()))?;
        assigned
    };
    debug_assert!(spec.width_chars <= MAX_FORMAT_WIDTH_CHARS);
    debug_assert!(spec.value_arg < *next_arg_idx);
    Ok(spec)
}

/// Pure: parse a C-style format with `%s %d %i %u %n %x %X %o %b %c %f %e %g %%`.
fn parse_printf_format(format: &str) -> Result<Vec<PrintfPiece>> {
    let mut pieces = Vec::with_capacity(4);
    let mut literal = String::new();
    let mut next_arg_idx: usize = 0;
    let mut chars = format.chars().peekable();
    let max_steps = format.len().saturating_add(1);
    let mut step_count: usize = 0;
    for _ in 0..max_steps {
        let Some(character) = chars.next() else {
            break;
        };
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= max_steps);
        if character != '%' {
            literal.push(character);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            literal.push('%');
            continue;
        }
        let spec = parse_printf_spec(format, &mut chars, &mut next_arg_idx)?;
        if !literal.is_empty() {
            pieces.push(PrintfPiece::Text(std::mem::take(&mut literal)));
        }
        pieces.push(PrintfPiece::Value(spec));
    }
    if !literal.is_empty() {
        pieces.push(PrintfPiece::Text(literal));
    }
    debug_assert!(step_count <= max_steps);
    Ok(pieces)
}
