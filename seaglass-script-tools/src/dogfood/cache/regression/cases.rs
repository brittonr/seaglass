use super::*;

pub(super) fn replay_case(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    run_warmable(repo_root, temp_dir, "cache-fresh.json")?;
    files::remove_file_if_exists(&temp_dir.join("output.csv"))?;
    run_warmable(repo_root, temp_dir, "cache-hit.json")?;
    files::mutate_input_name(&temp_dir.join("input.csv"))?;
    files::remove_file_if_exists(&temp_dir.join("output.csv"))?;
    run_warmable(repo_root, temp_dir, "cache-invalidated.json")?;
    assert_replay_receipts(temp_dir)?;
    files::assert_transformed_output(&temp_dir.join("output.csv"), "ALICIA")
}

fn run_warmable(
    repo_root: &std::path::Path,
    temp_dir: &std::path::Path,
    receipt_file: &'static str,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());
    debug_assert!(!receipt_file.is_empty());

    files::run_cli(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline.ncl",
            "-i",
            "input.csv",
            "-o",
            "output.csv",
            "--enable-cache",
            "--cache-dir",
            "cache-store",
            "--audit-receipt",
            receipt_file,
            "--execution-timestamp",
            EXECUTION_TIMESTAMP,
        ],
    )
}

fn assert_replay_receipts(temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!temp_dir.as_os_str().is_empty());
    debug_assert!(!EXECUTION_TIMESTAMP.is_empty());

    files::assert_receipt_counts(&temp_dir.join("cache-fresh.json"), fresh_expectation())?;
    files::assert_receipt_counts(&temp_dir.join("cache-hit.json"), hit_expectation())?;
    files::assert_receipt_counts(
        &temp_dir.join("cache-invalidated.json"),
        invalidated_expectation(),
    )
}

fn fresh_expectation() -> ReceiptExpectation {
    ReceiptExpectation {
        cache_hits: 0,
        cache_misses: 1,
        cache_enabled: true,
    }
}

fn hit_expectation() -> ReceiptExpectation {
    ReceiptExpectation {
        cache_hits: 1,
        cache_misses: 0,
        cache_enabled: true,
    }
}

fn invalidated_expectation() -> ReceiptExpectation {
    ReceiptExpectation {
        cache_hits: 0,
        cache_misses: 1,
        cache_enabled: true,
    }
}

pub(super) fn disabled_case(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    for (name, content) in [
        ("input-disabled.csv", crate::dogfood::CLI_INPUT),
        ("pipeline-disabled.ncl", crate::dogfood::CLI_PIPELINE),
    ] {
        let path = temp_dir.join(name);
        std::fs::write(&path, content).map_err(|source| Error::WriteFile { path, source })?;
    }
    files::run_cli(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline-disabled.ncl",
            "-i",
            "input-disabled.csv",
            "-o",
            "output-disabled.csv",
            "--audit-receipt",
            "disabled-cache.json",
            "--execution-timestamp",
            EXECUTION_TIMESTAMP,
        ],
    )?;
    files::assert_receipt_counts(
        &temp_dir.join("disabled-cache.json"),
        ReceiptExpectation {
            cache_hits: 0,
            cache_misses: 0,
            cache_enabled: false,
        },
    )?;
    files::assert_transformed_output(&temp_dir.join("output-disabled.csv"), "ALICE")
}

pub(super) fn skip_unchanged_case(
    repo_root: &std::path::Path,
    temp_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    for (name, content) in [
        ("input-skip.csv", crate::dogfood::CLI_INPUT),
        ("pipeline-skip.ncl", crate::dogfood::CLI_PIPELINE),
    ] {
        let path = temp_dir.join(name);
        std::fs::write(&path, content).map_err(|source| Error::WriteFile { path, source })?;
    }
    files::run_cli(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline-skip.ncl",
            "-i",
            "input-skip.csv",
            "-o",
            "output-skip.csv",
            "--skip-unchanged",
            "--execution-timestamp",
            EXECUTION_TIMESTAMP,
        ],
    )?;
    files::remove_file_if_exists(&temp_dir.join("output-skip.csv"))?;
    files::run_cli(
        repo_root,
        temp_dir,
        &[
            "-p",
            "pipeline-skip.ncl",
            "-i",
            "input-skip.csv",
            "-o",
            "output-skip.csv",
            "--skip-unchanged",
            "--execution-timestamp",
            EXECUTION_TIMESTAMP,
        ],
    )?;
    files::assert_transformed_output(&temp_dir.join("output-skip.csv"), "ALICE")
}
