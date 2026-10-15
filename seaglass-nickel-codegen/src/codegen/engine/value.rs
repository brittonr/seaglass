struct TypeErrorContext<'a> {
    context: &'a str,
    expected: &'a str,
    value: &'a serde_json::Value,
}

fn exit_with_type_error(error: TypeErrorContext<'_>) -> ! {
    eprintln!(
        "seaglass-codegen: expected {} for {}, got {}",
        error.expected, error.context, error.value
    );
    std::process::exit(1);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
pub(super) fn as_str_or_exit<'a>(value: &'a serde_json::Value, context: &str) -> &'a str {
    match value.as_str() {
        Some(string) => string,
        None => exit_with_type_error(TypeErrorContext {
            context,
            expected: "string",
            value,
        }),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON numeric access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
pub(super) fn as_i64_or_exit(value: &serde_json::Value, context: &str) -> i64 {
    match value.as_f64() {
        Some(number) => number as i64,
        None => exit_with_type_error(TypeErrorContext {
            context,
            expected: "number",
            value,
        }),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON numeric access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
pub(super) fn as_f64_or_exit(value: &serde_json::Value, context: &str) -> f64 {
    match value.as_f64() {
        Some(number) => number,
        None => exit_with_type_error(TypeErrorContext {
            context,
            expected: "number",
            value,
        }),
    }
}
