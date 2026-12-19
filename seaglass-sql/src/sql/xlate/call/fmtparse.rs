// Pure DuckDB/fmt-style FORMAT string parser and field spec definitions.

/// One `{...}` field of a `FORMAT` string: the argument it reads and its layout.
#[derive(Clone, Debug)]
struct FormatField {
    argument: usize,
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    is_alternate: bool,
    is_zero: bool,
    width_chars: usize,
    width_arg: Option<usize>,
    has_thousands: bool,
    precision_digits: Option<usize>,
    precision_arg: Option<usize>,
    kind: Option<char>,
}

#[derive(Clone, Debug)]
enum FormatPiece {
    Text(String),
    Field(FormatField),
}

fn parse_format_index(format: &str, text: &str) -> Result<usize> {
    if text.bytes().any(|byte| !byte.is_ascii_digit()) {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "FORMAT string '{format}': a field index must contain decimal digits only"
        )));
    }
    text.parse().map_err(|_| {
        ExpressionError::UnsupportedOperation(format!(
            "FORMAT string '{format}': a field index must be a number such as {{0}}"
        ))
    })
}

fn parse_format_spec_number(
    format: &str,
    spec: &[char],
    cursor_idx: &mut usize,
) -> Result<Option<usize>> {
    let start_idx = *cursor_idx;
    let mut value: usize = 0;
    while let Some(character) = spec.get(*cursor_idx).filter(|ch| ch.is_ascii_digit()) {
        let digit = usize::from((*character as u8).saturating_sub(b'0'));
        value = value
            .checked_mul(10)
            .and_then(|cur| cur.checked_add(digit))
            .ok_or_else(|| {
                ExpressionError::UnsupportedOperation(format!(
                    "FORMAT string '{format}': numeric field spec is too large"
                ))
            })?;
        *cursor_idx = cursor_idx.saturating_add(1);
    }
    Ok((*cursor_idx != start_idx).then_some(value.min(MAX_FORMAT_WIDTH_CHARS)))
}

fn parse_format_nested_arg(
    format: &str,
    spec: &[char],
    cursor_idx: &mut usize,
    next_arg_idx: &mut usize,
    unclosed_msg: &str,
) -> Result<usize> {
    *cursor_idx = cursor_idx.saturating_add(1);
    let start_idx = *cursor_idx;
    while spec.get(*cursor_idx).is_some_and(|ch| *ch != '}') {
        *cursor_idx = cursor_idx.saturating_add(1);
    }
    if spec.get(*cursor_idx) != Some(&'}') {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "FORMAT string '{format}': {unclosed_msg}"
        )));
    }
    let nested: String = spec[start_idx..*cursor_idx].iter().collect();
    let assigned_idx = if nested.is_empty() {
        let idx = *next_arg_idx;
        *next_arg_idx = next_arg_idx.saturating_add(1);
        idx
    } else {
        parse_format_index(format, &nested)?
    };
    *cursor_idx = cursor_idx.saturating_add(1);
    debug_assert!(*cursor_idx <= spec.len());
    Ok(assigned_idx)
}

fn parse_format_field_spec(
    format: &str,
    body: &str,
    next_arg_idx: &mut usize,
) -> Result<FormatField> {
    let (idx_text, spec_text) = body.split_once(':').unwrap_or((body, ""));
    let argument = if idx_text.is_empty() {
        let assigned = *next_arg_idx;
        *next_arg_idx = next_arg_idx.saturating_add(1);
        assigned
    } else {
        parse_format_index(format, idx_text)?
    };
    let mut field = FormatField {
        argument,
        fill: ' ',
        align: None,
        sign: None,
        is_alternate: false,
        is_zero: false,
        width_chars: 0,
        width_arg: None,
        has_thousands: false,
        precision_digits: None,
        precision_arg: None,
        kind: None,
    };
    let spec: Vec<char> = spec_text.chars().collect();
    let mut cursor_idx: usize = 0;
    if spec.len() >= 2 && matches!(spec[1], '<' | '>' | '^' | '=') {
        field.fill = spec[0];
        field.align = Some(spec[1]);
        cursor_idx = 2;
    } else if spec
        .first()
        .is_some_and(|align| matches!(align, '<' | '>' | '^' | '='))
    {
        field.align = spec.first().copied();
        cursor_idx = 1;
    }
    if spec
        .get(cursor_idx)
        .is_some_and(|sign| matches!(sign, '+' | '-' | ' '))
    {
        field.sign = spec.get(cursor_idx).copied();
        cursor_idx = cursor_idx.saturating_add(1);
    }
    if spec.get(cursor_idx) == Some(&'#') {
        field.is_alternate = true;
        cursor_idx = cursor_idx.saturating_add(1);
    }
    if spec.get(cursor_idx) == Some(&'0') {
        field.is_zero = true;
        cursor_idx = cursor_idx.saturating_add(1);
    }
    if spec.get(cursor_idx) == Some(&',') {
        field.has_thousands = true;
        cursor_idx = cursor_idx.saturating_add(1);
    }
    parse_format_field_tail(format, &spec, &mut cursor_idx, next_arg_idx, &mut field)?;
    debug_assert_eq!(cursor_idx, spec.len());
    Ok(field)
}

