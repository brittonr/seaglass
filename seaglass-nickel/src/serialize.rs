//! Serialize Rust values to Nickel source text.
//!
//! Functional core: converts a serde_json::Value tree to Nickel record syntax.

use crate::nickel_utils::escape_nickel_string;

/// Re-export shared utilities for downstream use.
pub use crate::nickel_utils::{emit_key, is_nickel_identifier};

/// Serialize any serde-compatible value to Nickel source text.
pub fn to_nickel<T: serde::Serialize>(value: &T) -> Result<String, crate::NickelError> {
    let json = serde_json::to_value(value).map_err(|e| crate::NickelError::Serialization {
        message: e.to_string(),
        context: None,
    })?;
    let mut output = String::new();
    emit_value(&json, &mut output, 0);
    output.push('\n');
    Ok(output)
}

/// Emit a JSON value as Nickel syntax.
pub fn emit_value(value: &serde_json::Value, out: &mut String, indent: u32) {
    match value {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(f) = n.as_f64() {
                out.push_str(&f.to_string());
            } else {
                out.push_str(&n.to_string());
            }
        }
        serde_json::Value::String(s) => {
            out.push('"');
            out.push_str(&escape_nickel_string(s));
            out.push('"');
        }
        serde_json::Value::Array(arr) => emit_array(arr, out, indent),
        serde_json::Value::Object(obj) => emit_object(obj, out, indent),
    }
}

fn emit_array(arr: &[serde_json::Value], out: &mut String, indent: u32) {
    if arr.is_empty() {
        out.push_str("[]");
        return;
    }

    let inner = indent + 1;
    let pad = "  ".repeat(usize::try_from(inner).unwrap_or(0));
    let close_pad = "  ".repeat(usize::try_from(indent).unwrap_or(0));

    out.push_str("[\n");
    for (i, item) in arr.iter().enumerate() {
        out.push_str(&pad);
        emit_value(item, out, inner);
        if i < arr.len() - 1 {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str(&close_pad);
    out.push(']');
}

fn emit_object(obj: &serde_json::Map<String, serde_json::Value>, out: &mut String, indent: u32) {
    // Skip null values for cleaner output
    let entries: Vec<_> = obj.iter().filter(|(_, v)| !v.is_null()).collect();

    if entries.is_empty() {
        out.push_str("{}");
        return;
    }

    let inner = indent + 1;
    let pad = "  ".repeat(usize::try_from(inner).unwrap_or(0));
    let close_pad = "  ".repeat(usize::try_from(indent).unwrap_or(0));

    out.push_str("{\n");
    for (i, (key, value)) in entries.iter().enumerate() {
        out.push_str(&pad);
        emit_key(key, out);
        out.push_str(" = ");
        emit_value(value, out, inner);
        if i < entries.len() - 1 {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str(&close_pad);
    out.push('}');
}
