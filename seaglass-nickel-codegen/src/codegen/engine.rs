mod value;

macro_rules! pushln {
    ($output:expr $(,)?) => {{
        $output.push('\n');
    }};
    ($output:expr, $($arg:tt)*) => {{
        $output.push_str(&format!($($arg)*));
        $output.push('\n');
    }};
}

/// Minimal append-only sink used by generated-code emitters.
pub trait CodegenOutput {
    fn push(&mut self, character: char);
    fn push_str(&mut self, text: &str);
}

impl CodegenOutput for String {
    fn push(&mut self, character: char) {
        String::push(self, character);
    }

    fn push_str(&mut self, text: &str) {
        String::push_str(self, text);
    }
}

/// How to format a constant in the generated Rust source.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum OutputType {
    /// `pub const X: &str = "value";`
    Str,
    /// `pub const X: i32 = N;`
    I32,
    /// `pub const X: &str = "Npx"; pub const X_VALUE: i32 = N;`
    I32WithStr,
    /// `pub const X: f64 = N.N;`
    F64,
    /// `pub const X: f32 = N.N;`
    F32,
    /// `pub const X: usize = N;`
    Usize,
    /// `pub const X: u32 = N;`
    U32,
    /// `pub const X: u64 = N;`
    U64,
    /// `pub const X: char = 'c';`
    Char,
}

/// A single constant to emit, with its JSON path and output format.
pub struct ConstField {
    pub const_name: &'static str,
    pub json_path: &'static [&'static str],
    pub output_type: OutputType,
    pub doc: Option<&'static str>,
    pub cfg_attr: Option<&'static str>,
}

/// Resolve a nested JSON path like `["ui", "background", "base"]`.
pub fn json_get<'a>(data: &'a serde_json::Value, path: &[&str]) -> &'a serde_json::Value {
    let mut v = data;
    for key in path {
        v = &v[*key];
    }
    v
}

fn field_context(field: &ConstField) -> String {
    format!("{} ({})", field.const_name, field.json_path.join("."))
}

pub fn rust_string_literal(value: &str) -> String {
    match serde_json::to_string(value) {
        Ok(literal) => literal,
        Err(error) => {
            eprintln!("seaglass-codegen: render Rust string literal: {error}");
            std::process::exit(1);
        }
    }
}

const DECIMAL_GROUP_SIZE: usize = 3;

pub fn integer_literal(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let digit_count = digits.len();
    let mut literal = String::new();

    if number.is_negative() {
        literal.push('-');
    }

    for (index, digit) in digits.chars().enumerate() {
        let digits_remaining = digit_count.saturating_sub(index);
        let needs_separator = index > 0 && digits_remaining % DECIMAL_GROUP_SIZE == 0;
        if needs_separator {
            literal.push('_');
        }
        literal.push(digit);
    }

    literal
}

