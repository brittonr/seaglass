const PROCESS_NAMESPACE: &str = "seaglass-schema-discovery";
const SAMPLE_SCHEMA_VERSION: u32 = seaglass_types::pipeline::SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION;
const TEST_INPUT_LIMIT_BYTES: usize = 8;
const OVERSIZED_TEST_INPUT_BYTES: usize = 9;

struct ColumnName<'a>(&'a str);
struct DataType<'a>(&'a str);

fn command() -> clap::Command {
    clap::Command::new("schema-discovery")
        .arg(clap::Arg::new("catalog").long("catalog"))
        .arg(clap::Arg::new("input-schema").long("input-schema"))
        .arg(clap::Arg::new("output-schema").long("output-schema"))
        .arg(clap::Arg::new("validation-report-type").long("validation-report-type"))
        .arg(clap::Arg::new("validation-target-type").long("validation-target-type"))
        .arg(clap::Arg::new("pipeline-artifact-fingerprint").long("pipeline-artifact-fingerprint"))
        .arg(
            clap::Arg::new("flag")
                .long("flag")
                .action(clap::ArgAction::SetTrue),
        )
}

#[test]
fn rejects_missing_or_multiple_query_selectors() -> Result<(), String> {
    let no_query = command().get_matches_from(["schema-discovery", "--catalog", "catalog.json"]);
    let no_query_error = super::extract_options(&no_query)
        .err()
        .ok_or_else(|| "missing query should fail".to_string())?
        .to_string();
    assert!(no_query_error.contains("exactly one query selector"));

    let multiple = command().get_matches_from([
        "schema-discovery",
        "--catalog",
        "catalog.json",
        "--validation-report-type",
        "quality-report",
        "--validation-target-type",
        "table",
    ]);
    let multiple_error = super::extract_options(&multiple)
        .err()
        .ok_or_else(|| "multiple queries should fail".to_string())?
        .to_string();
    assert!(multiple_error.contains("exactly one query selector"));
    Ok(())
}

