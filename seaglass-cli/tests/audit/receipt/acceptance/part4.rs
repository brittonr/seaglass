fn assert_replay_receipt_identity(receipt: &serde_json::Value) {
    assert_eq!(receipt["schema_version"], 1);
    assert_eq!(
        receipt["execution_timestamp"],
        NORMALIZED_EXECUTION_TIMESTAMP
    );
    assert!(receipt["run_id"].is_string());
    assert!(receipt["pipeline_digest"]["hex"].is_string());
    assert!(receipt["output_digest"]["hex"].is_string());
    assert_eq!(receipt["cache_hits"], 0);
    assert_eq!(receipt["cache_misses"], 0);
}
