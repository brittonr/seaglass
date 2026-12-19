type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Catalog = seaglass_types::pipeline::SchemaTypeDiscoveryCatalog;
type Table = seaglass_types::pipeline::DiscoveryTableSchema;
type Produced = seaglass_types::pipeline::ProducedTableDiscoveryRecord;
type Transform = seaglass_types::pipeline::TransformationDiscoveryRecord;
type Rule = seaglass_types::pipeline::ValidationRuleDiscoveryRecord;
type Transcript = seaglass_types::pipeline::TranscriptExampleDiscoveryRecord;

const REPORT_SCHEMA_VERSION: u32 = 1;
const QUERY_SELECTOR_LIMIT: usize = 5;
const DISCOVERY_INPUT_MAX_BYTES: usize = 1_048_576;
const OVERFLOW_PROBE_BYTES: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatalogEncoding {
    Json,
    PreservesText,
    PreservesPacked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Options {
    catalog_path: std::path::PathBuf,
    query: Query,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Query {
    Input(std::path::PathBuf),
    Output(std::path::PathBuf),
    ReportType(String),
    TargetType(String),
    ArtifactFingerprint(String),
}

impl Query {
    fn kind(&self) -> &'static str {
        match self {
            Query::Input(_) => "input_schema",
            Query::Output(_) => "output_schema",
            Query::ReportType(_) => "validation_report_type",
            Query::TargetType(_) => "validation_target_type",
            Query::ArtifactFingerprint(_) => "pipeline_artifact_fingerprint",
        }
    }
}

#[derive(Debug, serde::Serialize)]
struct Report {
    schema_version: u32,
    query_kind: &'static str,
    match_count: usize,
    matches: Matches,
}

#[derive(Debug, serde::Serialize)]
#[serde(tag = "record_kind", content = "records")]
enum Matches {
    Transformations(Vec<Transform>),
    ProducedArtifacts(Vec<Produced>),
    ValidationRules(Vec<Rule>),
    TranscriptExamples(Vec<Transcript>),
}

impl Matches {
    fn len(&self) -> usize {
        match self {
            Matches::Transformations(records) => records.len(),
            Matches::ProducedArtifacts(records) => records.len(),
            Matches::ValidationRules(records) => records.len(),
            Matches::TranscriptExamples(records) => records.len(),
        }
    }
}

pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let catalog = load_catalog(&options.catalog_path)?;
    let result_matches = query_catalog(&catalog, &options.query)?;
    let output = Report {
        schema_version: REPORT_SCHEMA_VERSION,
        query_kind: options.query.kind(),
        match_count: result_matches.len(),
        matches: result_matches,
    };
    let json = serde_json::to_string_pretty(&output)?;
    println!("{json}");
    Ok(())
}

fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let catalog_path = matches
        .get_one::<String>("catalog")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| Error::InvalidArguments {
            message: "missing required --catalog path".to_string(),
        })?;
    let query = extract_query(matches)?;
    Ok(Options {
        catalog_path,
        query,
    })
}

fn extract_query(matches: &clap::ArgMatches) -> Result<Query> {
    let mut queries = Vec::new();
    if let Some(path) = matches.get_one::<String>("input-schema") {
        queries.push(Query::Input(std::path::PathBuf::from(path)));
    }
    if let Some(path) = matches.get_one::<String>("output-schema") {
        queries.push(Query::Output(std::path::PathBuf::from(path)));
    }
    if let Some(report_type) = matches.get_one::<String>("validation-report-type") {
        queries.push(Query::ReportType(report_type.to_string()));
    }
    if let Some(target_type) = matches.get_one::<String>("validation-target-type") {
        queries.push(Query::TargetType(target_type.to_string()));
    }
    if let Some(fingerprint) = matches.get_one::<String>("pipeline-artifact-fingerprint") {
        queries.push(Query::ArtifactFingerprint(fingerprint.to_string()));
    }

    assert!(queries.len() <= QUERY_SELECTOR_LIMIT);
    if queries.len() != 1 {
        return Err(Error::InvalidArguments {
            message: "schema-discovery requires exactly one query selector".to_string(),
        });
    }
    assert_eq!(queries.len(), 1);

    let mut query_iter = queries.into_iter();
    query_iter.next().ok_or_else(|| Error::InvalidArguments {
        message: "schema-discovery requires exactly one query selector".to_string(),
    })
}

fn load_catalog(path: &std::path::Path) -> Result<Catalog> {
    let bytes = read_bounded(path, DISCOVERY_INPUT_MAX_BYTES)?;
    decode_catalog(&bytes, catalog_encoding(path))
}

fn catalog_encoding(path: &std::path::Path) -> CatalogEncoding {
    let extension = path.extension().and_then(std::ffi::OsStr::to_str);
    match extension {
        Some(value) if value.eq_ignore_ascii_case(seaglass_preserves::PRESERVES_TEXT_EXTENSION) => {
            CatalogEncoding::PreservesText
        }
        Some(value)
            if value.eq_ignore_ascii_case(seaglass_preserves::PRESERVES_PACKED_EXTENSION) =>
        {
            CatalogEncoding::PreservesPacked
        }
        _ => CatalogEncoding::Json,
    }
}

