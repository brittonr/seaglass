#[test]
fn fingerprint_changes_when_script_changes() {
    let output = SteelOutputContract::Scalar(SteelScalarType::Integer);
    let lhs = SteelEvalRequest::new("(+ 1 2)", std::collections::BTreeMap::new(), output.clone());
    let rhs = SteelEvalRequest::new("(+ 1 3)", std::collections::BTreeMap::new(), output);

    assert_ne!(lhs.fingerprint(), rhs.fingerprint());
}

#[test]
fn fingerprint_is_independent_of_row_column_insertion_order() {
    let mut lhs_columns = std::collections::BTreeMap::new();
    lhs_columns.insert("b".to_owned(), SteelScalarType::String);
    lhs_columns.insert("a".to_owned(), SteelScalarType::Integer);

    let mut rhs_columns = std::collections::BTreeMap::new();
    rhs_columns.insert("a".to_owned(), SteelScalarType::Integer);
    rhs_columns.insert("b".to_owned(), SteelScalarType::String);

    let lhs = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Row(lhs_columns),
    );
    let rhs = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Row(rhs_columns),
    );

    assert_eq!(lhs.fingerprint(), rhs.fingerprint());
}

#[test]
fn defaults_are_bounded() {
    let options = SteelEvalOptions::default();

    assert_eq!(options.max_script_bytes, DEFAULT_MAX_SCRIPT_BYTES);
    assert_eq!(options.max_input_rows, DEFAULT_MAX_INPUT_ROWS);
    assert_eq!(options.max_output_rows, DEFAULT_MAX_OUTPUT_ROWS);
    assert_eq!(options.max_value_depth, DEFAULT_MAX_VALUE_DEPTH);
    assert_eq!(options.prelude_version, DEFAULT_PRELUDE_VERSION);
}

#[test]
fn validation_accepts_bounded_pure_request() {
    let mut inputs = std::collections::BTreeMap::new();
    inputs.insert("amount".to_owned(), SteelValue::Integer(42));
    let request = SteelEvalRequest::new(
        "(+ amount 1)",
        inputs,
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert!(request.validate().is_ok());
}

#[test]
fn literal_owner_renders_escaped_string_without_vm_feature() {
    let rendered = literal_owner::steel_literal(&SteelValue::String("a \"quote\"".to_owned()))
        .expect("string literal should render");

    assert_eq!(rendered, "\"a \\\"quote\\\"\"");
}

#[test]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the rejection test must inspect every boundary error variant"
    )
)]
fn literal_owner_rejects_non_finite_float_without_vm_feature() {
    let error = literal_owner::steel_literal(&SteelValue::Float(f64::NAN))
        .expect_err("non-finite float should fail closed");

    match error {
        SteelBoundaryError::Diagnostic(diagnostic) => {
            assert_eq!(diagnostic.kind, SteelDiagnosticKind::Type);
        }
    }
}

#[test]
fn output_contract_shape_is_model_only() {
    let scalar = SteelOutputContract::Scalar(SteelScalarType::Integer);
    let mut row_columns = std::collections::BTreeMap::new();
    row_columns.insert("answer".to_owned(), SteelScalarType::Integer);
    let row = SteelOutputContract::Row(row_columns.clone());
    let table = SteelOutputContract::Table(row_columns);

    assert_eq!(scalar.shape(), SteelOutputShape::Scalar);
    assert_eq!(row.shape(), SteelOutputShape::Row);
    assert_eq!(table.shape(), SteelOutputShape::Table);
}

#[test]
fn validation_rejects_oversized_script() {
    let mut request = SteelEvalRequest::new(
        "abcdef",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::String),
    );
    request.options.max_script_bytes = 5;

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::Budget);
}

#[test]
fn validation_rejects_forbidden_host_capability() {
    let request = SteelEvalRequest::new(
        r#"(create-directory! "tmp")"#,
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Null),
    );

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::ForbiddenCapability);
}

#[test]
fn validation_rejects_unsupported_prelude_version() {
    let mut request = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );
    request.options.prelude_version = "ambient-v0".to_owned();

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::UnsupportedPolicy);
}

#[test]
fn transformation_spec_fingerprint_includes_id_and_request() {
    let request = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    let original = SteelTransformationSpec::new("steel_add", request.clone());
    let same = SteelTransformationSpec::new("steel_add", request);
    let renamed = SteelTransformationSpec::new(
        "steel_other",
        SteelEvalRequest::new(
            "(+ 1 2)",
            std::collections::BTreeMap::new(),
            SteelOutputContract::Scalar(SteelScalarType::Integer),
        ),
    );

    assert_eq!(original.fingerprint(), same.fingerprint());
    assert_ne!(original.fingerprint(), renamed.fingerprint());
    assert!(original.validate().is_ok());
}

#[test]
fn transformation_spec_rejects_invalid_ids() {
    let request = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );
    let spec = SteelTransformationSpec::new("not valid", request);

    assert_diagnostic_kind(spec.validate(), SteelDiagnosticKind::Type);
}

#[test]
fn validation_rejects_empty_row_output_contract() {
    let request = SteelEvalRequest::new(
        "(hash)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Row(std::collections::BTreeMap::new()),
    );

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::Type);
}

#[test]
fn validation_rejects_nested_input_over_depth_budget() {
    let mut inputs = std::collections::BTreeMap::new();
    inputs.insert(
        "nested".to_owned(),
        SteelValue::List(vec![SteelValue::List(vec![SteelValue::Integer(1)])]),
    );
    let mut request = SteelEvalRequest::new(
        "nested",
        inputs,
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );
    request.options.max_value_depth = 1;

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::Budget);
}
