#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_viewmodel::display::input_validators::apply_numeric_bounds;

// ---------- apply_numeric_bounds properties ----------

#[hegel::test]
fn result_always_in_bounds_i32(tc: TestCase) {
    let value = tc.draw(integers::<i32>());
    let min = tc.draw(integers::<i32>().min_value(-1000).max_value(0));
    let max = tc.draw(integers::<i32>().min_value(0).max_value(1000));
    tc.assume(min <= max);

    let result = apply_numeric_bounds(value, Some(min), Some(max));

    assert!(
        result >= min,
        "result {result} < min {min} for value {value}"
    );
    assert!(
        result <= max,
        "result {result} > max {max} for value {value}"
    );
}

#[hegel::test]
fn result_always_in_bounds_f64(tc: TestCase) {
    let value = tc.draw(
        floats::<f64>()
            .min_value(-1e6)
            .max_value(1e6)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let min = tc.draw(
        floats::<f64>()
            .min_value(-1000.0)
            .max_value(0.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let max = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    tc.assume(min <= max);

    let result = apply_numeric_bounds(value, Some(min), Some(max));

    assert!(result >= min, "result {result} < min {min}");
    assert!(result <= max, "result {result} > max {max}");
}

#[hegel::test]
fn identity_when_in_range(tc: TestCase) {
    let min = tc.draw(integers::<i32>().min_value(-1000).max_value(-1));
    let max = tc.draw(integers::<i32>().min_value(1).max_value(1000));
    let value = tc.draw(integers::<i32>().min_value(min).max_value(max));

    let result = apply_numeric_bounds(value, Some(min), Some(max));

    assert_eq!(
        result, value,
        "in-range value {value} should be unchanged, got {result}"
    );
}

#[hegel::test]
fn idempotent(tc: TestCase) {
    let value = tc.draw(integers::<i32>());
    let min = tc.draw(integers::<i32>().min_value(-1000).max_value(0));
    let max = tc.draw(integers::<i32>().min_value(0).max_value(1000));
    tc.assume(min <= max);

    let once = apply_numeric_bounds(value, Some(min), Some(max));
    let twice = apply_numeric_bounds(once, Some(min), Some(max));

    assert_eq!(
        once, twice,
        "not idempotent: apply({value}) = {once}, apply({once}) = {twice}"
    );
}

#[hegel::test]
fn monotonic(tc: TestCase) {
    let x = tc.draw(integers::<i32>().min_value(-1000).max_value(1000));
    let y = tc.draw(integers::<i32>().min_value(-1000).max_value(1000));
    let min = tc.draw(integers::<i32>().min_value(-500).max_value(-1));
    let max = tc.draw(integers::<i32>().min_value(1).max_value(500));
    tc.assume(min <= max);

    let bx = apply_numeric_bounds(x, Some(min), Some(max));
    let by = apply_numeric_bounds(y, Some(min), Some(max));

    if x <= y {
        assert!(
            bx <= by,
            "not monotonic: x={x} <= y={y} but apply(x)={bx} > apply(y)={by}"
        );
    } else {
        assert!(
            bx >= by,
            "not monotonic: x={x} > y={y} but apply(x)={bx} < apply(y)={by}"
        );
    }
}

#[hegel::test]
fn min_only_clamps_low(tc: TestCase) {
    let value = tc.draw(integers::<i32>());
    let min = tc.draw(integers::<i32>().min_value(-1000).max_value(1000));

    let result = apply_numeric_bounds(value, Some(min), None);

    assert!(
        result >= min,
        "min-only: result {result} < min {min} for value {value}"
    );
}

#[hegel::test]
fn max_only_clamps_high(tc: TestCase) {
    let value = tc.draw(integers::<i32>());
    let max = tc.draw(integers::<i32>().min_value(-1000).max_value(1000));

    let result = apply_numeric_bounds(value, None, Some(max));

    assert!(
        result <= max,
        "max-only: result {result} > max {max} for value {value}"
    );
}

#[hegel::test]
fn no_bounds_identity(tc: TestCase) {
    let value = tc.draw(integers::<i32>());

    let result = apply_numeric_bounds(value, None::<i32>, None);

    assert_eq!(
        result, value,
        "no bounds: value {value} should be unchanged, got {result}"
    );
}
