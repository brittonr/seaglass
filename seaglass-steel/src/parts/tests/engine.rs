#[cfg(not(feature = "engine"))]
#[test]
fn evaluate_without_engine_feature_is_explicitly_unsupported() {
    let request = SteelEvalRequest::new(
        "(+ 1 2)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert_diagnostic_kind(
        evaluate_request(&request).map(|_| ()),
        SteelDiagnosticKind::UnsupportedPolicy,
    );
}

#[cfg(feature = "engine")]
#[test]
fn evaluates_scalar_script_with_explicit_input() {
    let mut inputs = std::collections::BTreeMap::new();
    inputs.insert("amount".to_owned(), SteelValue::Integer(41));
    let request = SteelEvalRequest::new(
        "(+ amount 1)",
        inputs,
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    let result = evaluate_request(&request).expect("scalar script should evaluate");

    assert_eq!(result.value, SteelValue::Integer(42));
    assert_eq!(result.metadata.script_fingerprint, request.fingerprint());
    assert!(result.metadata.diagnostics.is_empty());
}

#[cfg(feature = "engine")]
#[test]
fn evaluates_row_script_against_declared_columns() {
    let mut columns = std::collections::BTreeMap::new();
    columns.insert("answer".to_owned(), SteelScalarType::Integer);
    columns.insert("label".to_owned(), SteelScalarType::String);
    let request = SteelEvalRequest::new(
        r#"(list 42 "ok")"#,
        std::collections::BTreeMap::new(),
        SteelOutputContract::Row(columns),
    );

    let result = evaluate_request(&request).expect("row script should evaluate");

    let mut expected = std::collections::BTreeMap::new();
    expected.insert("answer".to_owned(), SteelValue::Integer(42));
    expected.insert("label".to_owned(), SteelValue::String("ok".to_owned()));
    assert_eq!(result.value, SteelValue::Row(expected));
}

#[cfg(feature = "engine")]
#[test]
fn evaluates_small_table_script_against_declared_columns() {
    let mut columns = std::collections::BTreeMap::new();
    columns.insert("id".to_owned(), SteelScalarType::Integer);
    let request = SteelEvalRequest::new(
        "(list (list 1) (list 2))",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Table(columns),
    );

    let result = evaluate_request(&request).expect("table script should evaluate");

    assert!(result.metadata.diagnostics.is_empty());
    assert_eq!(
        result.value,
        SteelValue::List(vec![
            SteelValue::Row(std::collections::BTreeMap::from([(
                "id".to_owned(),
                SteelValue::Integer(1)
            )])),
            SteelValue::Row(std::collections::BTreeMap::from([(
                "id".to_owned(),
                SteelValue::Integer(2)
            )])),
        ])
    );
}

#[cfg(feature = "engine")]
#[test]
fn evaluator_reports_parse_errors() {
    let request = SteelEvalRequest::new(
        "(+ 1",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert_diagnostic_kind(
        evaluate_request(&request).map(|_| ()),
        SteelDiagnosticKind::Parse,
    );
}

#[cfg(feature = "engine")]
#[test]
fn evaluator_reports_output_type_errors() {
    let request = SteelEvalRequest::new(
        "\"not an integer\"",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert_diagnostic_kind(
        evaluate_request(&request).map(|_| ()),
        SteelDiagnosticKind::Type,
    );
}

#[test]
fn validation_rejects_forbidden_imports_before_eval() {
    let request = SteelEvalRequest::new(
        "(require-builtin steel/process)",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::ForbiddenCapability);
}

#[test]
fn validation_rejects_unbudgeted_loop_forms() {
    let request = SteelEvalRequest::new(
        "(let loop ((n 0)) (loop (+ n 1)))",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Scalar(SteelScalarType::Integer),
    );

    assert_diagnostic_kind(request.validate(), SteelDiagnosticKind::Budget);
}

#[cfg(feature = "engine")]
#[test]
fn evaluator_rejects_oversized_outputs() {
    let mut columns = std::collections::BTreeMap::new();
    columns.insert("id".to_owned(), SteelScalarType::Integer);
    let mut request = SteelEvalRequest::new(
        "(list (list 1) (list 2))",
        std::collections::BTreeMap::new(),
        SteelOutputContract::Table(columns),
    );
    request.options.max_output_rows = 1;

    assert_diagnostic_kind(
        evaluate_request(&request).map(|_| ()),
        SteelDiagnosticKind::Budget,
    );
}

fn assert_diagnostic_kind(result: Result<(), SteelBoundaryError>, kind: SteelDiagnosticKind) {
    match result {
        Err(SteelBoundaryError::Diagnostic(diagnostic)) => assert_eq!(diagnostic.kind, kind),
        Ok(()) => panic!("expected diagnostic error"),
    }
}
