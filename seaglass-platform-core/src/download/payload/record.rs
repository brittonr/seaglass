//! In-place CSV record encoding for download payloads.

use super::escape_csv_formula_field;

const LINE_ENDING: &str = "\r\n";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "CSV planner appends in place to one owned buffer and consumes the existing owned-field schema"
    )
)]
pub(super) fn append(output: &mut String, fields: &[String]) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        append_field(output, field);
    }
    output.push_str(LINE_ENDING);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "CSV planner mutates one owned output buffer to avoid per-field intermediate allocations"
    )
)]
fn append_field(output: &mut String, field: &str) {
    let hardened = escape_csv_formula_field(field);
    let needs_quotes = hardened
        .chars()
        .any(|character| matches!(character, ',' | '"' | '\r' | '\n'));

    if needs_quotes {
        output.push('"');
    }
    for character in hardened.chars() {
        if character == '"' {
            output.push('"');
        }
        output.push(character);
    }
    if needs_quotes {
        output.push('"');
    }
}
