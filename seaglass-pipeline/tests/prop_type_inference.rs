#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_pipeline::type_inference::InferredType;

// ── Generators ──────────────────────────────────────────────────────

fn inferred_type_gen() -> impl hegel::Generator<InferredType> {
    sampled_from(vec![
        InferredType::String,
        InferredType::Integer,
        InferredType::Float,
        InferredType::Boolean,
        InferredType::Date,
        InferredType::Datetime,
        InferredType::Any,
    ])
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn can_convert_to_is_reflexive(tc: TestCase) {
    let t = tc.draw(inferred_type_gen());
    assert!(
        t.can_convert_to(&t),
        "{t:?} should be convertible to itself"
    );
}

#[hegel::test]
fn any_converts_to_everything(tc: TestCase) {
    let target = tc.draw(inferred_type_gen());
    assert!(
        InferredType::Any.can_convert_to(&target),
        "Any should convert to {target:?}"
    );
}

#[hegel::test]
fn everything_converts_to_any(tc: TestCase) {
    let source = tc.draw(inferred_type_gen());
    assert!(
        source.can_convert_to(&InferredType::Any),
        "{source:?} should convert to Any"
    );
}

#[hegel::test]
fn string_converts_to_everything(tc: TestCase) {
    let target = tc.draw(inferred_type_gen());
    assert!(
        InferredType::String.can_convert_to(&target),
        "String should convert to {target:?}"
    );
}

#[hegel::test]
fn integer_and_float_interconvert(tc: TestCase) {
    let is_integer_to_float = tc.draw(booleans());
    if is_integer_to_float {
        assert!(InferredType::Integer.can_convert_to(&InferredType::Float));
    } else {
        assert!(InferredType::Float.can_convert_to(&InferredType::Integer));
    }
}

#[hegel::test]
fn date_datetime_interconvert(tc: TestCase) {
    let is_date_to_datetime = tc.draw(booleans());
    if is_date_to_datetime {
        assert!(InferredType::Date.can_convert_to(&InferredType::Datetime));
    } else {
        assert!(InferredType::Datetime.can_convert_to(&InferredType::Date));
    }
}

#[hegel::test]
fn to_polars_type_roundtrip_consistency(tc: TestCase) {
    let t = tc.draw(inferred_type_gen());
    let polars_type = t.to_polars_type();

    match &t {
        InferredType::Any => {
            assert!(polars_type.is_none(), "Any should map to None polars type");
        }
        _ => {
            assert!(polars_type.is_some(), "{t:?} should map to a polars type");
        }
    }
}

#[hegel::test]
fn numeric_types_convert_to_string(tc: TestCase) {
    let numeric = tc.draw(sampled_from(vec![
        InferredType::Integer,
        InferredType::Float,
    ]));
    assert!(
        numeric.can_convert_to(&InferredType::String),
        "{numeric:?} should convert to String"
    );
}

#[hegel::test]
fn boolean_converts_to_string(_tc: TestCase) {
    assert!(InferredType::Boolean.can_convert_to(&InferredType::String));
}

#[hegel::test]
fn temporal_types_convert_to_string(tc: TestCase) {
    let temporal = tc.draw(sampled_from(vec![
        InferredType::Date,
        InferredType::Datetime,
    ]));
    assert!(
        temporal.can_convert_to(&InferredType::String),
        "{temporal:?} should convert to String"
    );
}

#[hegel::test]
fn boolean_cannot_convert_to_numeric(tc: TestCase) {
    let numeric = tc.draw(sampled_from(vec![
        InferredType::Integer,
        InferredType::Float,
    ]));
    assert!(
        !InferredType::Boolean.can_convert_to(&numeric),
        "Boolean should NOT convert to {numeric:?}"
    );
}

#[hegel::test]
fn boolean_cannot_convert_to_temporal(tc: TestCase) {
    let temporal = tc.draw(sampled_from(vec![
        InferredType::Date,
        InferredType::Datetime,
    ]));
    assert!(
        !InferredType::Boolean.can_convert_to(&temporal),
        "Boolean should NOT convert to {temporal:?}"
    );
}

#[hegel::test]
fn numeric_cannot_convert_to_temporal(tc: TestCase) {
    let numeric = tc.draw(sampled_from(vec![
        InferredType::Integer,
        InferredType::Float,
    ]));
    let temporal = tc.draw(sampled_from(vec![
        InferredType::Date,
        InferredType::Datetime,
    ]));
    assert!(
        !numeric.can_convert_to(&temporal),
        "{numeric:?} should NOT convert to {temporal:?}"
    );
}

#[hegel::test]
fn numeric_cannot_convert_to_boolean(tc: TestCase) {
    let numeric = tc.draw(sampled_from(vec![
        InferredType::Integer,
        InferredType::Float,
    ]));
    assert!(
        !numeric.can_convert_to(&InferredType::Boolean),
        "{numeric:?} should NOT convert to Boolean"
    );
}
