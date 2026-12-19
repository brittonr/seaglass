#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod first;
mod fourth;
mod second;
mod third;

const EXPECTED_ROW_COUNT: usize = 2;
const EXPECTED_SOURCE_COUNT: usize = 2;
const EXPECTED_TRANSFORM_COUNT: usize = 1;
const EXPECTED_SINK_COUNT: usize = 2;
const EXPECTED_DIAGNOSTIC_COUNT: usize = 2;
const SINGLE_ROW_LIMIT: u64 = 1;

fn assert_transform_diagnostics(
    transform_receipt: &seaglass_pipeline::executor::provider_receipts::ProviderTransformReceipt,
) {
    assert_eq!(transform_receipt.provider, first::PROVIDER_NAME);
    assert_eq!(transform_receipt.operation, "score_rows");
    assert_eq!(transform_receipt.status, "succeeded");
    assert_eq!(
        transform_receipt.diagnostics.len(),
        EXPECTED_DIAGNOSTIC_COUNT
    );

    let safe_diag = &transform_receipt.diagnostics[0];
    assert_eq!(safe_diag.row_index, Some(1));
    assert_eq!(safe_diag.column.as_deref(), Some("dept_name"));
    assert_eq!(safe_diag.rule_id.as_deref(), Some("RULE-DEPT-02"));
    assert_eq!(
        safe_diag.fix_hint.as_deref(),
        Some("confirm cost center mapping")
    );

    let canary_diag = &transform_receipt.diagnostics[1];
    assert_eq!(canary_diag.row_index, Some(0));
    assert_eq!(
        canary_diag.message,
        seaglass_pipeline::executor::audit_receipt::REDACTED_DIAGNOSTIC
    );
    assert_eq!(
        canary_diag.column.as_deref(),
        Some(seaglass_pipeline::executor::audit_receipt::REDACTED_DIAGNOSTIC)
    );
    assert_eq!(
        canary_diag.fix_hint.as_deref(),
        Some(seaglass_pipeline::executor::audit_receipt::REDACTED_DIAGNOSTIC)
    );
}

fn assert_canonical_receipt_roundtrip(
    receipt: &seaglass_pipeline::executor::audit_receipt::ExecutionReceipt,
) -> Result<(), Box<dyn std::error::Error>> {
    let receipt_json = serde_json::to_string(receipt)?;
    for forbidden in [
        "super-secret-canary-value",
        "/home/operator/private.csv",
        "never-leak-this",
    ] {
        assert!(
            !receipt_json.contains(forbidden),
            "audit receipt leaked forbidden string {forbidden}: {receipt_json}"
        );
    }

    let limits = seaglass_preserves::PreservesLimits::standard();
    let canonical = seaglass_pipeline::executor::audit_receipt::canonicalize_execution_receipt(
        receipt, limits,
    )?;
    let decoded = seaglass_pipeline::executor::audit_receipt::decode_canonical_execution_receipt(
        &canonical.packed_bytes,
        limits,
    )?;
    assert_eq!(&decoded, receipt);
    Ok(())
}

#[test]
fn arrow_ipc_multi_source_provider_transform_multi_sink_and_cell_diagnostics(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pipeline = third::build_fixture_pipeline()?;
    let options = third::timestamped_options(first::TestFixtureHost::default())?;
    let result = seaglass_pipeline::executor::execute_pipeline_with_failure_receipt(
        &mut pipeline,
        None,
        options,
    )?;

    assert_eq!(result.output.height(), EXPECTED_ROW_COUNT);
    assert_eq!(
        result.output.get_column_names_owned(),
        vec!["id", "dept_name", "verdict"]
    );
    assert_eq!(result.receipt.provider_sources.len(), EXPECTED_SOURCE_COUNT);
    assert_eq!(
        result.receipt.provider_transforms.len(),
        EXPECTED_TRANSFORM_COUNT
    );
    assert_eq!(result.receipt.provider_sinks.len(), EXPECTED_SINK_COUNT);

    assert_transform_diagnostics(&result.receipt.provider_transforms[0]);
    assert_canonical_receipt_roundtrip(&result.receipt)?;
    Ok(())
}

