// Iterative SQL type-name and nested list/struct text rendering helpers.

const MAX_RENDER_DEPTH: usize = 64;

fn cast_type_name(mut data_type: &sqlparser::ast::DataType) -> Option<String> {
    let mut array_depth: usize = 0;
    while let sqlparser::ast::DataType::Array(
        sqlparser::ast::ArrayElemTypeDef::SquareBracket(inner)
        | sqlparser::ast::ArrayElemTypeDef::AngleBracket(inner),
    ) = data_type
    {
        array_depth = array_depth.saturating_add(1);
        if array_depth > MAX_RENDER_DEPTH {
            return None;
        }
        data_type = inner.as_ref();
    }
    let mut base = match data_type {
        sqlparser::ast::DataType::TinyInt(_) => "TINYINT".to_string(),
        sqlparser::ast::DataType::SmallInt(_) => "INTEGER".to_string(),
        sqlparser::ast::DataType::Int(_)
        | sqlparser::ast::DataType::Integer(_)
        | sqlparser::ast::DataType::BigInt(_) => "BIGINT".to_string(),
        target if is_ubigint_cast_target(target) => "UBIGINT".to_string(),
        sqlparser::ast::DataType::Real | sqlparser::ast::DataType::Float(_) => "FLOAT".to_string(),
        sqlparser::ast::DataType::Double | sqlparser::ast::DataType::DoublePrecision => {
            "DOUBLE".to_string()
        }
        sqlparser::ast::DataType::Boolean | sqlparser::ast::DataType::Bool => "BOOLEAN".to_string(),
        sqlparser::ast::DataType::Binary(_)
        | sqlparser::ast::DataType::Varbinary(_)
        | sqlparser::ast::DataType::Blob(_) => "BLOB".to_string(),
        sqlparser::ast::DataType::Varchar(_)
        | sqlparser::ast::DataType::Char(_)
        | sqlparser::ast::DataType::Text
        | sqlparser::ast::DataType::String(_) => "VARCHAR".to_string(),
        sqlparser::ast::DataType::Date => "DATE".to_string(),
        sqlparser::ast::DataType::Time(_, _) => "TIME".to_string(),
        sqlparser::ast::DataType::Datetime(_) | sqlparser::ast::DataType::Timestamp(_, _) => {
            "TIMESTAMP".to_string()
        }
        sqlparser::ast::DataType::Decimal(_)
        | sqlparser::ast::DataType::Numeric(_)
        | sqlparser::ast::DataType::Dec(_) => {
            let (precision, scale) = decimal_parts(data_type)?;
            format!("DECIMAL({precision},{scale})")
        }
        sqlparser::ast::DataType::Array(sqlparser::ast::ArrayElemTypeDef::None) => {
            "ARRAY".to_string()
        }
        _ => return None,
    };
    base.reserve(array_depth.saturating_mul(2));
    for _ in 0..array_depth {
        base.push_str("[]");
    }
    debug_assert_ne!(base.len(), 0);
    debug_assert!(array_depth <= MAX_RENDER_DEPTH);
    Some(base)
}

fn adapter_type_name(mut value: &AdapterValue) -> String {
    let mut list_depth: usize = 0;
    while let AdapterValue::List(values) = value {
        list_depth = list_depth.saturating_add(1);
        if list_depth > MAX_RENDER_DEPTH {
            break;
        }
        value = values
            .iter()
            .find(|item| !matches!(item, AdapterValue::Null))
            .unwrap_or(&AdapterValue::Null);
    }
    let mut base = match value {
        AdapterValue::Null => "\"NULL\"".to_string(),
        AdapterValue::Boolean(_) => "BOOLEAN".to_string(),
        AdapterValue::Integer(_) => "INTEGER".to_string(),
        AdapterValue::Unsigned(_) => "UBIGINT".to_string(),
        AdapterValue::Unsigned128(_) => "UHUGEINT".to_string(),
        AdapterValue::Float(_) => "DOUBLE".to_string(),
        AdapterValue::String(_) => "VARCHAR".to_string(),
        AdapterValue::Date(_) => "DATE".to_string(),
        AdapterValue::DateTime(_) => "TIMESTAMP".to_string(),
        AdapterValue::Time(_) => "TIME".to_string(),
        AdapterValue::Struct(values) => format!("STRUCT[{}]", values.len()),
        AdapterValue::List(_) => "\"NULL\"".to_string(),
    };
    base.reserve(list_depth.saturating_mul(2));
    for _ in 0..list_depth {
        base.push_str("[]");
    }
    debug_assert_ne!(base.len(), 0);
    base
}

struct RenderBuf {
    out: String,
}

/// Quote a list element the way native list text does, escaping backslashes and quotes.
fn adapter_list_string_text(text: &str, escaped: &mut RenderBuf) {
    let is_quoted = text.is_empty()
        || text == "NULL"
        || text != text.trim()
        || text.bytes().any(|byte| {
            matches!(
                byte,
                b',' | b'\'' | b'"' | b'[' | b']' | b'\\' | b'\n' | b'\r' | b'\t'
            )
        });
    if !is_quoted {
        escaped.out.push_str(text);
        return;
    }
    let escape_count = text
        .bytes()
        .filter(|byte| matches!(byte, b'\\' | b'\''))
        .count();
    escaped
        .out
        .reserve(text.len().saturating_add(escape_count).saturating_add(2));
    escaped.out.push('\'');
    let mut start_idx: usize = 0;
    for (byte_idx, byte) in text.bytes().enumerate() {
        if matches!(byte, b'\\' | b'\'') {
            escaped.out.push_str(&text[start_idx..byte_idx]);
            escaped.out.push('\\');
            escaped.out.push(char::from(byte));
            start_idx = byte_idx.saturating_add(1);
        }
    }
    escaped.out.push_str(&text[start_idx..]);
    escaped.out.push('\'');
    debug_assert!(start_idx <= text.len());
    debug_assert!(escaped.out.ends_with('\''));
}

