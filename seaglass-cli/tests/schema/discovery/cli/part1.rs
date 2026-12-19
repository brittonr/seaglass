// Integration tests for the schema-discovery operator index CLI.

const CATALOG_SCHEMA_VERSION: u32 = 1;
const EXPECTED_MATCH_COUNT: u64 = 1;

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn project_root() -> std::path::PathBuf {
    must_some(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent(),
        "manifest directory has workspace parent",
    )
    .to_path_buf()
}

fn cli() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-cli"));
    command.current_dir(project_root());
    command
}

fn temp_dir() -> tempfile::TempDir {
    let root = project_root().join(".seaglass-test-tmp/seaglass-schema-discovery-cli-tests");
    must_ok(
        std::fs::create_dir_all(&root),
        "create schema discovery temp root",
    );
    must_ok(
        tempfile::Builder::new().prefix("case-").tempdir_in(root),
        "create schema discovery temp dir",
    )
}

fn write_json(path: &std::path::Path, value: serde_json::Value) {
    let bytes = must_ok(serde_json::to_vec_pretty(&value), "serialize JSON fixture");
    must_ok(std::fs::write(path, bytes), "write JSON fixture");
}

fn run(command: &mut std::process::Command) -> std::process::Output {
    must_ok(command.output(), "run seaglass-cli")
}

fn catalog_json() -> serde_json::Value {
    let email_schema = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [
            { "name": "email", "data_type": "utf8", "nullable": false }
        ]
    });
    let normalized_schema = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [
            { "name": "email_normalized", "data_type": "utf8", "nullable": false }
        ]
    });
    debug_assert!(email_schema.is_object());
    debug_assert!(normalized_schema.is_object());

    serde_json::json!({
        "schema_version": CATALOG_SCHEMA_VERSION,
        "transformations": [
            {
                "transformation_id": "normalize-email",
                "display_name": "Normalize email",
                "input": { "RequiresColumns": email_schema },
                "output_schema": normalized_schema,
                "transformation_fingerprint": "blake3:transform"
            }
        ],
        "produced_tables": [
            {
                "artifact_id": "artifact.customers-normalized",
                "pipeline_fingerprint": "blake3:pipeline",
                "node_fingerprint": "blake3:node",
                "output_schema": {
                    "schema_fingerprint": null,
                    "columns": [
                        { "name": "email_normalized", "data_type": "utf8", "nullable": false }
                    ]
                },
                "validation_report_type": "quality-report",
                "provenance_status": "fresh"
            }
        ],
        "validation_rules": [
            {
                "validation_rule_id": "validation.required-email",
                "target_type": "table",
                "required_schema": email_schema,
                "validation_fingerprint": "blake3:validation"
            }
        ],
        "transcript_examples": [
            {
                "transcript_id": "transcript.customer-cleanup",
                "pipeline_artifact_fingerprint": "blake3:pipeline",
                "input_schema": email_schema,
                "output_schema": {
                    "schema_fingerprint": null,
                    "columns": [
                        { "name": "email_normalized", "data_type": "utf8", "nullable": false }
                    ]
                }
            }
        ]
    })
}

#[test]
fn schema_discovery_cli_queries_validation_report_type() {
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.json");
    write_json(&catalog_path, catalog_json());

    let output = run(cli().args([
        "schema-discovery",
        "--catalog",
        must_some(catalog_path.to_str(), "catalog path is UTF-8"),
        "--validation-report-type",
        "quality-report",
    ]));

    assert!(
        output.status.success(),
        "schema-discovery failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output_json: serde_json::Value = must_ok(
        serde_json::from_slice(&output.stdout),
        "schema-discovery prints JSON",
    );
    assert_eq!(output_json["schema_version"], CATALOG_SCHEMA_VERSION);
    assert_eq!(output_json["query_kind"], "validation_report_type");
    assert_eq!(output_json["match_count"], EXPECTED_MATCH_COUNT);
    assert_eq!(output_json["matches"]["record_kind"], "ProducedArtifacts");
    assert_eq!(
        output_json["matches"]["records"][0]["artifact_id"],
        "artifact.customers-normalized"
    );
}

