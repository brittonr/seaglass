use super::*;

#[cfg(test)]
pub fn validate_s3_promotion_corpus_manifest(root: &std::path::Path) -> Result<()> {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let manifest_path = root.join("docs/fixtures/s3-production-promotion-corpus/manifest.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&read(&manifest_path)?).map_err(|e| e.to_string())?;
    if manifest["schema_version"] != S3_PROMOTION_CORPUS_SCHEMA {
        return fail("bad S3 promotion fixture corpus schema");
    }
    for family in S3_REQUIRED_ARTIFACT_FAMILIES {
        let is_listed = manifest["required_artifact_families"]
            .as_array()
            .map(|families| families.iter().any(|value| value == *family))
            .unwrap_or(false);
        if !is_listed {
            return fail(format!("missing S3 promotion corpus family: {family}"));
        }
    }
    let fixtures = manifest["fixtures"]
        .as_array()
        .ok_or_else(|| "S3 promotion corpus manifest missing fixtures".to_string())?;
    for fixture_ref in fixtures {
        let path = fixture_ref["path"]
            .as_str()
            .ok_or_else(|| "S3 promotion corpus fixture missing path".to_string())?;
        let fixture: serde_json::Value =
            serde_json::from_str(&read(root.join(path))?).map_err(|e| e.to_string())?;
        if fixture["fixture_id"] != fixture_ref["fixture_id"] {
            return fail(format!("S3 promotion corpus fixture id mismatch: {path}"));
        }
        validate_s3_promotion_fixture_expectation(&fixture)?;
        let expected_class = fixture_ref["expected_class"].as_str().unwrap_or_default();
        if fixture["expected_result"]["class"] != expected_class {
            return fail(format!(
                "S3 promotion corpus expected class mismatch: {path}"
            ));
        }
    }
    Ok(())
}

pub fn check_s3_promotion_evidence() -> Result<()> {
    crate::connector_promotion_evidence_checks::check_s3(&repo_root())
}
pub fn check_local_duckdb_io_example() -> Result<()> {
    debug_assert!(!REQ.is_empty());
    debug_assert!(!PUBLIC_PRODUCTION_UNSUPPORTED_STATUS.is_empty());

    let root = repo_root();
    let readme = lower_file(&root, "examples/local-duckdb-io/README.md")?;
    let doc = lower_file(&root, "docs/local-duckdb-io-provider.md")?;
    for m in [
        "seaglass-local-duckdb",
        "read_local_duckdb",
        "write_local_duckdb",
        "database_path",
        "write_mode",
        "parquet",
        "local-only",
        "not a production connector catalog",
        "network access",
        "motherduck",
        "browser duckdb-wasm",
    ] {
        req(MarkerProbe {
            text: &readme,
            marker: m,
            context: "README",
        })?;
        req(MarkerProbe {
            text: &doc,
            marker: m,
            context: "doc",
        })?;
    }
    run(
        std::process::Command::new("cargo")
            .arg("test")
            .arg("-p")
            .arg("seaglass-pipeline")
            .arg("--test")
            .arg("provider_boundary")
            .arg("pipeline_boundary_dispatches_local_duckdb_source_and_sink_provider")
            .env("RUSTC_WRAPPER", "")
            .env("CARGO_BUILD_RUSTC_WRAPPER", "")
            .env("RUSTC_BOOTSTRAP", "1")
            .env(
                "CARGO_TARGET_DIR",
                std::env::var("CARGO_TARGET_DIR")
                    .unwrap_or_else(|_| "/home/brittonr/.cargo-target-io-plugin".into()),
            ),
        "cargo test local duckdb",
    )?;
    Ok(())
}

pub fn check_production_catalog_fixture() -> Result<()> {
    let root = repo_root();
    let catalog = nickel_export(&root, "docs/fixtures/connector-catalog/planned-catalog.ncl")?;
    catalog_connectors(&catalog)?;
    println!("planned connector catalog fixture passed");
    Ok(())
}
pub fn check_promotion_boundary() -> Result<()> {
    let root = repo_root();
    let catalog = nickel_export(&root, "docs/fixtures/connector-catalog/planned-catalog.ncl")?;
    for connector in catalog_connectors(&catalog)? {
        validate_catalog_promotion_boundary(&connector)?;
    }

    let summary = readiness_summary_json(&root)?;
    validate_readiness_summary_json(&summary)?;
    validate_public_production_separation(&root)?;
    println!("connector promotion evidence boundary passed");
    Ok(())
}

pub(crate) fn readiness_summary_json(root: &std::path::Path) -> Result<serde_json::Value> {
    let out = run(
        std::process::Command::new("cargo")
            .arg("run")
            .arg("--quiet")
            .arg("-p")
            .arg("seaglass-script-tools")
            .arg("--bin")
            .arg("check-connector-readiness-summary")
            .arg("--")
            .arg("--json")
            .current_dir(root),
        "connector readiness summary json",
    )?;
    serde_json::from_str(&out)
        .map_err(|error| format!("connector summary JSON did not parse: {error}"))
}

pub fn validate_catalog_promotion_boundary(connector: &serde_json::Value) -> Result<()> {
    crate::connector_promotion_boundary_checks::validate_entry(connector)
}

pub fn validate_public_production_separation(root: &std::path::Path) -> Result<()> {
    let readiness = read(root.join("docs/dogfood-public-production-readiness.json"))?;
    let parsed: serde_json::Value = serde_json::from_str(&readiness)
        .map_err(|error| format!("public-production readiness JSON did not parse: {error}"))?;
    let public_doc = lower_file(root, "docs/dogfood-public-production-readiness.md")?;
    crate::connector_promotion_boundary_checks::validate_public_separation(&parsed, &public_doc)
}

/// Display names of each connector in `docs/connector-readiness-matrix.md`.
pub const CONNECTOR_MATRIX_MARKERS: &[&str] = &[
    "Local DuckDB",
    "Local SQLite",
    "MySQL/MariaDB database",
    "S3-compatible object store",
    "Postgres database",
    "HTTP/webhook",
];

pub fn check_connector_readiness_matrix() -> Result<()> {
    debug_assert!(!S3_SUPPORT_TRANSITION_CHANGE.is_empty());
    debug_assert!(!HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE.is_empty());

    let root = repo_root();
    let catalog = nickel_export(&root, "docs/fixtures/connector-catalog/planned-catalog.ncl")?;
    catalog_connectors(&catalog)?;
    let t = read(root.join("docs/connector-readiness-matrix.md"))?;
    let summary = readiness_summary_json(&root)?;
    crate::connector_readiness_matrix_sections::validate(&t, &summary)?;
    let l = t.to_lowercase();
    for m in CONNECTOR_MATRIX_MARKERS.iter().copied().chain([
        "promotion_gate",
        "production_supported",
        "eligible_for_promotion",
        "s3_promotion_gate",
        "docs/fixtures/s3-production-promotion-evidence.json",
        "S3 production promotion evidence gate passes",
        "connector-support-bundle/v1",
        "scripts/check-connector-support-artifacts.sh",
        "promote-s3-object-store-to-production",
        "promote-http-webhook-to-production",
        "promote-postgres-database-to-production",
        "SEAGLASS_S3_LIVE_SMOKE=1",
        "SEAGLASS_POSTGRES_LIVE_SMOKE=1",
        "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1",
        "SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1",
        "SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1",
    ]) {
        if !t.contains(m) {
            return fail(format!("matrix missing marker: {m}"));
        }
    }
    for m in [
        "browser duckdb-wasm",
        "motherduck",
        "remote duckdb",
        "bounded prefix inventory/listing tests",
        "bounded http pagination",
        "full_snapshot",
        "cursor_window",
        "bookmark_resume",
    ] {
        req(MarkerProbe {
            text: &l,
            marker: m,
            context: "matrix",
        })?;
    }
    check_support_artifacts()?;
    println!("connector readiness matrix passed");
    Ok(())
}
