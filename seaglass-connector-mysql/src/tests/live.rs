// Live smoke for the MySQL network adapter. Default-off: it needs a reachable MySQL/MariaDB
// server and host-owned credentials, so it never runs in the default suite.

#[cfg(feature = "mysql-rust-adapter")]
fn live_env(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("missing {name}"))
}

#[cfg(feature = "mysql-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1 and host-owned MySQL credentials"]
fn mysql_rust_adapter_live_smoke_default_off_host_gated() -> Result<(), String> {
    if std::env::var("SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE").as_deref() != Ok("1") {
        return Err("missing SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1".to_string());
    }
    let endpoint = live_env("SEAGLASS_MYSQL_ENDPOINT")?;
    let database = live_env("SEAGLASS_MYSQL_DATABASE")?;
    let username = live_env("SEAGLASS_MYSQL_USER")?;
    let password = live_env("SEAGLASS_MYSQL_PASSWORD")?;
    let table = live_env("SEAGLASS_MYSQL_TABLE")?;
    let credential_ref = live_env("SEAGLASS_MYSQL_CREDENTIAL_REF")?;
    let tls_mode =
        std::env::var("SEAGLASS_MYSQL_TLS_MODE").unwrap_or_else(|_| MYSQL_TLS_DISABLED.to_string());

    let credentials =
        MysqlResolvedCredentials::new(username, password).map_err(|error| error.to_string())?;
    let connection = MysqlRustConnection::new(MysqlRustConnectionOptions {
        endpoint: endpoint.clone(),
        database: database.clone(),
        credential_ref: credential_ref.clone(),
        credentials,
        tls_mode: tls_mode.clone(),
        tls_root_certificate: None,
        connect_timeout: std::time::Duration::from_secs(10),
        io_timeout: std::time::Duration::from_secs(15),
    })
    .map_err(|error| error.to_string())?;
    let adapter = MysqlRustNetworkAdapter::new(connection);
    let target = MysqlRequestTarget {
        endpoint: &endpoint,
        database: &database,
        credential_ref: &credential_ref,
        tls_mode: &tls_mode,
    };
    let table_sql = format!(
        "SELECT * FROM {}",
        quote_mysql_identifier(&table)
    );
    let result = adapter
        .read(
            &target,
            &MysqlReadStatement {
                sql: table_sql,
                max_rows: 1_000,
                max_bytes: 4_096_000,
            },
        )
        .map_err(|error| error.to_string())?;
    assert!(!result.columns.is_empty());
    assert!(result.rows.len() <= 1_000);
    assert!(!format!("{result:?}").contains(&credential_ref));

    let facts = adapter
        .describe_table(&target, &table)
        .map_err(|error| error.to_string())?;
    let facts = facts.ok_or_else(|| format!("table {table} not found"))?;
    assert_eq!(facts.name, table);
    Ok(())
}

#[cfg(feature = "mysql-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1 and host-owned MySQL credentials"]
fn mysql_rust_adapter_live_sink_default_off_host_gated() -> Result<(), String> {
    if std::env::var("SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE").as_deref() != Ok("1") {
        return Err("missing SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1".to_string());
    }
    let endpoint = live_env("SEAGLASS_MYSQL_ENDPOINT")?;
    let database = live_env("SEAGLASS_MYSQL_DATABASE")?;
    let username = live_env("SEAGLASS_MYSQL_USER")?;
    let password = live_env("SEAGLASS_MYSQL_PASSWORD")?;
    let credential_ref = live_env("SEAGLASS_MYSQL_CREDENTIAL_REF")?;
    let tls_mode =
        std::env::var("SEAGLASS_MYSQL_TLS_MODE").unwrap_or_else(|_| MYSQL_TLS_DISABLED.to_string());
    let table = format!("seaglass_live_sink_{}", std::process::id());

    let credentials =
        MysqlResolvedCredentials::new(username, password).map_err(|error| error.to_string())?;
    let connection = MysqlRustConnection::new(MysqlRustConnectionOptions {
        endpoint: endpoint.clone(),
        database: database.clone(),
        credential_ref: credential_ref.clone(),
        credentials,
        tls_mode: tls_mode.clone(),
        tls_root_certificate: None,
        connect_timeout: std::time::Duration::from_secs(10),
        io_timeout: std::time::Duration::from_secs(15),
    })
    .map_err(|error| error.to_string())?;
    validate_mysql_identifier(
        MYSQL_SINK_FUNCTION,
        MysqlIdentifier {
            label: "table",
            value: &table,
        },
    )
    .map_err(|error| error.to_string())?;
    let client = MysqlRustNetworkAdapter::new(connection);
    let target = MysqlRequestTarget {
        endpoint: &endpoint,
        database: &database,
        credential_ref: &credential_ref,
        tls_mode: &tls_mode,
    };

    let mut frame = polars::prelude::df! {
        "id" => [1_i64, 2],
        "name" => ["ada", "grace"],
    }
    .expect("live sink frame");
    let payload = frame_payload(&mut frame);
    let rows = decode_mysql_sink_payload(&payload, default_limits())
        .map_err(|error| error.to_string())?;
    let plan = MysqlSinkPlan {
        target: MysqlOwnedTarget {
            endpoint: endpoint.clone(),
            database: database.clone(),
            credential_ref: credential_ref.clone(),
            tls_mode: tls_mode.clone(),
        },
        table: table.clone(),
        write_mode: MysqlWriteMode::CreateNew,
        rows,
    };
    let planned = plan_mysql_write(&plan, None).map_err(|error| error.to_string())?;
    assert_eq!(planned.publish, MysqlPublish::RenameStaging);
    let written = client
        .write(&target, planned)
        .map_err(|error| error.to_string())?;
    assert_eq!(written, 2);

    let facts = client
        .describe_table(&target, &table)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("table {table} was not published"))?;
    assert_eq!(facts.columns, vec!["id".to_string(), "name".to_string()]);
    Ok(())
}
