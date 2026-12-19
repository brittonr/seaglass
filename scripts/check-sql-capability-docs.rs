#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Deterministic SQL capability-claim audit for product-facing docs/examples.
//!
//! The shared SQL engine is the Polars-backed `WasmEngine`. Autocomplete metadata
//! can contain registry-only/planned helpers, but user-facing docs must not present
//! those helpers as executable shared-engine support unless they are explicitly
//! marked registry-only/planned or backed by shared-engine tests.

use std::fs;
use std::process::ExitCode;

const AUDITED_PATHS: &[&str] = &[
    "seaglass-sql/README.md",
    "docs/SEAGLASS_EXPRESSION_LANGUAGE.md",
    "docs/transformations.md",
    "examples/sql_autocomplete_usage.md",
];

const BROAD_REFERENCE_PATHS: &[&str] = &["docs/SEAGLASS_EXPRESSION_LANGUAGE.md"];
const BROAD_REFERENCE_MARKER: &str = "registry-only/planned examples and is not, by itself, an executable shared-engine support matrix";
const TOKEN_SCAN_PATHS: &[&str] = &[
    "seaglass-sql/README.md",
    "examples/sql_autocomplete_usage.md",
];

const REGISTRY_ONLY_TOKENS: &[&str] = &[
    "COUNT_DISTINCT",
    "COUNT_NULL",
    "NULL_RATE",
    "CORR",
    "COVAR",
    "TODAY",
    "DATE_DIFF",
    "DATEDIFF",
    "DATE_ADD",
    "TO_INT",
    "TO_FLOAT",
    "TO_STRING",
    "TO_DATE",
    "TO_DATETIME",
    "TO_BOOLEAN",
    "TRY_CAST",
    "IS_EMAIL",
    "IS_PHONE",
    "IS_URL",
    "IS_UUID",
    "IS_NUMERIC",
    "IS_ALPHA",
    "IS_ALPHANUMERIC",
    "REGEX_EXTRACT",
    "REGEX_MATCH",
    "REGEX_REPLACE",
    "REGEX_SPLIT",
    "FUZZY_MATCH",
    "SIMILARITY_SCORE",
    "SOUNDEX",
    "LEVENSHTEIN",
    "ROW_NUMBER",
    "DENSE_RANK",
    "LAG",
    "LEAD",
    "FIRST_VALUE",
    "LAST_VALUE",
    "NTH_VALUE",
    "CUM_SUM",
    "CUM_MIN",
    "CUM_MAX",
    "CUM_COUNT",
];

const STALE_BACKEND_PATTERNS: &[&str] = &[
    "NativeEngine",
    "DataFusion",
    "native SQL engine",
    "separate native",
];

const ALLOW_CONTEXT: &[&str] = &[
    "registry-only",
    "planned",
    "autocomplete",
    "not executable",
    "not currently executable",
    "not shared-engine support",
    "must not be treated as guaranteed executable support",
];

fn main() -> ExitCode {
    let mut findings = Vec::new();

    for path in AUDITED_PATHS {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) => {
                findings.push(format!("{path}: could not read audited surface: {error}"));
                continue;
            }
        };

        for (index, line) in content.lines().enumerate() {
            let line_number = index + 1;
            let lower = line.to_lowercase();
            let allowed = ALLOW_CONTEXT.iter().any(|marker| lower.contains(marker));

            for pattern in STALE_BACKEND_PATTERNS {
                if line.contains(pattern) && !allowed {
                    findings.push(format!(
                        "{path}:{line_number}: stale backend-specific SQL claim: {pattern}"
                    ));
                }
            }

            if allowed {
                continue;
            }

            if !scans_registry_only_tokens(path) {
                continue;
            }

            let upper = line.to_ascii_uppercase();
            for token in REGISTRY_ONLY_TOKENS {
                if contains_identifier(&upper, token) {
                    findings.push(format!(
                        "{path}:{line_number}: registry-only SQL helper is not marked planned/registry-only: {token}"
                    ));
                }
            }
        }

        if is_broad_reference(path) && !content.contains(BROAD_REFERENCE_MARKER) {
            findings.push(format!(
                "{path}: missing broad-reference registry-only/planned support disclaimer"
            ));
        }
    }

    if findings.is_empty() {
        println!(
            "sql capability docs audit passed: {} surfaces",
            AUDITED_PATHS.len()
        );
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "FAIL: {} SQL capability doc drift finding(s):",
            findings.len()
        );
        for finding in findings {
            eprintln!("  {finding}");
        }
        ExitCode::FAILURE
    }
}

fn is_broad_reference(path: &str) -> bool {
    BROAD_REFERENCE_PATHS.contains(&path)
}

fn scans_registry_only_tokens(path: &str) -> bool {
    TOKEN_SCAN_PATHS.contains(&path)
}

fn contains_identifier(line: &str, token: &str) -> bool {
    let mut remainder = line;
    while let Some(index) = remainder.find(token) {
        let before = index
            .checked_sub(1)
            .and_then(|before_index| remainder.as_bytes().get(before_index))
            .copied();
        let after = remainder.as_bytes().get(index + token.len()).copied();

        if !is_ident_byte(before) && !is_ident_byte(after) {
            return true;
        }

        remainder = &remainder[index + token.len()..];
    }

    false
}

fn is_ident_byte(value: Option<u8>) -> bool {
    matches!(value, Some(byte) if byte.is_ascii_alphanumeric() || byte == b'_')
}
