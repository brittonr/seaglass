/// Append a literal Nickel string body without interpolation or control-character drift.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn emit_nickel_literal(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("\\%"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => emit_control_unicode_escape(u32::from(c), out),
            c => out.push(c),
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn emit_control_unicode_escape(code: u32, out: &mut String) {
    out.push_str("\\u{");
    for shift in [12u32, 8, 4, 0] {
        out.push(hex_nibble_upper((code >> shift) & 0xF));
    }
    out.push('}');
}

const fn hex_nibble_upper(nibble: u32) -> char {
    match nibble {
        0 => '0',
        1 => '1',
        2 => '2',
        3 => '3',
        4 => '4',
        5 => '5',
        6 => '6',
        7 => '7',
        8 => '8',
        9 => '9',
        10 => 'A',
        11 => 'B',
        12 => 'C',
        13 => 'D',
        14 => 'E',
        _ => 'F',
    }
}

fn render_lossless_value(value: &serde_json::Value, indent: u32) -> String {
    let mut output = String::new();
    emit_lossless_value(value, indent, &mut output);
    output
}

enum LosslessFrame<'a> {
    Value {
        value: &'a serde_json::Value,
        indent: u32,
    },
    ObjectKey {
        key: &'a str,
        indent: u32,
    },
    Indent(u32),
    Literal(&'static str),
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn emit_indent(indent: u32, out: &mut String) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn emit_object_key(key: &str, indent: u32, out: &mut String) {
    emit_indent(indent, out);
    if seaglass_nickel_eval::nickel_utils::is_nickel_identifier(key) {
        out.push_str(key);
    } else {
        out.push('"');
        emit_nickel_literal(key, out);
        out.push('"');
    }
    out.push_str(" = ");
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn emit_lossless_scalar(value: &serde_json::Value, out: &mut String) {
    match value {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        serde_json::Value::Number(number) => out.push_str(&number.to_string()),
        serde_json::Value::String(text) => {
            out.push('"');
            emit_nickel_literal(text, out);
            out.push('"');
        }
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
            debug_assert!(false, "container values are expanded on the work stack");
        }
    }
}

/// Emit every JSON field, including nulls, using literal Nickel strings.
/// The shared pretty renderer omits null object fields and interprets `%{...}`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed work-stack enum must force compile-time handling of every frame variant"
    )
)]
fn emit_lossless_value(value: &serde_json::Value, indent: u32, out: &mut String) {
    let start_len = out.len();
    let mut stack = vec![LosslessFrame::Value { value, indent }];
    while let Some(frame) = stack.pop() {
        match frame {
            LosslessFrame::Literal(text) => out.push_str(text),
            LosslessFrame::Indent(level) => emit_indent(level, out),
            LosslessFrame::ObjectKey { key, indent } => emit_object_key(key, indent, out),
            LosslessFrame::Value { value, indent } => match value {
                serde_json::Value::Object(fields) if fields.is_empty() => out.push_str("{}"),
                serde_json::Value::Object(fields) => {
                    out.push_str("{\n");
                    stack.push(LosslessFrame::Literal("}"));
                    stack.push(LosslessFrame::Indent(indent));
                    let child_indent = indent.saturating_add(1);
                    for (position, (key, field)) in fields.iter().enumerate().rev() {
                        let tail = if position.saturating_add(1) < fields.len() {
                            ",\n"
                        } else {
                            "\n"
                        };
                        stack.push(LosslessFrame::Literal(tail));
                        stack.push(LosslessFrame::Value {
                            value: field,
                            indent: child_indent,
                        });
                        stack.push(LosslessFrame::ObjectKey {
                            key,
                            indent: child_indent,
                        });
                    }
                }
                serde_json::Value::Array(items) if items.is_empty() => out.push_str("[]"),
                serde_json::Value::Array(items) => {
                    out.push_str("[\n");
                    stack.push(LosslessFrame::Literal("]"));
                    stack.push(LosslessFrame::Indent(indent));
                    let child_indent = indent.saturating_add(1);
                    for (position, item) in items.iter().enumerate().rev() {
                        let tail = if position.saturating_add(1) < items.len() {
                            ",\n"
                        } else {
                            "\n"
                        };
                        stack.push(LosslessFrame::Literal(tail));
                        stack.push(LosslessFrame::Value {
                            value: item,
                            indent: child_indent,
                        });
                        stack.push(LosslessFrame::Indent(child_indent));
                    }
                }
                scalar => emit_lossless_scalar(scalar, out),
            },
        }
    }
    debug_assert!(
        stack.is_empty(),
        "lossless work stack must drain completely"
    );
    debug_assert!(
        out.len() > start_len,
        "lossless value must emit non-empty Nickel"
    );
}
