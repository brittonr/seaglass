// Sink denial tests: authority, limits, and shape refusals happen before any describe or write.

fn deny_sink(request: SinkRequest) -> String {
    let provider = provider(FakeMysqlClient::default());
    let reason = denied_reason(provider.sink(&request));
    assert!(
        provider.client.calls.borrow().is_empty(),
        "a denied sink must not reach the client"
    );
    assert!(!reason.contains(TEST_SECRET), "denial must not echo a secret");
    reason
}

fn payload() -> DataPlanePayload {
    frame_payload(
        &mut polars::prelude::df! {
            "id" => [1_i64],
            "name" => ["ada"],
        }
        .expect("payload frame"),
    )
}

#[test]
fn write_modes_outside_the_policy_are_refused() {
    let reason = deny_sink(sink_request("upsert", payload()));
    assert!(reason.contains("write_mode"), "unexpected diagnostic: {reason}");
}

#[test]
fn sink_requests_need_sink_write_network_credential_and_transactional_authority() {
    for missing in [
        ProviderCapability::SinkWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
        ProviderCapability::TransactionalWrite,
    ] {
        let mut request = sink_request(MYSQL_WRITE_APPEND, payload());
        request.allowed_capabilities.retain(|capability| *capability != missing);
        let reason = deny_sink(request);
        assert!(
            reason.contains("capabilit"),
            "missing {missing:?} should be named: {reason}"
        );
    }
}

#[test]
fn unapproved_sink_tables_and_raw_credentials_are_refused() {
    let mut request = sink_request(MYSQL_WRITE_APPEND, payload());
    request
        .params
        .insert(MYSQL_TABLE_PARAM.to_string(), param("salaries"));
    let reason = deny_sink(request);
    assert!(reason.contains("table") || reason.contains("allowed"), "unexpected diagnostic: {reason}");

    let mut with_password = sink_request(MYSQL_WRITE_APPEND, payload());
    with_password
        .params
        .insert("password".to_string(), param(TEST_SECRET));
    let reason = deny_sink(with_password);
    assert!(!reason.contains(TEST_SECRET));
}

#[test]
fn payloads_over_the_row_budget_are_refused_before_the_write() {
    let mut frame = polars::prelude::df! {
        "id" => [1_i64, 2, 3],
        "name" => ["a", "b", "c"],
    }
    .expect("frame");
    let request = sink_request(MYSQL_WRITE_APPEND, frame_payload(&mut frame));
    let provider = MysqlIoProvider::new(
        FakeMysqlClient::default(),
        test_policy(),
        row_limits(2),
        all_capabilities(),
    );
    let reason = denied_reason(provider.sink(&request));
    assert!(reason.contains("row"), "unexpected diagnostic: {reason}");
    assert!(provider.client.calls.borrow().is_empty());
}

#[test]
fn a_non_parquet_payload_format_is_refused() {
    let mut payload = payload();
    payload.format = DataPlaneFormat::ArrowIpc;
    let reason = deny_sink(sink_request(MYSQL_WRITE_APPEND, payload));
    assert!(
        reason.contains("parquet") || reason.contains("format"),
        "unexpected diagnostic: {reason}"
    );
}