#[test]
fn schema_discovery_cli_matches_schema_containment() {
    // The selectors search by containment: a candidate input schema may carry extra
    // columns, a produced output must contain every requested column, and a type
    // mismatch matches nothing.
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.json");
    write_json(&catalog_path, catalog_json());
    let schema_path = dir.path().join("schema.json");
    let selector = |selector: &str, schema: serde_json::Value| -> u64 {
        write_json(&schema_path, schema);
        let output = run(cli().args([
            "schema-discovery",
            "--catalog",
            must_some(catalog_path.to_str(), "catalog path is UTF-8"),
            selector,
            must_some(schema_path.to_str(), "schema path is UTF-8"),
        ]));
        assert!(
            output.status.success(),
            "{selector}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed: serde_json::Value = must_ok(
            serde_json::from_slice(&output.stdout),
            "schema-discovery prints JSON",
        );
        parsed["match_count"]
            .as_u64()
            .unwrap_or_else(|| panic!("{selector}: match_count"))
    };

    let email = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [{ "name": "email", "data_type": "utf8", "nullable": false }]
    });
    let email_and_extra = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [
            { "name": "email", "data_type": "utf8", "nullable": false },
            { "name": "id", "data_type": "int64", "nullable": false }
        ]
    });
    let email_as_int = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [{ "name": "email", "data_type": "int64", "nullable": false }]
    });
    let normalized = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [{ "name": "email_normalized", "data_type": "utf8", "nullable": false }]
    });
    let id_only = serde_json::json!({
        "schema_fingerprint": null,
        "columns": [{ "name": "id", "data_type": "int64", "nullable": false }]
    });

    assert_eq!(selector("--input-schema", email), 1);
    assert_eq!(selector("--input-schema", email_and_extra), 1);
    assert_eq!(selector("--input-schema", email_as_int), 0);
    assert_eq!(selector("--output-schema", normalized), 1);
    assert_eq!(selector("--output-schema", id_only), 0);
}

