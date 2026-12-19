#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::example::true_e2e_demo::packet::{
    build_packet, BrowserEvidenceInput, BrowserEvidenceStatus, PacketInput, DEFAULT_OUTPUT_CSV,
    DEFAULT_OUTPUT_ROOT, DEFAULT_PACKET_JSON, DEFAULT_PACKET_MARKDOWN, DEFAULT_RECEIPT_JSON,
    DEFAULT_REPORT_JSON, EXPECTED_OUTPUT_CSV, EXPECTED_REPORT_FACTS_JSON, INPUT_CSV, PIPELINE_NCL,
};

const ARG_STEP: usize = 1;
const FAILURE_EXIT_CODE: u8 = 1;
const ROOT_ENV: &str = "ROOT";
const USAGE: &str = "usage: build-true-e2e-demo-packet [--output-root DIR] [--output-csv PATH] [--report-json PATH] [--receipt-json PATH] [--packet-json PATH] [--packet-md PATH] [--browser-success-screenshot PATH] [--browser-failure-bundle PATH] [--browser-export PATH] [--browser-command TEXT] [--browser-blocked REASON] [--claim CLAIM]";

#[derive(Debug, Clone)]
struct Options {
    output_root: String,
    output_csv: String,
    report_json: String,
    receipt_json: Option<String>,
    packet_json: String,
    packet_markdown: String,
    browser_success_screenshot: Option<String>,
    browser_failure_bundle: Option<String>,
    browser_exports: Vec<String>,
    browser_command: Option<String>,
    browser_blocked_reason: Option<String>,
    support_claims: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            output_root: DEFAULT_OUTPUT_ROOT.to_owned(),
            output_csv: DEFAULT_OUTPUT_CSV.to_owned(),
            report_json: DEFAULT_REPORT_JSON.to_owned(),
            receipt_json: Some(DEFAULT_RECEIPT_JSON.to_owned()),
            packet_json: DEFAULT_PACKET_JSON.to_owned(),
            packet_markdown: DEFAULT_PACKET_MARKDOWN.to_owned(),
            browser_success_screenshot: None,
            browser_failure_bundle: None,
            browser_exports: Vec::new(),
            browser_command: None,
            browser_blocked_reason: None,
            support_claims: Vec::new(),
        }
    }
}