fn decode_catalog(bytes: &[u8], encoding: CatalogEncoding) -> Result<Catalog> {
    debug_assert!(bytes.len() <= DISCOVERY_INPUT_MAX_BYTES);
    let catalog = match encoding {
        CatalogEncoding::Json => serde_json::from_slice::<Catalog>(
            crate::cli::commands::strip_utf8_bom(bytes),
        )
        .map_err(|error| Error::InvalidArguments {
            message: format!("invalid discovery catalog JSON: {error}"),
        })?,
        CatalogEncoding::PreservesText => {
            decode_preserves_catalog(bytes, seaglass_preserves::PreservesSyntax::Text)?
        }
        CatalogEncoding::PreservesPacked => {
            decode_preserves_catalog(bytes, seaglass_preserves::PreservesSyntax::Packed)?
        }
    };
    catalog
        .validate()
        .map_err(|error| Error::InvalidArguments {
            message: error.to_string(),
        })?;
    debug_assert!(catalog.validate().is_ok());
    Ok(catalog)
}

fn decode_preserves_catalog(
    bytes: &[u8],
    syntax: seaglass_preserves::PreservesSyntax,
) -> Result<Catalog> {
    let bytes = if syntax == seaglass_preserves::PreservesSyntax::Text {
        crate::cli::commands::strip_utf8_bom(bytes)
    } else {
        bytes
    };
    seaglass_types::pipeline::decode_schema_type_discovery_catalog_preserves(
        bytes,
        syntax,
        seaglass_preserves::PreservesLimits {
            max_input_bytes: DISCOVERY_INPUT_MAX_BYTES,
            ..seaglass_preserves::PreservesLimits::default()
        },
    )
    .map_err(|error| Error::InvalidArguments {
        message: error.to_string(),
    })
}

fn load_table(path: &std::path::Path) -> Result<Table> {
    let bytes = read_bounded(path, DISCOVERY_INPUT_MAX_BYTES)?;
    let table = serde_json::from_slice::<Table>(crate::cli::commands::strip_utf8_bom(&bytes))
        .map_err(|error| Error::InvalidArguments {
            message: format!("invalid discovery table schema JSON: {error}"),
        })?;
    table
        .validate_query_schema()
        .map_err(|error| Error::InvalidArguments {
            message: error.to_string(),
        })?;
    Ok(table)
}

fn read_bounded(path: &std::path::Path, max_bytes: usize) -> Result<Vec<u8>> {
    use std::io::Read;

    assert!(max_bytes > 0);
    let probe_limit =
        max_bytes
            .checked_add(OVERFLOW_PROBE_BYTES)
            .ok_or_else(|| Error::InvalidArguments {
                message: "schema-discovery input limit overflow".to_string(),
            })?;
    let read_limit = u64::try_from(probe_limit).map_err(|error| Error::InvalidArguments {
        message: format!("schema-discovery input limit is not representable: {error}"),
    })?;
    let file = std::fs::File::open(path).map_err(|error| Error::read_failure(path, error))?;
    let mut reader = file.take(read_limit);
    let mut bytes = Vec::with_capacity(probe_limit);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| Error::read_failure(path, error))?;
    if bytes.len() > max_bytes {
        return Err(Error::InvalidArguments {
            message: format!(
                "schema-discovery input {} exceeds byte limit {max_bytes}",
                path.display()
            ),
        });
    }
    assert!(bytes.len() <= max_bytes);
    Ok(bytes)
}

fn query_catalog(catalog: &Catalog, query: &Query) -> Result<Matches> {
    match query {
        Query::Input(path) => {
            let table = load_table(path)?;
            let records = catalog
                .transformations_for_input_schema(&table)
                .into_iter()
                .cloned()
                .collect();
            Ok(Matches::Transformations(records))
        }
        Query::Output(path) => {
            let table = load_table(path)?;
            let records = catalog
                .produced_tables_for_output_schema(&table)
                .into_iter()
                .cloned()
                .collect();
            Ok(Matches::ProducedArtifacts(records))
        }
        Query::ReportType(report_type) => {
            let records = catalog
                .produced_artifacts_for_validation_report_type(report_type)
                .into_iter()
                .cloned()
                .collect();
            Ok(Matches::ProducedArtifacts(records))
        }
        Query::TargetType(target_type) => {
            let records = catalog
                .validation_rules_for_target_type(target_type)
                .into_iter()
                .cloned()
                .collect();
            Ok(Matches::ValidationRules(records))
        }
        Query::ArtifactFingerprint(fingerprint) => {
            let records = catalog
                .transcript_examples_for_pipeline_artifact_fingerprint(fingerprint)
                .into_iter()
                .cloned()
                .collect();
            Ok(Matches::TranscriptExamples(records))
        }
    }
}

#[cfg(test)]
mod tests;