#[test]
fn failed_provider_transform_preserves_cell_diagnostics_in_failure_receipt(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pipeline = third::build_fixture_pipeline()?;
    let host = first::TestFixtureHost {
        should_fail_transform: true,
        ..first::TestFixtureHost::default()
    };
    let options = third::timestamped_options(host)?;
    let Err(err) = seaglass_pipeline::executor::execute_pipeline_with_failure_receipt(
        &mut pipeline,
        None,
        options,
    ) else {
        return Err("failed transform must abort execution".into());
    };
    let seaglass_pipeline::executor::ExecutionFailureReceiptError::Failure(failure) = err else {
        return Err(format!("expected Failure receipt, got {err:?}").into());
    };
    assert_eq!(failure.receipt.failed_phase, "execution");
    assert_eq!(
        failure.receipt.provider_sources.len(),
        EXPECTED_SOURCE_COUNT
    );
    assert_eq!(
        failure.receipt.provider_transforms.len(),
        EXPECTED_TRANSFORM_COUNT
    );
    assert_eq!(failure.receipt.provider_transforms[0].status, "failed");
    assert_eq!(
        failure.receipt.provider_transforms[0].diagnostics[0].row_index,
        Some(1)
    );
    assert_eq!(
        failure.receipt.provider_transforms[0].diagnostics[0]
            .rule_id
            .as_deref(),
        Some("RULE-DEPT-02")
    );
    Ok(())
}

#[test]
fn table_schema_mismatch_and_corrupt_arrow_ipc_fail_closed(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pipeline = third::build_fixture_pipeline()?;
    let schema_host = first::TestFixtureHost {
        strict_sink_schema: Some(seaglass_registry_model::TableSchema {
            fields: vec![seaglass_registry_model::FieldSchema {
                name: "missing_required_col".to_string(),
                data_type: seaglass_registry_model::AbiDataType::Utf8,
                nullable: false,
            }],
        }),
        ..first::TestFixtureHost::default()
    };
    let schema_options = third::timestamped_options(schema_host)?;
    let Err(err) = seaglass_pipeline::executor::execute_pipeline_with_failure_receipt(
        &mut pipeline,
        None,
        schema_options,
    ) else {
        return Err("sink schema mismatch must fail closed".into());
    };
    assert!(
        err.to_string().contains("missing_required_col"),
        "expected missing column diagnostic, got: {err}"
    );

    let mut pipeline2 = third::build_fixture_pipeline()?;
    let magic_host = first::TestFixtureHost {
        should_corrupt_source_magic: true,
        ..first::TestFixtureHost::default()
    };
    let magic_options = third::timestamped_options(magic_host)?;
    let Err(err2) = seaglass_pipeline::executor::execute_pipeline_with_failure_receipt(
        &mut pipeline2,
        None,
        magic_options,
    ) else {
        return Err("corrupt Arrow IPC magic must fail closed".into());
    };
    assert!(
        err2.to_string().contains("ARROW1"),
        "expected ARROW1 magic failure, got: {err2}"
    );

    let mut pipeline3 = third::build_fixture_pipeline()?;
    let row_host = first::TestFixtureHost {
        max_rows: SINGLE_ROW_LIMIT,
        ..first::TestFixtureHost::default()
    };
    let row_options = third::timestamped_options(row_host)?;
    let Err(err3) = seaglass_pipeline::executor::execute_pipeline_with_failure_receipt(
        &mut pipeline3,
        None,
        row_options,
    ) else {
        return Err("Arrow IPC exceeding max_rows must fail closed".into());
    };
    let message = err3.to_string();
    let has_row_limit_hint = message.contains("max_rows") || message.contains("exceed");
    assert!(
        has_row_limit_hint,
        "expected row limit failure, got: {message}"
    );
    Ok(())
}
