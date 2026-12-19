// Source denial tests: every authority and shape refusal happens before the client seam is
// called, so a denied request never opens a connection.

fn deny_source(request: SourceRequest) -> String {
    let client = FakeMysqlClient {
        result: Some(MysqlResultSet {
            columns: vec![column("id", MysqlColumnType::Int)],
            rows: vec![vec![MysqlCell::Int(1)]],
        }),
        ..FakeMysqlClient::default()
    };
    let reason = denied_reason(provider(client).source(&request));
    assert!(reason.len() < 512, "diagnostic must stay bounded: {reason}");
    reason
}

#[test]
fn an_unapproved_endpoint_is_refused() {
    let reason = deny_source(source_request(target_params(&[
        (MYSQL_ENDPOINT_PARAM, param("mysql://elsewhere.example:3306")),
        (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
    ])));
    assert!(reason.contains("endpoint"), "unexpected diagnostic: {reason}");
}

#[test]
fn unapproved_database_table_and_credential_refs_are_refused() {
    for (name, value) in [
        (MYSQL_DATABASE_PARAM, "other_db"),
        (MYSQL_TABLE_PARAM, "salaries"),
        (MYSQL_CREDENTIAL_REF_PARAM, "cred://mysql/other"),
        (MYSQL_TLS_MODE_PARAM, "preferred"),
        (MYSQL_FORMAT_PARAM, "arrow"),
    ] {
        let reason = deny_source(source_request(target_params(&[
            (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
            (name, param(value)),
        ])));
        assert!(
            {
                let lowered = reason.to_lowercase();
                lowered.contains("not allowed")
                    || lowered.contains("approved")
                    || lowered.contains("allowed")
                    || lowered.contains("must be")
            },
            "{name} denial should name the policy: {reason}"
        );
    }
}

#[test]
fn raw_credential_material_is_refused_and_never_echoed() {
    for name in ["password", "user", "dsn", "connection_string"] {
        let reason = deny_source(source_request(target_params(&[
            (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
            (name, param(TEST_SECRET)),
        ])));
        assert!(
            !reason.contains(TEST_SECRET),
            "denial must not echo the secret: {reason}"
        );
    }
}

#[test]
fn a_request_without_source_read_authority_is_refused() {
    let mut request = table_request(TEST_TABLE);
    request.allowed_capabilities = vec![ProviderCapability::Network];
    let client = FakeMysqlClient::default();
    let provider = provider(client);
    let reason = denied_reason(provider.source(&request));
    assert!(
        reason.contains("capabilit"),
        "unexpected diagnostic: {reason}"
    );
}

#[test]
fn an_unknown_provider_or_endpoint_is_refused() {
    let mut request = table_request(TEST_TABLE);
    request.provider = "someone-else".to_string();
    let wrong_provider = provider(FakeMysqlClient::default());
    assert!(wrong_provider.source(&request).is_err());

    let mut unknown_endpoint = table_request(TEST_TABLE);
    unknown_endpoint.endpoint = "sink".to_string();
    let wrong_endpoint = provider(FakeMysqlClient::default());
    assert!(wrong_endpoint.source(&unknown_endpoint).is_err());
}

#[test]
fn a_denied_source_never_reaches_the_client() {
    let client = FakeMysqlClient {
        result: Some(MysqlResultSet {
            columns: vec![column("id", MysqlColumnType::Int)],
            rows: vec![vec![MysqlCell::Int(1)]],
        }),
        ..FakeMysqlClient::default()
    };
    let mut request = table_request(TEST_TABLE);
    request.params.insert(MYSQL_TABLE_PARAM.to_string(), param("salaries"));
    let provider = provider(client);
    let _ = denied_reason(provider.source(&request));
    assert!(
        provider.client.calls.borrow().is_empty(),
        "denied source must not call describe or read"
    );
}