enum RenderContainerKind {
    List,
    Struct,
}

fn append_scalar_for_container(
    output: &mut RenderBuf,
    value: &AdapterValue,
    kind: &RenderContainerKind,
) -> Result<()> {
    let before_len = output.out.len();
    let is_struct = matches!(kind, RenderContainerKind::Struct);
    match value {
        AdapterValue::Null => output.out.push_str("NULL"),
        AdapterValue::String(text) if is_struct => output.out.push_str(text),
        AdapterValue::String(text) => adapter_list_string_text(text, output),
        AdapterValue::Integer(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Unsigned(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Unsigned128(number) => output.out.push_str(&number.to_string()),
        AdapterValue::Boolean(is_true) => {
            output.out.push_str(if *is_true { "true" } else { "false" });
        }
        AdapterValue::Float(number) => output.out.push_str(&native_float_text(*number)),
        AdapterValue::Date(text) if is_struct => {
            if let Some(date) = parse_validation_date(text) {
                output.out.push_str(&days_since_epoch(date).to_string());
            } else {
                output.out.push_str(text);
            }
        }
        AdapterValue::DateTime(text) if is_struct => {
            if let Some(moment) = parse_validation_datetime(text) {
                output
                    .out
                    .push_str(&moment.and_utc().timestamp_micros().to_string());
            } else {
                output.out.push_str(text);
            }
        }
        AdapterValue::Time(text) if is_struct => {
            if let Some(time) = parse_validation_time(text) {
                output
                    .out
                    .push_str(&naive_time_nanos_since_midnight(time).to_string());
            } else {
                output.out.push_str(text);
            }
        }
        AdapterValue::Date(_) | AdapterValue::DateTime(_) | AdapterValue::Time(_) => {
            let rendered = native_temporal_text(value).ok_or_else(|| {
                ExpressionError::TypeMismatch("list element has an unsupported type".to_string())
            })??;
            output.out.push_str(&rendered);
        }
        AdapterValue::List(_) | AdapterValue::Struct(_) => {}
    }
    debug_assert!(output.out.len() >= before_len);
    debug_assert!(!is_struct || matches!(kind, RenderContainerKind::Struct));
    Ok(())
}

fn render_nested_container(
    root_items: &[AdapterValue],
    root_kind: RenderContainerKind,
    is_strict_errors: bool,
) -> Result<String> {
    struct RenderFrame<'a> {
        items: &'a [AdapterValue],
        next_idx: usize,
        kind: RenderContainerKind,
    }
    let open_delim = |kind: &RenderContainerKind| {
        if matches!(kind, RenderContainerKind::Struct) {
            '('
        } else {
            '['
        }
    };
    let close_delim = |kind: &RenderContainerKind| {
        if matches!(kind, RenderContainerKind::Struct) {
            ')'
        } else {
            ']'
        }
    };
    let mut output = RenderBuf { out: String::new() };
    output.out.push(open_delim(&root_kind));
    let mut stack = Vec::with_capacity(4);
    stack.push(RenderFrame {
        items: root_items,
        next_idx: 0,
        kind: root_kind,
    });
    while let Some(frame) = stack.last_mut() {
        if frame.next_idx >= frame.items.len() {
            output.out.push(close_delim(&frame.kind));
            let _ = stack.pop();
            continue;
        }
        let item_idx = frame.next_idx;
        frame.next_idx = item_idx.saturating_add(1);
        if item_idx > 0 {
            output.out.push_str(", ");
        }
        let item = &frame.items[item_idx];
        let nested_pair = if let AdapterValue::List(nested) = item {
            Some((nested.as_slice(), RenderContainerKind::List))
        } else if let AdapterValue::Struct(nested) = item {
            Some((nested.as_slice(), RenderContainerKind::Struct))
        } else {
            None
        };
        if let Some((nested, kind)) = nested_pair {
            if stack.len() >= MAX_RENDER_DEPTH {
                return Err(ExpressionError::EvaluationError(
                    "nested container exceeds maximum rendering depth".to_string(),
                ));
            }
            output.out.push(open_delim(&kind));
            stack.push(RenderFrame {
                items: nested,
                next_idx: 0,
                kind,
            });
        } else if let Err(err) = append_scalar_for_container(&mut output, item, &frame.kind) {
            if is_strict_errors {
                return Err(err);
            }
            output.out.push_str("NULL");
        }
    }
    debug_assert_eq!(stack.len(), 0);
    debug_assert_ne!(output.out.len(), 0);
    Ok(output.out)
}

fn adapter_struct_text(values: &[AdapterValue]) -> String {
    render_nested_container(values, RenderContainerKind::Struct, false)
        .unwrap_or_else(|_| "()".to_string())
}

/// Native bracketed list spelling used by scalar text casts.
fn adapter_list_text(value: &AdapterValue) -> Result<String> {
    let AdapterValue::List(items) = value else {
        return Err(ExpressionError::TypeMismatch("expected a list".to_string()));
    };
    render_nested_container(items, RenderContainerKind::List, true)
}