fn main() -> std::process::ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(message) => {
            println!("{message}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("build-true-e2e-demo-packet failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<String, Error> {
    let options = parse_args(args)?;
    let repo_root = resolve_repo_root()?;
    let input_csv = read_repo_file(&repo_root, INPUT_CSV)?;
    let pipeline_ncl = read_repo_file(&repo_root, PIPELINE_NCL)?;
    let expected_output_csv = read_repo_file(&repo_root, EXPECTED_OUTPUT_CSV)?;
    let expected_report_facts_json = read_repo_file(&repo_root, EXPECTED_REPORT_FACTS_JSON)?;
    let output_csv = read_repo_file(&repo_root, &options.output_csv)?;
    let report_json = read_repo_file(&repo_root, &options.report_json)?;
    let receipt_json = options
        .receipt_json
        .as_deref()
        .map(|path| read_repo_file(&repo_root, path))
        .transpose()?;

    let browser_export_refs = options
        .browser_exports
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let support_claim_refs = options
        .support_claims
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let packet = build_packet(PacketInput {
        output_root: &options.output_root,
        input_csv_path: INPUT_CSV,
        pipeline_path: PIPELINE_NCL,
        expected_output_path: EXPECTED_OUTPUT_CSV,
        expected_report_facts_path: EXPECTED_REPORT_FACTS_JSON,
        output_csv_path: &options.output_csv,
        report_json_path: &options.report_json,
        receipt_json_path: options.receipt_json.as_deref(),
        packet_json_path: &options.packet_json,
        packet_markdown_path: &options.packet_markdown,
        input_csv: &input_csv,
        pipeline_ncl: &pipeline_ncl,
        expected_output_csv: &expected_output_csv,
        expected_report_facts_json: &expected_report_facts_json,
        output_csv: &output_csv,
        report_json: &report_json,
        receipt_json: receipt_json.as_deref(),
        browser_evidence: BrowserEvidenceInput {
            status: browser_status(&options),
            success_screenshot_path: options.browser_success_screenshot.as_deref(),
            failure_bundle_path: options.browser_failure_bundle.as_deref(),
            export_paths: browser_export_refs,
            browser_command: options.browser_command.as_deref(),
            blocked_reason: options.browser_blocked_reason.as_deref(),
        },
        support_claims: support_claim_refs,
    })?;

    write_repo_file(&repo_root, &options.packet_json, &packet.json)?;
    write_repo_file(&repo_root, &options.packet_markdown, &packet.markdown)?;
    Ok(format!(
        "true E2E demo packet written: json={} markdown={} fingerprint={}",
        options.packet_json, options.packet_markdown, packet.fingerprint.digest
    ))
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, Error> {
    let args = args.into_iter().collect::<Vec<_>>();
    let mut options = Options::default();
    let mut index = 0_usize;
    while index < args.len() {
        match args[index].as_str() {
            "--output-root" => {
                options.output_root = next_value(&args, &mut index, "--output-root")?;
            }
            "--output-csv" => options.output_csv = next_value(&args, &mut index, "--output-csv")?,
            "--report-json" => {
                options.report_json = next_value(&args, &mut index, "--report-json")?;
            }
            "--receipt-json" => {
                options.receipt_json = Some(next_value(&args, &mut index, "--receipt-json")?);
            }
            "--no-receipt" => options.receipt_json = None,
            "--packet-json" => {
                options.packet_json = next_value(&args, &mut index, "--packet-json")?;
            }
            "--packet-md" => {
                options.packet_markdown = next_value(&args, &mut index, "--packet-md")?;
            }
            "--browser-success-screenshot" => {
                options.browser_success_screenshot = Some(next_value(
                    &args,
                    &mut index,
                    "--browser-success-screenshot",
                )?);
            }
            "--browser-failure-bundle" => {
                options.browser_failure_bundle =
                    Some(next_value(&args, &mut index, "--browser-failure-bundle")?);
            }
            "--browser-export" => {
                options
                    .browser_exports
                    .push(next_value(&args, &mut index, "--browser-export")?);
            }
            "--browser-command" => {
                options.browser_command = Some(next_value(&args, &mut index, "--browser-command")?);
            }
            "--browser-blocked" => {
                options.browser_blocked_reason =
                    Some(next_value(&args, &mut index, "--browser-blocked")?);
            }
            "--claim" => options
                .support_claims
                .push(next_value(&args, &mut index, "--claim")?),
            "--help" | "-h" => return Err(Error::Usage),
            other => return Err(Error::UnknownArgument(other.to_owned())),
        }
        index = index.saturating_add(ARG_STEP);
    }
    Ok(options)
}

fn next_value(args: &[String], index: &mut usize, flag: &'static str) -> Result<String, Error> {
    *index = index.saturating_add(ARG_STEP);
    args.get(*index)
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(Error::MissingValue(flag))
}

fn browser_status(options: &Options) -> BrowserEvidenceStatus {
    if options.browser_blocked_reason.is_some() {
        return BrowserEvidenceStatus::Blocked;
    }
    if options.browser_success_screenshot.is_some()
        || options.browser_failure_bundle.is_some()
        || !options.browser_exports.is_empty()
        || options.browser_command.is_some()
    {
        return BrowserEvidenceStatus::Present;
    }
    BrowserEvidenceStatus::Missing
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Error> {
    if let Ok(root) = std::env::var(ROOT_ENV) {
        return Ok(std::path::PathBuf::from(root));
    }
    seaglass_script_tools::paths::current_repo_root()
        .map_err(|error| Error::ResolveRepoRoot(error.to_string()))
}

fn read_repo_file(repo_root: &std::path::Path, path: &str) -> Result<String, Error> {
    let full_path = repo_root.join(path);
    std::fs::read_to_string(&full_path).map_err(|source| Error::ReadFile {
        path: path.to_owned(),
        source,
    })
}

fn write_repo_file(repo_root: &std::path::Path, path: &str, content: &str) -> Result<(), Error> {
    let full_path = repo_root.join(path);
    if let Some(parent) = full_path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::WriteFile {
            path: path.to_owned(),
            source,
        })?;
    }
    std::fs::write(&full_path, content).map_err(|source| Error::WriteFile {
        path: path.to_owned(),
        source,
    })
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("unknown argument: {0}\n{USAGE}")]
    UnknownArgument(String),
    #[error("missing value for {0}\n{USAGE}")]
    MissingValue(&'static str),
    #[error("failed to resolve repository root: {0}")]
    ResolveRepoRoot(String),
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to write {path}: {source}")]
    WriteFile {
        path: String,
        source: std::io::Error,
    },
    #[error(transparent)]
    Packet(#[from] seaglass_script_tools::example::true_e2e_demo::packet::PacketError),
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_EXPORT_COUNT: usize = 1;

    #[test]
    fn parse_args_defaults_to_standard_paths() {
        let options = parse_args(Vec::<String>::new()).expect("defaults parse");

        assert_eq!(options.output_root, DEFAULT_OUTPUT_ROOT);
        assert_eq!(options.output_csv, DEFAULT_OUTPUT_CSV);
        assert_eq!(options.report_json, DEFAULT_REPORT_JSON);
        assert_eq!(options.receipt_json, Some(DEFAULT_RECEIPT_JSON.to_owned()));
        assert_eq!(options.packet_json, DEFAULT_PACKET_JSON);
        assert_eq!(options.packet_markdown, DEFAULT_PACKET_MARKDOWN);
    }

    #[test]
    fn parse_args_accepts_browser_artifacts_and_claims() {
        let args = strings(&[
            "--output-root",
            "target/demo",
            "--browser-success-screenshot",
            "target/demo/success.png",
            "--browser-export",
            "target/demo/export.ncl",
            "--browser-command",
            "cargo nextest run demo",
            "--claim",
            "reviewer-handoff",
        ]);

        let options = parse_args(args).expect("args parse");

        assert_eq!(options.output_root, "target/demo");
        assert_eq!(
            options.browser_success_screenshot,
            Some("target/demo/success.png".to_owned())
        );
        assert_eq!(options.browser_exports.len(), EXPECTED_EXPORT_COUNT);
        assert_eq!(browser_status(&options), BrowserEvidenceStatus::Present);
    }

    #[test]
    fn parse_args_rejects_missing_value() {
        let error = parse_args(strings(&["--output-root"])).expect_err("missing value fails");

        assert!(matches!(error, Error::MissingValue("--output-root")));
    }

    #[test]
    fn parse_args_rejects_unknown_argument() {
        let error = parse_args(strings(&["--unknown"])).expect_err("unknown arg fails");

        assert!(matches!(error, Error::UnknownArgument(_)));
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }
}