fn parse_format_field_tail(
    format: &str,
    spec: &[char],
    cursor_idx: &mut usize,
    next_arg_idx: &mut usize,
    field: &mut FormatField,
) -> Result<()> {
    if spec.get(*cursor_idx) == Some(&'{') {
        let width_arg = parse_format_nested_arg(
            format,
            spec,
            cursor_idx,
            next_arg_idx,
            "a nested width field is not closed",
        )?;
        field.width_arg = Some(width_arg);
    } else {
        field.width_chars = parse_format_spec_number(format, spec, cursor_idx)?.unwrap_or(0);
    }
    if spec.get(*cursor_idx) == Some(&'.') {
        *cursor_idx = cursor_idx.saturating_add(1);
        if spec.get(*cursor_idx) == Some(&'{') {
            let prec_arg = parse_format_nested_arg(
                format,
                spec,
                cursor_idx,
                next_arg_idx,
                "a nested precision field is not closed",
            )?;
            field.precision_arg = Some(prec_arg);
        } else {
            let prec = parse_format_spec_number(format, spec, cursor_idx)?.ok_or_else(|| {
                ExpressionError::UnsupportedOperation(format!(
                    "FORMAT string '{format}': a '.' must be followed by a precision"
                ))
            })?;
            field.precision_digits = Some(prec);
        }
    }
    if spec
        .get(*cursor_idx)
        .is_some_and(|kind| matches!(kind, 'f' | 'd' | 's' | 'x' | 'X' | 'o' | 'b' | 'e' | 'E'))
    {
        field.kind = spec.get(*cursor_idx).copied();
        *cursor_idx = cursor_idx.saturating_add(1);
    }
    if *cursor_idx != spec.len() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "FORMAT string '{format}': supported field specs are [[fill]align][+|-| ][#][0][,][width][.precision][f|d|s|x|X|o|b|e|E]"
        )));
    }
    debug_assert_eq!(*cursor_idx, spec.len());
    Ok(())
}

/// Pure: parse a DuckDB/fmt-style format: `{}`, `{N}`, `{{`/`}}`, and optional `:spec`.
fn parse_format_string(format: &str) -> Result<Vec<FormatPiece>> {
    let mut pieces = Vec::with_capacity(4);
    let mut literal = String::new();
    let mut next_arg_idx: usize = 0;
    let mut chars = format.chars().peekable();
    let max_steps = format.len().saturating_add(1);
    let mut step_count: usize = 0;
    while let Some(character) = chars.next() {
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= max_steps);
        match character {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                literal.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                literal.push('}');
            }
            '}' => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "FORMAT string '{format}': a single '}}' must be written '}}}}'"
                )))
            }
            '{' => {
                let body = read_format_brace_body(format, &mut chars)?;
                let field = parse_format_field_spec(format, &body, &mut next_arg_idx)?;
                if !literal.is_empty() {
                    pieces.push(FormatPiece::Text(std::mem::take(&mut literal)));
                }
                pieces.push(FormatPiece::Field(field));
            }
            other => literal.push(other),
        }
    }
    if !literal.is_empty() {
        pieces.push(FormatPiece::Text(literal));
    }
    debug_assert!(step_count <= max_steps);
    Ok(pieces)
}

fn read_format_brace_body(
    format: &str,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<String> {
    let mut body = String::new();
    let mut depth_count: usize = 1;
    let max_chars = format.len().saturating_add(1);
    let mut read_count: usize = 0;
    while depth_count > 0 {
        read_count = read_count.saturating_add(1);
        debug_assert!(read_count <= max_chars);
        match chars.next() {
            Some('{') => {
                depth_count = depth_count.saturating_add(1);
                body.push('{');
            }
            Some('}') => {
                depth_count = depth_count.saturating_sub(1);
                if depth_count > 0 {
                    body.push('}');
                }
            }
            Some(inner) => body.push(inner),
            None => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "FORMAT string '{format}': a '{{' is not closed"
                )))
            }
        }
    }
    debug_assert_eq!(depth_count, 0);
    Ok(body)
}
