#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[dependencies]
---

//! Deterministic stale-format audit for product-facing docs/help/spec text.
//!
//! Fails on current TOML-authored quick starts unless explicitly marked legacy.
//! Scans README.md, docs/embedded-runtime.md, and CLI app_builder.rs.

use std::fs;
use std::process::ExitCode;

const SCAN_PATHS: &[&str] = &[
    "README.md",
    "docs/embedded-runtime.md",
    "seaglass-cli/src/cli/app_builder.rs",
];

const STALE_TOML_PATTERNS: &[&str] = &[
    "pipeline.toml",
    "Pipeline definition file (TOML)",
    "Pipeline TOML",
    "TOML format",
    "TOML syntax",
    "example_pipeline.toml",
];

const LEGACY_MARKER: &str = "legacy";

fn main() -> ExitCode {
    let mut findings = Vec::new();

    for path in SCAN_PATHS {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("WARN: could not read {path}: {e}");
                continue;
            }
        };

        for (line_number, line) in content.lines().enumerate() {
            let lower = line.to_lowercase();
            if lower.contains(LEGACY_MARKER) {
                continue;
            }
            for pattern in STALE_TOML_PATTERNS {
                if line.contains(pattern) {
                    findings.push(format!(
                        "{path}:{}: stale TOML reference: {pattern}",
                        line_number + 1
                    ));
                }
            }
        }
    }

    if findings.is_empty() {
        println!("OK: no stale TOML-authored references in product-facing docs");
        ExitCode::SUCCESS
    } else {
        eprintln!("FAIL: {} stale TOML-authored reference(s) found:", findings.len());
        for finding in &findings {
            eprintln!("  {finding}");
        }
        ExitCode::FAILURE
    }
}
