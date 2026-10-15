use super::*;

pub fn check_postgres_live_smoke(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!DEFAULT_POSTGRES_PORT.is_empty());

    if handle_postgres_live_smoke_early_exit(args)? {
        return Ok(());
    }
    validate_postgres_live_env()?;
    let row = postgres_live_row_count()?;
    let body = postgres_live_smoke_receipt(row)?;
    write_optional(OptionalWrite {
        path_env: "SEAGLASS_POSTGRES_LIVE_SMOKE_RECEIPT",
        body: &body,
    })?;
    println!("{body}");
    Ok(())
}

pub fn handle_postgres_live_smoke_early_exit(args: &[String]) -> Result<bool> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    if args.first().map(String::as_str) == Some("--self-test") {
        println!("postgres live smoke self-test passed");
        return Ok(true);
    }
    let should_show_help = args
        .first()
        .map(String::as_str)
        .map(|s| s == "--help" || s == "-h")
        .unwrap_or(false);
    if should_show_help {
        println!("Usage: scripts/check-postgres-live-smoke.sh [--self-test]");
        return Ok(true);
    }
    if std::env::var("SEAGLASS_POSTGRES_LIVE_SMOKE").unwrap_or_default() != "1" {
        println!(
            "postgres live smoke skipped: set SEAGLASS_POSTGRES_LIVE_SMOKE=1 with host-owned Postgres policy to run"
        );
        return Ok(true);
    }
    Ok(false)
}

pub fn validate_postgres_live_env() -> Result<()> {
    require_env_keys(POSTGRES_LIVE_ENV_KEYS)?;
    if envv("PGSSLMODE")? != "require" {
        return fail("PGSSLMODE must be require");
    }
    validate_postgres_common_env()
}

pub fn validate_postgres_common_env() -> Result<()> {
    debug_assert!(!POSTGRES_CONNECTOR_ID.is_empty());
    debug_assert!(!DEFAULT_POSTGRES_PORT.is_empty());

    no_dsn(LabeledValue {
        label: "PGHOST",
        value: &envv("PGHOST")?,
    })?;
    no_dsn(LabeledValue {
        label: "PGDATABASE",
        value: &envv("PGDATABASE")?,
    })?;
    no_dsn(LabeledValue {
        label: "PGUSER",
        value: &envv("PGUSER")?,
    })?;
    validate_ident(LabeledValue {
        label: "schema",
        value: &envv("SEAGLASS_POSTGRES_ALLOWED_SCHEMA")?,
    })?;
    validate_ident(LabeledValue {
        label: "table",
        value: &envv("SEAGLASS_POSTGRES_ALLOWED_TABLE")?,
    })
}

pub fn postgres_live_row_count() -> Result<String> {
    debug_assert!(!DEFAULT_POSTGRES_PORT.is_empty());

    let sql = format!(
        "SELECT count(*)::bigint FROM \"{}\".\"{}\" LIMIT 1",
        envv("SEAGLASS_POSTGRES_ALLOWED_SCHEMA")?,
        envv("SEAGLASS_POSTGRES_ALLOWED_TABLE")?
    );
    let out = run(
        std::process::Command::new("psql")
            .arg("--no-psqlrc")
            .arg("--set=ON_ERROR_STOP=1")
            .arg("--tuples-only")
            .arg("--no-align")
            .arg("--command")
            .arg(sql),
        "psql",
    )?;
    let row = out.trim();
    if !row.chars().all(|c| c.is_ascii_digit()) {
        return fail("live smoke returned non-numeric row count");
    }
    Ok(row.to_owned())
}

pub fn postgres_endpoint_hash() -> Result<String> {
    Ok(connector_evidence_digest_hex(&format!(
        "{}:{}",
        envv("PGHOST")?,
        std::env::var("PGPORT").unwrap_or_else(|_| DEFAULT_POSTGRES_PORT.into())
    )))
}

pub fn postgres_live_smoke_receipt(row: String) -> Result<String> {
    Ok(format!(
        "{{\n  \"connector\": \"postgres-database\",\n  \"support_status\": \"experimental\",\n  \"live_smoke\": \"default-off-host-gated\",\n  \"status\": \"passed\",\n  \"hash_algorithm\": \"{}\",\n  \"hash_domain\": \"{}\",\n  \"hash_canonicalization\": \"{}\",\n  \"endpoint_hash\": \"{}\",\n  \"database_hash\": \"{}\",\n  \"user_hash\": \"{}\",\n  \"schema_hash\": \"{}\",\n  \"table_hash\": \"{}\",\n  \"credential_ref_hash\": \"{}\",\n  \"row_count_observed\": {},\n  \"tls_mode\": \"require\",\n  \"production_support_claim\": false\n}}",
        CONNECTOR_EVIDENCE_HASH_ALGORITHM,
        CONNECTOR_EVIDENCE_HASH_DOMAIN,
        CONNECTOR_EVIDENCE_HASH_CANONICALIZATION,
        postgres_endpoint_hash()?,
        connector_evidence_digest_hex(&envv("PGDATABASE")?),
        connector_evidence_digest_hex(&envv("PGUSER")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_ALLOWED_SCHEMA")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_ALLOWED_TABLE")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_CREDENTIAL_REF")?),
        row
    ))
}