#[test]
fn query_catalog_covers_each_operator_selector() -> Result<(), String> {
    let catalog = sample_catalog();
    let input_schema_path = write_temp_table("input", &customers_table())?;
    let output_schema_path = write_temp_table(
        "output",
        &table(vec![column(
            ColumnName("email_normalized"),
            DataType("utf8"),
        )]),
    )?;

    let input_matches =
        super::query_catalog(&catalog, &super::Query::Input(input_schema_path.clone()))
            .map_err(|error| error.to_string())?;
    assert_eq!(input_matches.len(), 1);

    let output_matches =
        super::query_catalog(&catalog, &super::Query::Output(output_schema_path.clone()))
            .map_err(|error| error.to_string())?;
    assert_eq!(output_matches.len(), 1);

    let quality_records = super::query_catalog(
        &catalog,
        &super::Query::ReportType("quality-report".to_string()),
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(quality_records.len(), 1);

    let rule_matches =
        super::query_catalog(&catalog, &super::Query::TargetType("table".to_string()))
            .map_err(|error| error.to_string())?;
    assert_eq!(rule_matches.len(), 1);

    let transcript_matches = super::query_catalog(
        &catalog,
        &super::Query::ArtifactFingerprint("blake3:pipeline".to_string()),
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(transcript_matches.len(), 1);

    remove_temp_file(&input_schema_path)?;
    remove_temp_file(&output_schema_path)?;
    Ok(())
}

#[test]
fn catalog_encoding_is_explicit_for_preserves_and_json_compatible_otherwise() {
    assert_eq!(
        super::catalog_encoding(std::path::Path::new("catalog.pr")),
        super::CatalogEncoding::PreservesText
    );
    assert_eq!(
        super::catalog_encoding(std::path::Path::new("catalog.prb")),
        super::CatalogEncoding::PreservesPacked
    );
    assert_eq!(
        super::catalog_encoding(std::path::Path::new("legacy-catalog.data")),
        super::CatalogEncoding::Json
    );
}

#[test]
fn bounded_reader_accepts_limit_and_rejects_one_byte_over() -> Result<(), String> {
    let accepted_path = std::env::temp_dir().join(format!(
        "{PROCESS_NAMESPACE}-accepted-{}",
        std::process::id()
    ));
    let rejected_path = std::env::temp_dir().join(format!(
        "{PROCESS_NAMESPACE}-rejected-{}",
        std::process::id()
    ));
    std::fs::write(&accepted_path, vec![b'a'; TEST_INPUT_LIMIT_BYTES])
        .map_err(|error| error.to_string())?;
    std::fs::write(&rejected_path, vec![b'b'; OVERSIZED_TEST_INPUT_BYTES])
        .map_err(|error| error.to_string())?;

    let accepted = super::read_bounded(&accepted_path, TEST_INPUT_LIMIT_BYTES)
        .map_err(|error| error.to_string())?;
    let rejected = super::read_bounded(&rejected_path, TEST_INPUT_LIMIT_BYTES);

    assert_eq!(accepted.len(), TEST_INPUT_LIMIT_BYTES);
    assert!(rejected.is_err());
    remove_temp_file(&accepted_path)?;
    remove_temp_file(&rejected_path)?;
    Ok(())
}

#[test]
fn report_serializes_query_kind_and_records() -> Result<(), String> {
    let output = super::Report {
        schema_version: super::REPORT_SCHEMA_VERSION,
        query_kind: "validation_report_type",
        match_count: 1,
        matches: super::Matches::ProducedArtifacts(vec![sample_catalog()
            .produced_tables
            .first()
            .cloned()
            .ok_or_else(|| "sample catalog missing produced table".to_string())?]),
    };
    let json = serde_json::to_value(output).map_err(|error| error.to_string())?;
    assert_eq!(json["schema_version"], super::REPORT_SCHEMA_VERSION);
    assert_eq!(json["query_kind"], "validation_report_type");
    assert_eq!(json["match_count"], 1);
    assert_eq!(json["matches"]["record_kind"], "ProducedArtifacts");
    Ok(())
}

fn sample_catalog() -> seaglass_types::pipeline::SchemaTypeDiscoveryCatalog {
    seaglass_types::pipeline::SchemaTypeDiscoveryCatalog {
        schema_version: SAMPLE_SCHEMA_VERSION,
        transformations: vec![seaglass_types::pipeline::TransformationDiscoveryRecord {
            transformation_id: "normalize-email".to_string(),
            display_name: "Normalize email".to_string(),
            input: seaglass_types::pipeline::DiscoverySchemaCompatibility::RequiresColumns(
                customers_table(),
            ),
            output_schema: Some(table(vec![column(
                ColumnName("email_normalized"),
                DataType("utf8"),
            )])),
            transformation_fingerprint: Some("blake3:transform".to_string()),
        }],
        produced_tables: vec![seaglass_types::pipeline::ProducedTableDiscoveryRecord {
            artifact_id: "artifact.customers-normalized".to_string(),
            pipeline_fingerprint: "blake3:pipeline".to_string(),
            node_fingerprint: Some("blake3:node".to_string()),
            output_schema: table(vec![column(
                ColumnName("email_normalized"),
                DataType("utf8"),
            )]),
            validation_report_type: Some("quality-report".to_string()),
            provenance_status: "fresh".to_string(),
        }],
        validation_rules: vec![seaglass_types::pipeline::ValidationRuleDiscoveryRecord {
            validation_rule_id: "validation.required-email".to_string(),
            target_type: "table".to_string(),
            required_schema: Some(customers_table()),
            validation_fingerprint: Some("blake3:validation".to_string()),
        }],
        transcript_examples: vec![seaglass_types::pipeline::TranscriptExampleDiscoveryRecord {
            transcript_id: "transcript.customer-cleanup".to_string(),
            pipeline_artifact_fingerprint: "blake3:pipeline".to_string(),
            input_schema: Some(customers_table()),
            output_schema: Some(table(vec![column(
                ColumnName("email_normalized"),
                DataType("utf8"),
            )])),
        }],
    }
}

fn customers_table() -> seaglass_types::pipeline::DiscoveryTableSchema {
    table(vec![column(ColumnName("email"), DataType("utf8"))])
}

fn table(
    columns: Vec<seaglass_types::pipeline::DiscoveryColumn>,
) -> seaglass_types::pipeline::DiscoveryTableSchema {
    seaglass_types::pipeline::DiscoveryTableSchema {
        schema_fingerprint: None,
        columns,
    }
}

fn column(
    name: ColumnName<'_>,
    data_type: DataType<'_>,
) -> seaglass_types::pipeline::DiscoveryColumn {
    seaglass_types::pipeline::DiscoveryColumn {
        name: name.0.to_string(),
        data_type: data_type.0.to_string(),
        nullable: false,
    }
}

fn write_temp_table(
    label: &str,
    table: &seaglass_types::pipeline::DiscoveryTableSchema,
) -> Result<std::path::PathBuf, String> {
    let path = std::env::temp_dir().join(format!(
        "{PROCESS_NAMESPACE}-{label}-{}-{}.json",
        std::process::id(),
        super::REPORT_SCHEMA_VERSION
    ));
    let json = serde_json::to_vec(table).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| error.to_string())?;
    Ok(path)
}

fn remove_temp_file(path: &std::path::Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| error.to_string())
}
