// Default-off live tests against a host-owned Postgres server. They run only
// with `--run-ignored only`, `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1`, the
// host-owned `PGHOST`/`PGPORT`/`PGDATABASE`/`PGUSER`/`PGPASSWORD` variables, and
// `SEAGLASS_POSTGRES_SCRATCH_SCHEMA` naming a schema the operator lets these
// tests create and drop `seaglass_live_*` tables in. Every table and row is
// generated at test time; nothing is committed as fixture data.

#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_LIVE_CREDENTIAL_REF: &str = "cred://postgres/live-scratch";

#[cfg(feature = "postgres-rust-adapter")]
struct PostgresLiveScratch {
    endpoint: String,
    host: String,
    tcp_service: u16,
    database: String,
    username: String,
    password: String,
    schema: String,
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_scratch() -> Result<PostgresLiveScratch, String> {
    if std::env::var("SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE").as_deref() != Ok("1") {
        return Err("missing SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1".to_string());
    }
    let required = |name: &str| std::env::var(name).map_err(|_| format!("missing {name}"));
    let host = required("PGHOST")?;
    let tcp_service_text = std::env::var("PGPORT").unwrap_or_else(|_| "5432".to_string());
    let tcp_service = tcp_service_text
        .parse::<u16>()
        .map_err(|error| format!("invalid PGPORT: {error}"))?;
    assert!(!host.trim().is_empty(), "PGHOST must name a host");
    assert!(tcp_service > 0, "PGPORT must be a non-zero TCP port");
    let database = required("PGDATABASE")?;
    let schema = required("SEAGLASS_POSTGRES_SCRATCH_SCHEMA")?;
    validate_postgres_identifier!("postgres live scratch", &database)
        .map_err(|error| error.to_string())?;
    validate_postgres_identifier!("postgres live scratch", &schema)
        .map_err(|error| error.to_string())?;
    Ok(PostgresLiveScratch {
        endpoint: format!("postgres://{host}:{tcp_service}"),
        host,
        tcp_service,
        database,
        username: required("PGUSER")?,
        password: required("PGPASSWORD")?,
        schema,
    })
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresLiveScratch {
    fn target(&self) -> PostgresRequestTarget<'_> {
        PostgresRequestTarget {
            endpoint: &self.endpoint,
            database: &self.database,
            schema: &self.schema,
            credential_ref: POSTGRES_LIVE_CREDENTIAL_REF,
            tls_mode: POSTGRES_TLS_REQUIRE,
        }
    }

    fn adapter(&self, max_rows: u64) -> Result<PostgresRustNetworkAdapter, String> {
        let credentials = PostgresResolvedCredentials::new(&self.username, &self.password)
            .map_err(|error| error.to_string())?;
        let connection = PostgresRustConnection::new(PostgresRustConnectionOptions {
            endpoint: self.endpoint.clone(),
            database: self.database.clone(),
            credential_ref: POSTGRES_LIVE_CREDENTIAL_REF.to_string(),
            credentials,
            tls_mode: POSTGRES_TLS_REQUIRE.to_string(),
            connect_timeout: std::time::Duration::from_secs(10),
            statement_timeout: std::time::Duration::from_secs(60),
            max_rows,
            max_payload_bytes: 4_096,
        })
        .map_err(|error| error.to_string())?;
        Ok(PostgresRustNetworkAdapter::new(connection))
    }

    /// Test-owned client for DDL and verification reads, over the same TLS policy.
    fn admin(&self) -> Result<postgres::Client, String> {
        let tls = native_tls::TlsConnector::builder()
            .build()
            .map_err(|error| error.to_string())?;
        postgres::Config::new()
            .host(&self.host)
            .port(self.tcp_service)
            .dbname(&self.database)
            .user(&self.username)
            .password(&self.password)
            .connect(postgres_native_tls::MakeTlsConnector::new(tls))
            .map_err(|error| error.to_string())
    }

    fn table(&self, table: &str) -> String {
        format!(
            "{}.{}",
            quote_postgres_identifier(&self.schema),
            quote_postgres_identifier(table)
        )
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_cursor_window<'a>(
    cursor_column: &'a str,
    page_rows: u64,
    (start, end): (&'a str, &'a str),
) -> PostgresIncrementalShape<'a> {
    PostgresIncrementalShape::CursorWindow {
        cursor: PostgresCursorPage {
            cursor_column,
            ordering: POSTGRES_CURSOR_ORDER_ASC,
            page_rows,
            max_pages: 1,
            policy_version: "pg-cursor-policy-v1",
        },
        start,
        end,
    }
}

/// Generate a cursor table whose integer, numeric, and timestamptz values sort
/// differently as text than as values, including a tie on `n = 10`.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_create_cursor_table(
    scratch: &PostgresLiveScratch,
    table: &str,
) -> Result<String, String> {
    let qualified = scratch.table(table);
    let mut admin = scratch.admin()?;
    admin
        .batch_execute(&format!(
            "DROP TABLE IF EXISTS {qualified}; CREATE TABLE {qualified} (id bigint PRIMARY KEY, n integer NOT NULL, amount numeric NOT NULL, seen_at timestamptz NOT NULL, score double precision NOT NULL)"
        ))
        .map_err(|error| error.to_string())?;
    let rows: [(i64, i32, &str, &str); 7] = [
        (1, 1, "2", "2026-05-10T00:00:00Z"),
        (2, 2, "9.5", "2026-05-12T00:30:00Z"),
        (3, 9, "10.25", "2026-05-12T01:30:00Z"),
        (4, 10, "99.9", "2026-05-11T23:30:00Z"),
        (5, 10, "100", "2026-05-12T00:15:00+05:00"),
        (6, 11, "1000.5", "2026-05-12T00:59:59.5Z"),
        (7, 100, "100", "2026-05-13T00:00:00Z"),
    ];
    let insert = format!(
        "INSERT INTO {qualified} (id, n, amount, seen_at, score) VALUES ($1::bigint, $2::integer, $3::text::numeric, $4::text::timestamptz, ($1::bigint)::double precision)"
    );
    for (id, n, amount, seen_at) in rows {
        admin
            .execute(&insert, &[&id, &n, &amount, &seen_at])
            .map_err(|error| error.to_string())?;
    }
    let inserted: i64 = admin
        .query_one(&format!("SELECT count(*) FROM {qualified}"), &[])
        .and_then(|row| row.try_get(0))
        .map_err(|error| error.to_string())?;
    assert_eq!(inserted, 7);
    assert!(qualified.ends_with(&quote_postgres_identifier(table)));
    Ok(qualified)
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_live_drop_table(scratch: &PostgresLiveScratch, qualified: &str) -> Result<(), String> {
    scratch
        .admin()?
        .batch_execute(&format!("DROP TABLE IF EXISTS {qualified}"))
        .map_err(|error| error.to_string())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1, host-owned PG* variables, and SEAGLASS_POSTGRES_SCRATCH_SCHEMA"]
fn postgres_rust_adapter_live_cursor_window_compares_bounds_in_column_type() -> Result<(), String>
{
    let scratch = postgres_live_scratch()?;
    let table = "seaglass_live_cursor_types";
    let qualified = postgres_live_create_cursor_table(&scratch, table)?;
    let adapter = scratch.adapter(1_000)?;
    let target = scratch.target();
    let count = |cursor_column: &str, start: &str, end: &str| -> Result<Option<u64>, String> {
        adapter
            .read(
                &target,
                &PostgresReadShape::Table { table },
                &postgres_live_cursor_window(cursor_column, 50, (start, end)),
                DataPlaneFormat::ArrowIpc,
            )
            .map(|material| material.row_count)
            .map_err(|error| error.to_string())
    };
    // Text order would give 0 here: "10" < "9" and "9" >= "11".
    assert_eq!(count("n", "9", "11")?, Some(3));
    // Text order would keep only "9.5" (and drop "10.25" and "99.9").
    assert_eq!(count("amount", "9.5", "100")?, Some(3));
    // Text renderings ("2026-05-12 00:30:00+00") sort before the 'T' bound.
    assert_eq!(
        count("seen_at", "2026-05-12T00:00:00Z", "2026-05-12T01:00:00Z")?,
        Some(2)
    );
    let query = format!("SELECT id, n FROM {qualified}");
    let query_material = adapter
        .read(
            &target,
            &PostgresReadShape::Query {
                query: &query,
                query_hash: hash_redacted(&query),
            },
            &postgres_live_cursor_window("n", 50, ("9", "11")),
            DataPlaneFormat::ArrowIpc,
        )
        .map_err(|error| error.to_string())?;
    assert_eq!(query_material.row_count, Some(3));
    let refused = adapter
        .read(
            &target,
            &PostgresReadShape::Table { table },
            &postgres_live_cursor_window("score", 50, ("1", "5")),
            DataPlaneFormat::ArrowIpc,
        )
        .expect_err("double precision cursor columns are refused");
    assert!(matches!(
        &refused,
        TransformRegistryError::LocalEndpointDenied { .. }
    ));
    postgres_live_drop_table(&scratch, &qualified)
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1, host-owned PG* variables, and SEAGLASS_POSTGRES_SCRATCH_SCHEMA"]
fn postgres_rust_adapter_live_cursor_window_refuses_truncation() -> Result<(), String> {
    let scratch = postgres_live_scratch()?;
    let table = "seaglass_live_cursor_truncation";
    let qualified = postgres_live_create_cursor_table(&scratch, table)?;
    let target = scratch.target();
    let read = |adapter: &PostgresRustNetworkAdapter, page_rows: u64, start: &str, end: &str| {
        adapter.read(
            &target,
            &PostgresReadShape::Table { table },
            &postgres_live_cursor_window("n", page_rows, (start, end)),
            DataPlaneFormat::ArrowIpc,
        )
    };
    let adapter = scratch.adapter(1_000)?;
    // Three rows in [9, 11) with a two-row window: refused, no bookmark.
    let truncated = read(&adapter, 2, "9", "11").expect_err("truncated window must be refused");
    assert!(matches!(
        &truncated,
        TransformRegistryError::LocalEndpointDenied { .. }
    ));
    assert!(truncated.to_string().contains("narrow the window"));
    // The tie on n = 10 fills the two-row window exactly and is read whole.
    let tie = read(&adapter, 2, "10", "11").map_err(|error| error.to_string())?;
    assert_eq!(tie.row_count, Some(2));
    assert!(tie.bookmark_ref.is_some());
    // The host row limit caps the window the same way.
    let capped = scratch.adapter(2)?;
    assert!(read(&capped, 50, "9", "11").is_err());
    assert_eq!(
        read(&capped, 50, "9", "10")
            .map_err(|error| error.to_string())?
            .row_count,
        Some(1)
    );
    postgres_live_drop_table(&scratch, &qualified)
}
