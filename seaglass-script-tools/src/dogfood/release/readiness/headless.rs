use super::*;

pub(super) fn run(
    repo_root: &std::path::Path,
    cargo_target_dir: &str,
    log: &std::path::Path,
) -> std::result::Result<(), i32> {
    let tmp_base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let tmp = io::tempfile_like_dir(
        std::path::Path::new(&tmp_base),
        "seaglass-dogfood-readiness",
    )
    .map_err(|_| 1)?;
    let result = run_inner(repo_root, cargo_target_dir, &tmp, log);
    let cleanup_result = std::fs::remove_dir_all(&tmp);
    match (result, cleanup_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(code), Ok(())) => Err(code),
        (Ok(()), Err(_error)) => Err(1),
        (Err(code), Err(_error)) => Err(code),
    }
}

fn run_inner(
    repo_root: &std::path::Path,
    cargo_target_dir: &str,
    tmp: &std::path::Path,
    log: &std::path::Path,
) -> std::result::Result<(), i32> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!cargo_target_dir.is_empty());

    std::fs::copy(
        repo_root.join("examples/audit-receipts/pipeline.ncl"),
        tmp.join("pipeline.ncl"),
    )
    .map_err(|_| 1)?;
    std::fs::copy(
        repo_root.join("examples/audit-receipts/input.csv"),
        tmp.join("input.csv"),
    )
    .map_err(|_| 1)?;
    let command = state::GateCommand::new(
        "cargo",
        &[
            "run",
            "--manifest-path",
            &repo_root.join("Cargo.toml").display().to_string(),
            "-p",
            "seaglass-cli",
            "--bin",
            "seaglass-run",
            "--",
            "-p",
            "pipeline.ncl",
            "-i",
            "input.csv",
            "-o",
            "output.csv",
            "--audit-receipt",
            "headless-receipt.json",
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
            "--report-json",
            "headless-summary.json",
        ],
    )
    .env("CARGO_TARGET_DIR", cargo_target_dir)
    .env("RUSTC_WRAPPER", "");
    let mut process = std::process::Command::new(&command.program);
    process.args(&command.args).current_dir(tmp);
    for (key, value) in &command.env {
        process.env(key, value);
    }
    let output = process.output().map_err(|_| 127)?;
    io::write_process_output(log, &output.stdout, &output.stderr).map_err(|_| 1)?;
    if !output.status.success() {
        return Err(output.status.code().unwrap_or(1));
    }
    let output_csv = std::fs::read_to_string(tmp.join("output.csv")).map_err(|_| 1)?;
    if !output_csv.contains("ALICE") || !output_csv.contains("BOB") {
        return Err(1);
    }
    let summary_text = std::fs::read_to_string(tmp.join("headless-summary.json")).map_err(|_| 1)?;
    let summary: serde_json::Value = serde_json::from_str(&summary_text).map_err(|_| 1)?;
    if summary["receipt"]["available"] != serde_json::Value::Bool(true)
        || summary["receipt"]["kind"] != serde_json::Value::String("success".to_string())
        || summary["receipt"]["path"]
            != serde_json::Value::String("headless-receipt.json".to_string())
    {
        return Err(1);
    }
    Ok(())
}