/// Emit a single constant declaration.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new output types must fail compilation until their exact Rust emission is defined"
    )
)]
pub fn emit_const(field: &ConstField, data: &serde_json::Value, out: &mut impl CodegenOutput) {
    debug_assert!(
        !field.const_name.is_empty(),
        "constant name should not be empty"
    );
    debug_assert!(!field.json_path.is_empty(), "json path should not be empty");
    let val = json_get(data, field.json_path);
    let context = field_context(field);

    if let Some(doc) = field.doc {
        pushln!(out, "/// {doc}");
    }
    if let Some(cfg) = field.cfg_attr {
        pushln!(out, "#[cfg({cfg})]");
    }

    match field.output_type {
        OutputType::Str => {
            let string = value::as_str_or_exit(val, &context);
            let literal = rust_string_literal(string);
            pushln!(out, "pub const {}: &str = {literal};", field.const_name);
        }
        OutputType::I32 => {
            let number = value::as_i64_or_exit(val, &context);
            let literal = integer_literal(number);
            pushln!(out, "pub const {}: i32 = {literal};", field.const_name);
        }
        OutputType::I32WithStr => {
            let number = value::as_i64_or_exit(val, &context);
            let literal = integer_literal(number);
            pushln!(
                out,
                "pub const {}: &str = \"{number}px\";",
                field.const_name
            );
            pushln!(
                out,
                "pub const {}_VALUE: i32 = {literal};",
                field.const_name
            );
        }
        OutputType::F64 => {
            let number = value::as_f64_or_exit(val, &context);
            pushln!(out, "pub const {}: f64 = {};", field.const_name, ff(number));
        }
        OutputType::F32 => {
            let number = value::as_f64_or_exit(val, &context);
            pushln!(out, "pub const {}: f32 = {};", field.const_name, ff(number));
        }
        OutputType::Usize => {
            let number = value::as_i64_or_exit(val, &context);
            let literal = integer_literal(number);
            pushln!(out, "pub const {}: usize = {literal};", field.const_name);
        }
        OutputType::U32 => {
            let number = value::as_i64_or_exit(val, &context);
            let literal = integer_literal(number);
            pushln!(out, "pub const {}: u32 = {literal};", field.const_name);
        }
        OutputType::U64 => {
            let number = value::as_i64_or_exit(val, &context);
            let literal = integer_literal(number);
            pushln!(out, "pub const {}: u64 = {literal};", field.const_name);
        }
        OutputType::Char => {
            let string = value::as_str_or_exit(val, &context);
            let escaped = string.replace('\\', "\\\\").replace('\'', "\\'");
            pushln!(out, "pub const {}: char = '{escaped}';", field.const_name);
        }
    }
}

/// Emit a group of constants with optional section comment.
pub fn emit_group(
    fields: &[ConstField],
    data: &serde_json::Value,
    out: &mut impl CodegenOutput,
    comment: Option<&str>,
) {
    if let Some(c) = comment {
        pushln!(out, "// {c}");
    }
    for field in fields {
        emit_const(field, data, out);
    }
    pushln!(out);
}

/// Emit multiple (const_name, json_key) pairs from the same parent path as &str constants.
pub fn emit_str_pairs(
    pairs: &[(&str, &str)],
    data: &serde_json::Value,
    parent: &[&str],
    out: &mut impl CodegenOutput,
) {
    let parent_val = json_get(data, parent);
    for (const_name, key) in pairs {
        let context = format!("{const_name} ({}.{key})", parent.join("."));
        let string = value::as_str_or_exit(&parent_val[*key], &context);
        let literal = rust_string_literal(string);
        pushln!(out, "pub const {const_name}: &str = {literal};");
    }
}

/// Emit multiple (const_name, json_key) pairs from the same parent path as integer constants.
pub fn emit_int_pairs(
    pairs: &[(&str, &str)],
    data: &serde_json::Value,
    parent: &[&str],
    out: &mut impl CodegenOutput,
    ty: &str,
) {
    let parent_val = json_get(data, parent);
    for (const_name, key) in pairs {
        let context = format!("{const_name} ({}.{key})", parent.join("."));
        let number = value::as_i64_or_exit(&parent_val[*key], &context);
        let literal = integer_literal(number);
        pushln!(out, "pub const {const_name}: {ty} = {literal};");
    }
}

/// Emit multiple (const_name, json_key) pairs with both &str (px) and i32 _VALUE forms.
pub fn emit_px_pairs(
    pairs: &[(&str, &str)],
    data: &serde_json::Value,
    parent: &[&str],
    out: &mut impl CodegenOutput,
) {
    let parent_val = json_get(data, parent);
    for (const_name, key) in pairs {
        let context = format!("{const_name} ({}.{key})", parent.join("."));
        let number = value::as_i64_or_exit(&parent_val[*key], &context);
        let literal = integer_literal(number);
        pushln!(out, "pub const {const_name}: &str = \"{number}px\";");
        pushln!(out, "pub const {const_name}_VALUE: i32 = {literal};");
    }
}

/// Format f64 so 40.0 stays "40.0" and 0.8 stays "0.8".
pub fn ff(val: f64) -> String {
    let s = format!("{val}");
    if s.contains('.') {
        s
    } else {
        format!("{s}.0")
    }
}
