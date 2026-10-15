use super::*;

pub(super) fn output_case(
    repo_root: &std::path::Path,
    temp_dir: &std::path::Path,
    format: Kind,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let format_name = format.as_str();
    let output_file = format!("output.{format_name}");
    files::make_pipeline(files::PipelineRequest {
        source: &temp_dir.join("pipeline.ncl"),
        target: &temp_dir.join(format!("pipeline-{format_name}.ncl")),
        format: format.pipeline_format(),
        output: &output_file,
    })?;
    files::run_headless(
        repo_root,
        temp_dir,
        &[
            "-p",
            &format!("pipeline-{format_name}.ncl"),
            "-i",
            "input.csv",
            "--report-json",
            &format!("report-{format_name}.json"),
            "--audit-receipt",
            &format!("receipt-{format_name}.json"),
        ],
    )?;

    files::assert_non_empty(&temp_dir.join(&output_file))?;
    files::assert_non_empty(&temp_dir.join(format!("report-{format_name}.json")))?;
    files::assert_non_empty(&temp_dir.join(format!("receipt-{format_name}.json")))?;
    match format {
        Kind::Json => files::assert_json_output(&temp_dir.join(output_file)),
        Kind::Parquet => files::assert_parquet_output(&temp_dir.join(output_file)),
        Kind::Xml => files::assert_xml_output(&temp_dir.join(output_file)),
        Kind::Xlsx => files::assert_xlsx_output(&temp_dir.join(output_file)),
    }
}

pub(super) fn compat_case(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    files::run_cli(
        repo_root,
        temp_dir,
        &["convert", "pipeline.ncl", "pipeline.json"],
    )?;
    files::run_cli(
        repo_root,
        temp_dir,
        &["convert", "pipeline.json", "pipeline.sg"],
    )?;
    files::run_cli(
        repo_root,
        temp_dir,
        &["convert", "pipeline.sg", "roundtrip.ncl"],
    )?;
    files::run_headless(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline.json",
            "-i",
            "input.csv",
            "-o",
            "compat-json-output.csv",
            "--report-json",
            "compat-json-report.json",
            "--audit-receipt",
            "compat-json-receipt.json",
        ],
    )?;
    files::run_headless(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline.sg",
            "-i",
            "input.csv",
            "-o",
            "compat-sg-output.csv",
            "--report-json",
            "compat-sg-report.json",
            "--audit-receipt",
            "compat-sg-receipt.json",
        ],
    )?;

    files::assert_transformed_output(&temp_dir.join("compat-json-output.csv"), "ALICE")?;
    files::assert_transformed_output(&temp_dir.join("compat-json-output.csv"), "BOB")?;
    files::assert_transformed_output(&temp_dir.join("compat-sg-output.csv"), "ALICE")?;
    files::assert_transformed_output(&temp_dir.join("compat-sg-output.csv"), "BOB")?;
    files::assert_non_empty(&temp_dir.join("roundtrip.ncl"))
}
