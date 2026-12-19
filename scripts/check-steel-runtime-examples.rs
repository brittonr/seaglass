#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
anyhow = "1"
---

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SUCCESS_EXIT: u8 = 0;
const FAILURE_EXIT: u8 = 1;
const REPO_ROOT_MARKER: &str = "Cargo.toml";
const CARGO_BIN: &str = "cargo";
const TEST_COMMAND: &str = "test";
const PACKAGE_FLAG: &str = "-p";
const FEATURES_FLAG: &str = "--features";
const EXAMPLES_FLAG: &str = "--examples";
const RUNTIME_PACKAGE: &str = "seaglass-runtime";
const STEEL_ENGINE_FEATURE: &str = "steel-engine";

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
    let status = Command::new(CARGO_BIN)
        .current_dir(&repo_root)
        .env(
            "RUSTC_WRAPPER",
            std::env::var("RUSTC_WRAPPER").unwrap_or_default(),
        )
        .env(
            "CARGO_INCREMENTAL",
            std::env::var("CARGO_INCREMENTAL").unwrap_or_else(|_| "0".to_string()),
        )
        .args([
            TEST_COMMAND,
            PACKAGE_FLAG,
            RUNTIME_PACKAGE,
            FEATURES_FLAG,
            STEEL_ENGINE_FEATURE,
            EXAMPLES_FLAG,
        ])
        .status()
        .context("failed to start Steel runtime example cargo test")?;

    if status.success() {
        println!("steel_runtime_examples=ok");
        Ok(())
    } else {
        bail!("Steel runtime example cargo test failed with status {status}")
    }
}

fn repo_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir().context("read current directory")?;
    loop {
        if is_repo_root(&dir) {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("could not find repository root containing {REPO_ROOT_MARKER}");
        }
    }
}

fn is_repo_root(path: &Path) -> bool {
    path.join(REPO_ROOT_MARKER).is_file()
}