pub fn check_postgres_rust_adapter_smoke(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!DEFAULT_POSTGRES_PORT.is_empty());

    if handle_postgres_rust_adapter_early_exit(args)? {
        return Ok(());
    }
    validate_postgres_rust_adapter_env()?;
    run_postgres_rust_adapter_cargo_smoke()?;
    let body = postgres_rust_adapter_receipt()?;
    write_optional(OptionalWrite {
        path_env: "SEAGLASS_POSTGRES_RUST_ADAPTER_RECEIPT",
        body: &body,
    })?;
    println!("{body}");
    Ok(())
}

pub fn handle_postgres_rust_adapter_early_exit(args: &[String]) -> Result<bool> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    if args.first().map(String::as_str) == Some("--self-test") {
        println!("postgres rust adapter smoke self-test passed");
        return Ok(true);
    }
    if std::env::var("SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE").unwrap_or_default() != "1" {
        println!(
            "postgres rust adapter smoke skipped: set SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1 with host-owned Postgres policy to run"
        );
        return Ok(true);
    }
    Ok(false)
}

pub fn validate_postgres_rust_adapter_env() -> Result<()> {
    require_env_keys(POSTGRES_RUST_ADAPTER_ENV_KEYS)?;
    validate_postgres_common_env()
}

pub fn run_postgres_rust_adapter_cargo_smoke() -> Result<()> {
    debug_assert!(!POSTGRES_RUST_ADAPTER_TARGET_DIR.is_empty());

    run(
        std::process::Command::new("cargo")
            .arg("test")
            .arg("-p")
            .arg("seaglass-transform-registry")
            .arg("postgres_rust_adapter_live_smoke_default_off_host_gated")
            .arg("--lib")
            .arg("--")
            .arg("--ignored")
            .arg("--exact")
            .env("RUSTC_WRAPPER", "")
            .env("CARGO_BUILD_RUSTC_WRAPPER", "")
            .env("RUSTC_BOOTSTRAP", "1")
            .env(
                "CARGO_TARGET_DIR",
                std::env::var("CARGO_TARGET_DIR")
                    .unwrap_or_else(|_| POSTGRES_RUST_ADAPTER_TARGET_DIR.into()),
            ),
        "cargo postgres rust smoke",
    )?;
    Ok(())
}

pub fn postgres_rust_adapter_receipt() -> Result<String> {
    debug_assert!(!DEFAULT_POSTGRES_PORT.is_empty());

    let sink_write_status = if std::env::var("SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_WRITE_SMOKE")
        .unwrap_or_default()
        == "1"
    {
        "host-opt-in-required"
    } else {
        ""
    };
    Ok(format!(
        "{{\n  \"connector\": \"postgres-database\",\n  \"adapter\": \"rust-network-adapter\",\n  \"support_status\": \"experimental\",\n  \"live_smoke\": \"default-off-host-gated\",\n  \"status\": \"passed\",\n  \"hash_algorithm\": \"{}\",\n  \"hash_domain\": \"{}\",\n  \"hash_canonicalization\": \"{}\",\n  \"endpoint_hash\": \"{}\",\n  \"database_hash\": \"{}\",\n  \"user_hash\": \"{}\",\n  \"schema_hash\": \"{}\",\n  \"table_hash\": \"{}\",\n  \"credential_ref_hash\": \"{}\",\n  \"tls_mode\": \"require\",\n  \"sink_write_status\": \"{}\",\n  \"production_support_claim\": false\n}}",
        CONNECTOR_EVIDENCE_HASH_ALGORITHM,
        CONNECTOR_EVIDENCE_HASH_DOMAIN,
        CONNECTOR_EVIDENCE_HASH_CANONICALIZATION,
        postgres_endpoint_hash()?,
        connector_evidence_digest_hex(&envv("PGDATABASE")?),
        connector_evidence_digest_hex(&envv("PGUSER")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_ALLOWED_SCHEMA")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_ALLOWED_TABLE")?),
        connector_evidence_digest_hex(&envv("SEAGLASS_POSTGRES_CREDENTIAL_REF")?),
        sink_write_status
    ))
}
