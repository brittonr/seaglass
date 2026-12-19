#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
anyhow = "1"
---

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

const SUCCESS_EXIT: u8 = 0;
const FAILURE_EXIT: u8 = 1;
const REPO_ROOT_MARKER: &str = "Cargo.toml";
const FIXTURE_DIR: &str = "seaglass-pipeline/tests/fixtures";
const CARGO_BIN: &str = "cargo";
const PACKAGE_FLAG: &str = "-p";
const QUIET_FLAG: &str = "-q";
const RUN_COMMAND: &str = "run";
const EXAMPLE_FLAG: &str = "--example";
const RUNTIME_PACKAGE: &str = "seaglass-runtime";
const IN_MEMORY_EXAMPLE: &str = "in_memory";
const RUN_FILE_EXAMPLE: &str = "run_file";
const IN_MEMORY_LABEL: &str = "in_memory example";
const RUN_FILE_LABEL: &str = "run_file example";
const EXPECTED_BACKEND: &str = "backend=polars";
const EXPECTED_NODES: &str = "nodes_executed=1";
const EXPECTED_ROWS: &str = "rows=2";
const EXPECTED_COLUMNS: &str = "columns=1";
const EXPECTED_VALUE_A: &str = "ALICE";
const EXPECTED_VALUE_B: &str = "BOB";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::from(SUCCESS_EXIT),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(FAILURE_EXIT)
        }
    }
}

fn run() -> Result<()> {
    let repo_root = repo_root()?;
    check_in_memory_example(&repo_root)?;
    check_run_file_example(&repo_root)?;
    println!("runtime_example_conformance=ok");
    Ok(())
}

fn check_in_memory_example(repo_root: &Path) -> Result<()> {
    let output = cargo_example(repo_root, IN_MEMORY_EXAMPLE)?;
    let stdout = stdout_text(&output, IN_MEMORY_LABEL)?;
    require_contains(IN_MEMORY_LABEL, &stdout, EXPECTED_BACKEND)?;
    require_contains(IN_MEMORY_LABEL, &stdout, EXPECTED_NODES)?;
    require_contains(IN_MEMORY_LABEL, &stdout, EXPECTED_ROWS)?;
    require_contains(IN_MEMORY_LABEL, &stdout, EXPECTED_VALUE_A)?;
    require_contains(IN_MEMORY_LABEL, &stdout, EXPECTED_VALUE_B)?;
    println!("{IN_MEMORY_LABEL}=ok");
    Ok(())
}

fn check_run_file_example(repo_root: &Path) -> Result<()> {
    let fixture_dir = repo_root.join(FIXTURE_DIR);
    let output = cargo_example(&fixture_dir, RUN_FILE_EXAMPLE)?;
    let stdout = stdout_text(&output, RUN_FILE_LABEL)?;
    require_contains(RUN_FILE_LABEL, &stdout, EXPECTED_BACKEND)?;
    require_contains(RUN_FILE_LABEL, &stdout, EXPECTED_NODES)?;
    require_contains(RUN_FILE_LABEL, &stdout, EXPECTED_ROWS)?;
    require_contains(RUN_FILE_LABEL, &stdout, EXPECTED_COLUMNS)?;
    println!("{RUN_FILE_LABEL}=ok");
    Ok(())
}

fn cargo_example(current_dir: &Path, example: &str) -> Result<Output> {
    let output = Command::new(CARGO_BIN)
        .current_dir(current_dir)
        .args([
            RUN_COMMAND,
            QUIET_FLAG,
            PACKAGE_FLAG,
            RUNTIME_PACKAGE,
            EXAMPLE_FLAG,
            example,
        ])
        .output()
        .with_context(|| format!("failed to start cargo example {example}"))?;
    if output.status.success() {
        Ok(output)
    } else {
        bail!(
            "cargo example {example} failed with status {:?}\nstdout={}\nstderr={}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn stdout_text(output: &Output, label: &str) -> Result<String> {
    String::from_utf8(output.stdout.clone()).with_context(|| format!("{label} stdout not UTF-8"))
}

fn require_contains(label: &str, haystack: &str, needle: &str) -> Result<()> {
    if haystack.contains(needle) {
        Ok(())
    } else {
        bail!("{label} stdout missing `{needle}`\nstdout={haystack}")
    }
}

fn repo_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir().context("read current directory")?;
    loop {
        if dir.join(REPO_ROOT_MARKER).is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("could not find repo root containing {REPO_ROOT_MARKER}");
        }
    }
}
