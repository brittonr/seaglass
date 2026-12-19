use super::super::*;
use super::sample_provider_receipt;
use seaglass_registry_model::{ExecutionMode, ExecutionReceiptStatus};

#[test]
fn projects_safe_and_redacted_idempotency_and_transaction_fields_with_none_omission() {
    let digest = "c".repeat(64);
    let legacy_none = project_provider_sink_receipt(&sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockValidator:verdict"),
        Some(&digest),
        vec![],
    ));
    let none_json = serde_json::to_string(&legacy_none).expect("serialize none receipt");
    assert!(
        !none_json.contains("idempotency_key") && !none_json.contains("transaction_ref"),
        "None idempotency_key/transaction_ref must be omitted: {none_json}"
    );
    let decoded_legacy: ProviderSinkReceipt =
        serde_json::from_str(&none_json).expect("deserialize legacy receipt without fields");
    assert_eq!(decoded_legacy, legacy_none);

    let mut safe_raw = sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockPromoter:batch"),
        Some(&digest),
        vec![],
    );
    safe_raw.idempotency_key = Some("idem-batch-2026-08-15-001".to_string());
    safe_raw.transaction_ref = Some("txn:promotion:2026-08-15:001".to_string());
    let safe = project_provider_sink_receipt(&safe_raw);
    assert_eq!(
        safe.idempotency_key.as_deref(),
        Some("idem-batch-2026-08-15-001")
    );
    assert_eq!(
        safe.transaction_ref.as_deref(),
        Some("txn:promotion:2026-08-15:001")
    );

    let cases = [
        (
            "Bearer super-secret-jwt-999",
            "/home/operator/.secrets/txn.json",
        ),
        (
            "alice@tenant.example",
            "https://bob:pw123@internal.example/tx/1",
        ),
        ("my-secret-key-42", "api_key_live_98765"),
        ("password=hunter2", "token=tok_live_xyz"),
    ];
    for (raw_idem, raw_txn) in cases {
        let mut unsafe_raw = sample_provider_receipt(
            ExecutionMode::SinkWrite,
            ExecutionReceiptStatus::Succeeded,
            Some("redacted:MockPromoter:batch"),
            Some(&digest),
            vec![],
        );
        unsafe_raw.idempotency_key = Some(raw_idem.to_string());
        unsafe_raw.transaction_ref = Some(raw_txn.to_string());
        let projected = project_provider_sink_receipt(&unsafe_raw);
        let expected_idem = format!(
            "redacted:provider_idempotency:{}",
            blake3::hash(raw_idem.as_bytes()).to_hex()
        );
        let expected_txn = format!(
            "redacted:provider_transaction:{}",
            blake3::hash(raw_txn.as_bytes()).to_hex()
        );
        assert_eq!(
            projected.idempotency_key.as_deref(),
            Some(expected_idem.as_str())
        );
        assert_eq!(
            projected.transaction_ref.as_deref(),
            Some(expected_txn.as_str())
        );
        let serialized = serde_json::to_string(&projected).expect("serialize redacted");
        assert!(
            !serialized.contains(raw_idem),
            "leaked raw idem: {serialized}"
        );
        assert!(
            !serialized.contains(raw_txn),
            "leaked raw txn: {serialized}"
        );
    }
}

#[test]
fn streaming_telemetry_fields_are_v1_backwards_compatible_and_roundtrip() {
    let digest = "d".repeat(64);
    let mut source = project_provider_source_receipt(&sample_provider_receipt(
        ExecutionMode::SourceRead,
        ExecutionReceiptStatus::Succeeded,
        Some("redacted:MockSource:rows"),
        Some(&digest),
        vec![],
    ));
    let v1_json = serde_json::to_string(&source).expect("serialize v1 source receipt");
    assert!(!v1_json.contains("batches_processed"));
    assert!(!v1_json.contains("handoff_transport"));
    assert!(!v1_json.contains("projected_columns_count"));
    let decoded_v1: ProviderSourceReceipt =
        serde_json::from_str(&v1_json).expect("decode legacy source receipt");
    assert_eq!(decoded_v1, source);

    source.batches_processed = Some(4);
    source.handoff_transport = Some("memfd_sealed".to_string());
    source.projected_columns_count = Some(3);
    let telemetry_json = serde_json::to_string(&source).expect("serialize telemetry source");
    let decoded_source: ProviderSourceReceipt =
        serde_json::from_str(&telemetry_json).expect("decode telemetry source");
    assert_eq!(decoded_source.batches_processed, Some(4));
    assert_eq!(
        decoded_source.handoff_transport.as_deref(),
        Some("memfd_sealed")
    );
    assert_eq!(decoded_source.projected_columns_count, Some(3));

    let mut transform = project_provider_transform_receipt(&sample_provider_receipt(
        ExecutionMode::TransformExecute,
        ExecutionReceiptStatus::Succeeded,
        None,
        Some(&digest),
        vec![],
    ));
    transform.batches_processed = Some(2);
    transform.handoff_transport = Some("file_0600".to_string());
    transform.projected_columns_count = Some(5);
    let tx_json = serde_json::to_string(&transform).expect("serialize telemetry transform");
    let decoded_tx: ProviderTransformReceipt =
        serde_json::from_str(&tx_json).expect("decode telemetry transform");
    assert_eq!(decoded_tx, transform);

    let mut sink = project_provider_sink_receipt(&sample_provider_receipt(
        ExecutionMode::SinkWrite,
        ExecutionReceiptStatus::Succeeded,
        None,
        Some(&digest),
        vec![],
    ));
    sink.batches_processed = Some(6);
    sink.handoff_transport = Some("memfd_sealed".to_string());
    sink.projected_columns_count = Some(7);
    let sink_json = serde_json::to_string(&sink).expect("serialize telemetry sink");
    let decoded_sink: ProviderSinkReceipt =
        serde_json::from_str(&sink_json).expect("decode telemetry sink");
    assert_eq!(decoded_sink, sink);
}
