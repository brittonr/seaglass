#[cfg(feature = "postgres-rust-adapter")]
fn adapter_options(
    endpoint: &str,
    credentials: PostgresResolvedCredentials,
) -> PostgresRustConnectionOptions {
    PostgresRustConnectionOptions {
        endpoint: endpoint.to_string(),
        database: "analytics".to_string(),
        credential_ref: "cred://postgres/analytics".to_string(),
        credentials,
        tls_mode: POSTGRES_TLS_REQUIRE.to_string(),
        connect_timeout: std::time::Duration::from_secs(5),
        statement_timeout: std::time::Duration::from_secs(10),
        max_rows: 100,
        max_payload_bytes: 4_096,
    }
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_rust_adapter_construction_redacts_credentials_and_rejects_raw_authority()
-> Result<(), String> {
    let credentials = PostgresResolvedCredentials::new("analytics_user", "host-owned-material-123")
        .map_err(|error| error.to_string())?;
    let connection = PostgresRustConnection::new(adapter_options(
        "postgres://warehouse.internal:5432",
        credentials.clone(),
    ))
    .map_err(|error| error.to_string())?;
    let credentials_debug = format!("{credentials:?}");
    assert!(!credentials_debug.contains("analytics_user"));
    assert!(!credentials_debug.contains("host-owned-material-123"));
    assert!(credentials_debug.contains("[REDACTED]"));
    let connection_debug = format!("{connection:?}");
    assert!(!connection_debug.contains("warehouse.internal"));
    assert!(!connection_debug.contains("analytics_user"));
    assert!(!connection_debug.contains("host-owned-material-123"));
    assert!(connection_debug.contains("endpoint_hash"));
    assert!(
        PostgresRustConnection::new(adapter_options(
            "postgres://user@warehouse.internal:5432",
            credentials.clone(),
        ))
        .is_err()
    );
    assert!(
        PostgresRustConnection::new(adapter_options(
            "postgres://warehouse.internal:5432/analytics",
            credentials,
        ))
        .is_err()
    );
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_rust_adapter_enforces_target_before_network_effects() -> Result<(), String> {
    let credentials = PostgresResolvedCredentials::new("analytics_user", "host-owned-material-123")
        .map_err(|error| error.to_string())?;
    let connection = PostgresRustConnection::new(adapter_options(
        "postgres://warehouse.internal:5432",
        credentials,
    ))
    .map_err(|error| error.to_string())?;
    let adapter = PostgresRustNetworkAdapter::new(connection);
    let denied = PostgresRequestTarget {
        endpoint: "postgres://other.internal:5432",
        database: "analytics",
        schema: "public",
        credential_ref: "cred://postgres/analytics",
        tls_mode: POSTGRES_TLS_REQUIRE,
    };
    let result = adapter.read(
        &denied,
        &PostgresReadShape::Table { table: "people" },
        &PostgresIncrementalShape::FullSnapshot,
        DataPlaneFormat::ArrowIpc,
    );
    let error = result.expect_err("mismatched authority must fail before network I/O");
    assert!(matches!(
        &error,
        TransformRegistryError::LocalEndpointDenied { .. }
    ));
    assert!(error.to_string().contains("does not match"));
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1 and host-owned Postgres credentials"]
fn postgres_rust_adapter_live_smoke_default_off_host_gated() -> Result<(), String> {
    if std::env::var("SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE").as_deref() != Ok("1") {
        return Err("missing SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1".to_string());
    }
    let host = std::env::var("PGHOST").map_err(|_| "missing PGHOST".to_string())?;
    let port_text = std::env::var("PGPORT").unwrap_or_else(|_| "5432".to_string());
    let database = std::env::var("PGDATABASE").map_err(|_| "missing PGDATABASE".to_string())?;
    let username = std::env::var("PGUSER").map_err(|_| "missing PGUSER".to_string())?;
    let password = std::env::var("PGPASSWORD").map_err(|_| "missing PGPASSWORD".to_string())?;
    let schema = std::env::var("SEAGLASS_POSTGRES_ALLOWED_SCHEMA")
        .map_err(|_| "missing SEAGLASS_POSTGRES_ALLOWED_SCHEMA".to_string())?;
    let table = std::env::var("SEAGLASS_POSTGRES_ALLOWED_TABLE")
        .map_err(|_| "missing SEAGLASS_POSTGRES_ALLOWED_TABLE".to_string())?;
    let credential_ref = std::env::var("SEAGLASS_POSTGRES_CREDENTIAL_REF")
        .map_err(|_| "missing SEAGLASS_POSTGRES_CREDENTIAL_REF".to_string())?;
    validate_postgres_identifier!("postgres rust adapter live smoke", &database)
        .map_err(|error| error.to_string())?;
    validate_postgres_identifier!("postgres rust adapter live smoke", &schema)
        .map_err(|error| error.to_string())?;
    validate_postgres_identifier!("postgres rust adapter live smoke", &table)
        .map_err(|error| error.to_string())?;
    let endpoint = format!("postgres://{host}:{port_text}");
    let credentials =
        PostgresResolvedCredentials::new(username, password).map_err(|error| error.to_string())?;
    let connection = PostgresRustConnection::new(PostgresRustConnectionOptions {
        endpoint: endpoint.clone(),
        database: database.clone(),
        credential_ref: credential_ref.clone(),
        credentials,
        tls_mode: POSTGRES_TLS_REQUIRE.to_string(),
        connect_timeout: std::time::Duration::from_secs(10),
        statement_timeout: std::time::Duration::from_secs(15),
        max_rows: 1_000_000,
        max_payload_bytes: 4_096,
    })
    .map_err(|error| error.to_string())?;
    let adapter = PostgresRustNetworkAdapter::new(connection);
    let target = PostgresRequestTarget {
        endpoint: &endpoint,
        database: &database,
        schema: &schema,
        credential_ref: &credential_ref,
        tls_mode: POSTGRES_TLS_REQUIRE,
    };
    let material = adapter
        .read(
            &target,
            &PostgresReadShape::Table { table: &table },
            &PostgresIncrementalShape::FullSnapshot,
            DataPlaneFormat::ArrowIpc,
        )
        .map_err(|error| error.to_string())?;
    assert!(material.row_count.is_some());
    assert!(!String::from_utf8_lossy(&material.bytes).contains(&credential_ref));
    Ok(())
}
