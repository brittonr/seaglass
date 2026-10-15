mod cli;
mod files;
mod validation;

#[cfg(test)]
mod tests;

const DEFAULT_OUT_DIR: &str = "target/synthetic-data-generator-check";
const EDGE_CSV_NAME: &str = "edge.csv";
const EDGE_ROW_TOTAL: u64 = 4;
const EDGE_SUMMARY_NAME: &str = "edge-summary.json";
const INVALID_CSV_NAME: &str = "invalid.csv";
const INVALID_ROW_TOTAL: u64 = 4;
const INVALID_SUMMARY_NAME: &str = "invalid-summary.json";
const MODE_EDGE: &str = "edge";
const MODE_INVALID: &str = "invalid";
const MODE_VALID: &str = "valid";
const SCHEMA_FILE_NAME: &str = "schema.json";
const SCHEMA_JSON: &str = r#"{
  "name": "orders",
  "columns": [
    {"name": "amount", "primitive_type": "integer", "nullable": false, "integer_range": {"min": 10, "max": 12}},
    {"name": "status", "primitive_type": "string", "nullable": false, "enum_values": ["new", "paid"]},
    {"name": "event_date", "primitive_type": "date", "nullable": false, "date_range": {"min": "2024-01-01", "max": "2024-01-03"}}
  ]
}
"#;
const SEED_DETERMINISTIC: u64 = 42;
const VALID_A_CSV_NAME: &str = "valid-a.csv";
const VALID_B_CSV_NAME: &str = "valid-b.csv";
const VALID_ROW_TOTAL: u64 = 8;
const VALID_SUMMARY_A_NAME: &str = "valid-summary.json";
const VALID_SUMMARY_B_NAME: &str = "valid-summary-b.json";

const GENERATION_SPECS: &[GenerationSpec] = &[
    GenerationSpec {
        rows: VALID_ROW_TOTAL,
        seed: SEED_DETERMINISTIC,
        mode: MODE_VALID,
        output_name: VALID_A_CSV_NAME,
        summary_name: VALID_SUMMARY_A_NAME,
    },
    GenerationSpec {
        rows: VALID_ROW_TOTAL,
        seed: SEED_DETERMINISTIC,
        mode: MODE_VALID,
        output_name: VALID_B_CSV_NAME,
        summary_name: VALID_SUMMARY_B_NAME,
    },
    GenerationSpec {
        rows: EDGE_ROW_TOTAL,
        seed: SEED_DETERMINISTIC,
        mode: MODE_EDGE,
        output_name: EDGE_CSV_NAME,
        summary_name: EDGE_SUMMARY_NAME,
    },
    GenerationSpec {
        rows: INVALID_ROW_TOTAL,
        seed: SEED_DETERMINISTIC,
        mode: MODE_INVALID,
        output_name: INVALID_CSV_NAME,
        summary_name: INVALID_SUMMARY_NAME,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub out_dir: String,
    pub summary_path: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not create {path}: {source}")]
    CreateDir {
        path: String,
        source: std::io::Error,
    },
    #[error("could not remove {path}: {source}")]
    RemoveDir {
        path: String,
        source: std::io::Error,
    },
    #[error("could not write {path}: {source}")]
    WriteFile {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("could not parse JSON {path}: {source}")]
    ParseJson {
        path: String,
        source: serde_json::Error,
    },
    #[error("could not serialize JSON {path}: {source}")]
    SerializeJson {
        path: String,
        source: serde_json::Error,
    },
    #[error("command failed: {0}")]
    Command(#[from] crate::command::Error),
    #[error("valid CSV generation is not deterministic")]
    NonDeterministicValidCsv,
    #[error("expected non-CSV output request to fail")]
    ExpectedBadFormatFailure,
    #[error("bad-format log did not contain `{}`", cli::BAD_FORMAT_MARKER)]
    MissingBadFormatMarker,
    #[error("synthetic data validation failed: {0}")]
    Validation(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GenerationSpec {
    rows: u64,
    seed: u64,
    mode: &'static str,
    output_name: &'static str,
    summary_name: &'static str,
}

pub fn default_out_dir(repo_root: &std::path::Path) -> std::path::PathBuf {
    repo_root.join(DEFAULT_OUT_DIR)
}

pub fn run_check(repo_root: &std::path::Path, out_dir: &std::path::Path) -> Result<Report> {
    files::reset_out_dir(out_dir)?;
    let schema_path = out_dir.join(SCHEMA_FILE_NAME);
    files::write_file(&schema_path, SCHEMA_JSON)?;

    run_generation_matrix(repo_root, out_dir, &schema_path)?;
    files::assert_equal(
        &out_dir.join(VALID_A_CSV_NAME),
        &out_dir.join(VALID_B_CSV_NAME),
    )?;
    cli::assert_bad_format_fails(repo_root, &schema_path, out_dir)?;
    validation::validate_outputs(out_dir)?;
    let check_summary = files::write_check_summary(out_dir)?;

    Ok(Report {
        out_dir: crate::paths::normalize_relative_path(repo_root, out_dir),
        summary_path: crate::paths::normalize_relative_path(repo_root, &check_summary),
    })
}

fn run_generation_matrix(
    repo_root: &std::path::Path,
    out_dir: &std::path::Path,
    schema_path: &std::path::Path,
) -> Result<()> {
    debug_assert!(!GENERATION_SPECS.is_empty());
    debug_assert!(out_dir.components().next().is_some());

    for spec in GENERATION_SPECS {
        cli::run(cli::Request {
            repo_root,
            schema_path,
            rows: spec.rows,
            seed: spec.seed,
            mode: spec.mode,
            out: out_dir.join(spec.output_name),
            summary_json: Some(out_dir.join(spec.summary_name)),
        })?;
    }
    Ok(())
}
