#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for the function registry — metadata for autocomplete/documentation

#[test]
fn all_functions_returns_nonempty() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    assert!(!fns.is_empty(), "function registry should not be empty");
}

#[test]
fn contains_null_checks() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    assert!(fns.contains_key("is_null"));
    assert!(fns.contains_key("is_not_null"));
}

#[test]
fn contains_list_reducer_and_cross_product_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in ["list_reduce", "array_reduce", "reduce", "list_cross_product"] {
        assert!(fns.contains_key(name), "{name}");
    }
}

#[test]
fn contains_string_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in [
        "length",
        "char_length",
        "len",
        "upper",
        "lower",
        "trim",
        "replace",
        "substring",
        "substr",
        "concat",
        "concat_ws",
        "position",
        "list_join",
        "list_len",
        "list_get",
        "list_contains",
        "list_sort",
        "list_head",
        "list_tail",
        "list_drop_nulls",
        "list_slice",
        "list_sum",
        "list_mean",
        "list_min",
        "list_max",
        "list_median",
        "list_std",
        "list_var",
        "list_first",
        "list_last",
        "list_arg_min",
        "list_arg_max",
        "list_unique",
        "list_union",
        "list_intersect",
        "list_difference",
        "list_append",
        "list_prepend",
        "array_append",
        "array_prepend",
        "list_bool_and",
        "list_bool_or",
    ] {
        assert!(fns.contains_key(name), "missing string function: {name}");
    }
}

#[test]
fn contains_aggregate_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in [
        "count", "sum", "avg", "min", "max", "stddev", "stddev_pop", "median", "variance",
        "var_pop", "string_agg", "array_agg",
    ] {
        assert!(fns.contains_key(name), "missing aggregate function: {name}");
    }
}

#[test]
fn contains_date_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in ["year", "month", "day", "hour", "now", "date_trunc", "strftime"] {
        assert!(fns.contains_key(name), "missing date function: {name}");
    }
}

#[test]
fn contains_math_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in [
        "abs", "round", "floor", "ceil", "ceiling", "sqrt", "pow", "ln", "log10", "log2",
        "greatest", "least",
    ] {
        assert!(fns.contains_key(name), "missing math function: {name}");
    }
}

#[test]
fn contains_conditional_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in ["coalesce", "if", "nullif"] {
        assert!(
            fns.contains_key(name),
            "missing conditional function: {name}"
        );
    }
}

#[test]
fn contains_validation_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in ["is_email", "is_phone", "is_url", "is_uuid", "is_numeric"] {
        assert!(
            fns.contains_key(name),
            "missing validation function: {name}"
        );
    }
}

#[test]
fn contains_pattern_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in [
        "regex_match", "regex_replace", "regex_extract_all", "regex_count", "fuzzy_match",
        "levenshtein",
    ] {
        assert!(fns.contains_key(name), "missing pattern function: {name}");
    }
}

#[test]
fn contains_window_functions() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    for name in ["row_number", "rank", "lag", "lead", "cum_sum", "first_value", "nth_value"] {
        assert!(fns.contains_key(name), "missing window function: {name}");
    }
}

#[test]
fn function_signature_has_name() {
    let fns = seaglass_sql::engine::function_registry::all_functions();
    let upper = &fns["upper"];
    assert_eq!(upper.name, "upper");
    assert_eq!(upper.arg_count, 1);
    assert!(!upper.description.is_empty());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn no_duplicate_entries() {
    // HashMap inherently deduplicates, but check count is stable
    let fns = seaglass_sql::engine::function_registry::all_functions();
    // Should have a reasonable number of functions (not 0, not thousands)
    assert!(fns.len() > 50, "expected >50 functions, got {}", fns.len());
    assert!(
        fns.len() < 1024,
        "expected <1024 functions, got {}",
        fns.len()
    );
}
