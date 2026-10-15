#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Validate the plugin install trust lockfile manifest shape.

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const LOCKFILE_PATH: &str = "docs/plugin-install-lockfile.ncl";
const SELF_TEST_FLAG: &str = "--self-test";
const BLAKE3_HEX_BYTES: usize = 64;

const REQUIRED_FIELDS: &[&str] = &[
    "provider_name",
    "provider_version",
    "abi_version",
    "reference",
    "blake3_hash",
    "allowed_capabilities",
    "policy_fingerprint",
    "product_kind",
    "adapter",
    "provenance",
    "owner",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct LockfileSummary {
    plugin_count: usize,
    hash_count: usize,
    provenance_count: usize,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_test()
    } else {
        run_shell(Path::new(LOCKFILE_PATH))
    };

    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ERROR: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_shell(path: &Path) -> Result<String, String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let summary = validate_lockfile_text(&text)?;
    Ok(format!(
        "OK: plugin install lockfile has {} plugin record(s), {} BLAKE3 hash(es), and {} provenance block(s)",
        summary.plugin_count, summary.hash_count, summary.provenance_count
    ))
}

fn run_self_test() -> Result<String, String> {
    let valid = sample_lockfile();
    validate_lockfile_text(&valid)?;

    let missing_policy = valid.replace(
        "policy_fingerprint = \"policy:declarative-plan-only:v1\",",
        "",
    );
    let missing_policy_error =
        validate_lockfile_text(&missing_policy).expect_err("missing policy fingerprint must fail");
    if !missing_policy_error.contains("policy_fingerprint") {
        return Err(format!(
            "missing policy fixture returned unexpected error: {missing_policy_error}"
        ));
    }

    let bad_hash = valid.replace(
        "0000000000000000000000000000000000000000000000000000000000000000",
        "not-a-blake3-hash",
    );
    let bad_hash_error = validate_lockfile_text(&bad_hash).expect_err("bad BLAKE3 hash must fail");
    if !bad_hash_error.contains("BLAKE3") {
        return Err(format!(
            "bad hash fixture returned unexpected error: {bad_hash_error}"
        ));
    }

    Ok(
        "OK: plugin install lockfile checker self-test covered missing policy and invalid hash"
            .to_string(),
    )
}

fn validate_lockfile_text(text: &str) -> Result<LockfileSummary, String> {
    for field in REQUIRED_FIELDS {
        let token = format!("{field} =");
        if !text.contains(&token) {
            return Err(format!("plugin install lockfile missing field {field}"));
        }
    }

    if !text.contains("PluginInstallLockfile") || !text.contains("PluginInstallRecord") {
        return Err("plugin install lockfile must use typed Nickel contracts".to_string());
    }
    if text.contains("signature_ref") && !text.contains("blake3_hash") {
        return Err("provenance/signature metadata cannot replace BLAKE3 hash".to_string());
    }

    let plugin_count = count_token(text, "provider_name =");
    let provenance_count = count_token(text, "provenance = {");
    let hashes = quoted_values_for_key(text, "blake3_hash");
    if hashes.is_empty() {
        return Err("plugin install lockfile has no BLAKE3 hashes".to_string());
    }
    for hash in &hashes {
        if hash.len() != BLAKE3_HEX_BYTES || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(format!("invalid BLAKE3 hash in plugin lockfile: {hash}"));
        }
    }

    Ok(LockfileSummary {
        plugin_count,
        hash_count: hashes.len(),
        provenance_count,
    })
}

fn quoted_values_for_key(text: &str, key: &str) -> Vec<String> {
    let mut values = Vec::new();
    let prefix = format!("{key} =");
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with(&prefix) {
            continue;
        }
        let quoted = quoted_strings(trimmed);
        if let Some(value) = quoted.first() {
            values.push(value.clone());
        }
    }
    values
}

fn quoted_strings(line: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    for ch in line.chars() {
        if ch == '"' {
            if in_quote {
                values.push(current.clone());
                current.clear();
            }
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            current.push(ch);
        }
    }
    values
}

fn count_token(text: &str, token: &str) -> usize {
    text.match_indices(token).count()
}

fn sample_lockfile() -> String {
    fs::read_to_string(LOCKFILE_PATH).unwrap_or_else(|_| {
        r#"
let PluginInstallRecord = {} in
let PluginInstallLockfile = {} in
{
  plugins = [{
    provider_name = "example-declarative-provider",
    provider_version = "0.1.0",
    abi_version = "seaglass-plugin-abi-v1",
    reference = "host://plugins/example.wasm",
    blake3_hash = "0000000000000000000000000000000000000000000000000000000000000000",
    allowed_capabilities = [ 'pure_transform_plan ],
    policy_fingerprint = "policy:declarative-plan-only:v1",
    product_kind = 'declarative_transform_plan_provider,
    adapter = 'extism_wasm,
    provenance = { signature_ref = "", source = "", signer = "", build_id = "" },
    owner = "plugin-system",
  }],
} | PluginInstallLockfile
"#
        .to_string()
    })
}