#[test]
fn schema_discovery_cli_returns_equivalent_json_for_all_catalog_encodings() {
    let dir = temp_dir();
    let json_path = dir.path().join("catalog.json");
    let text_path = dir.path().join("catalog.pr");
    let text_bom_path = dir.path().join("catalog-bom.pr");
    let packed_path = dir.path().join("catalog.prb");
    let json_value = catalog_json();
    write_json(&json_path, json_value.clone());
    let catalog: seaglass_types::pipeline::SchemaTypeDiscoveryCatalog = must_ok(
        serde_json::from_value(json_value),
        "deserialize typed catalog fixture",
    );
    let encoded = must_ok(
        seaglass_types::pipeline::encode_schema_type_discovery_catalog_preserves(
            &catalog,
            seaglass_preserves::PreservesLimits::default(),
        ),
        "encode Preserves catalog fixtures",
    );
    must_ok(
        std::fs::write(&text_path, encoded.text_projection.as_bytes()),
        "write Preserves text fixture",
    );
    let mut text_with_bom = vec![0xEF, 0xBB, 0xBF];
    text_with_bom.extend_from_slice(encoded.text_projection.as_bytes());
    must_ok(
        std::fs::write(&text_bom_path, text_with_bom),
        "write BOM-prefixed Preserves text fixture",
    );
    must_ok(
        std::fs::write(&packed_path, &encoded.packed_bytes),
        "write packed Preserves fixture",
    );

    let outputs: Vec<std::process::Output> = [&json_path, &text_path, &text_bom_path, &packed_path]
        .into_iter()
        .map(|path| {
            run(cli().args([
                "schema-discovery",
                "--catalog",
                must_some(path.to_str(), "catalog path is UTF-8"),
                "--validation-report-type",
                "quality-report",
            ]))
        })
        .collect();

    for output in &outputs {
        assert!(
            output.status.success(),
            "schema-discovery failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(outputs[0].stdout, outputs[1].stdout);
    assert_eq!(outputs[1].stdout, outputs[2].stdout);
    assert_eq!(outputs[2].stdout, outputs[3].stdout);
}

#[test]
fn schema_discovery_cli_rejects_malformed_preserves_without_json_fallback() {
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.pr");
    must_ok(
        std::fs::write(&catalog_path, b"{\"schema_version\":1}"),
        "write malformed Preserves fixture",
    );

    let output = run(cli().args([
        "schema-discovery",
        "--catalog",
        must_some(catalog_path.to_str(), "catalog path is UTF-8"),
        "--validation-report-type",
        "quality-report",
    ]));

    assert!(!output.status.success(), "malformed Preserves must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Preserves"), "unexpected stderr: {stderr}");
}

#[test]
fn schema_discovery_cli_requires_exactly_one_selector() {
    // The help says "Exactly one query selector is required"; no selector and two
    // selectors both have to be refused before the catalog is read.
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.json");
    write_json(&catalog_path, catalog_json());
    let catalog = must_some(catalog_path.to_str(), "catalog path is UTF-8");

    let none = run(cli().args(["schema-discovery", "--catalog", catalog]));
    assert_eq!(
        none.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&none.stderr)
    );
    assert!(
        String::from_utf8_lossy(&none.stderr)
            .contains("schema-discovery requires exactly one query selector"),
        "{}",
        String::from_utf8_lossy(&none.stderr)
    );

    let two = run(cli().args([
        "schema-discovery",
        "--catalog",
        catalog,
        "--validation-report-type",
        "quality-report",
        "--validation-target-type",
        "table",
    ]));
    assert_eq!(
        two.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&two.stderr)
    );
    assert!(
        String::from_utf8_lossy(&two.stderr)
            .contains("schema-discovery requires exactly one query selector"),
        "{}",
        String::from_utf8_lossy(&two.stderr)
    );
}

#[test]
fn schema_discovery_cli_rejects_unknown_selector() {
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.json");
    write_json(&catalog_path, catalog_json());

    let output = run(cli().args([
        "schema-discovery",
        "--catalog",
        must_some(catalog_path.to_str(), "catalog path is UTF-8"),
        "--ambient-selector",
        "anything",
    ]));

    assert!(!output.status.success(), "unknown selector must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unexpected argument '--ambient-selector'"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn schema_discovery_cli_rejects_multiple_selectors() {
    let dir = temp_dir();
    let catalog_path = dir.path().join("catalog.json");
    write_json(&catalog_path, catalog_json());

    let output = run(cli().args([
        "schema-discovery",
        "--catalog",
        must_some(catalog_path.to_str(), "catalog path is UTF-8"),
        "--validation-report-type",
        "quality-report",
        "--validation-target-type",
        "table",
    ]));

    assert!(!output.status.success(), "multiple selectors must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("exactly one query selector"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn schema_discovery_cli_names_the_catalog_it_cannot_read() {
    let dir = temp_dir();
    let missing = dir.path().join("missing-catalog.json");
    let directory = dir.path().join("catalog-directory.json");
    must_ok(
        std::fs::create_dir(&directory),
        "create directory standing in for a catalog",
    );

    for (catalog, exit_code, expected) in [
        (&missing, 2, "Input file not found"),
        (&directory, 1, "Failed to read input data"),
    ] {
        let output = run(cli().args([
            "schema-discovery",
            "--catalog",
            must_some(catalog.to_str(), "catalog path is UTF-8"),
            "--validation-report-type",
            "quality-report",
        ]));

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(exit_code), "{stderr}");
        assert!(
            stderr.contains(expected) && !stderr.contains("pipeline"),
            "an unreadable catalog is not a pipeline load failure: {stderr}"
        );
    }
}
