#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Ensure draft plugin templates point at SDK/conformance artifacts.

use std::env;
use std::fs;
use std::process::ExitCode;

const SELF_TEST_FLAG: &str = "--self-test";
const SDK_TOKEN: &str = "seaglass-plugin-sdk";
const CONFORMANCE_TOKEN: &str = "cargo test -p seaglass-plugin-sdk";
const TEMPLATE_PATHS: &[&str] = &[
    "plugin-templates/javascript/src/index.js",
    "plugin-templates/python/plugin.py",
    "plugin-templates/transform_command_schema.ncl",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct TemplateStatus {
    path: String,
    has_sdk_token: bool,
    has_conformance_token: bool,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_test()
    } else {
        run_shell()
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

fn run_shell() -> Result<String, String> {
    let mut statuses = Vec::new();
    for path in TEMPLATE_PATHS {
        let text = fs::read_to_string(path).map_err(|error| format!("read {path}: {error}"))?;
        statuses.push(evaluate_template(path, &text));
    }
    validate_templates(&statuses)?;
    Ok(format!(
        "OK: {} plugin templates reference SDK conformance artifacts",
        statuses.len()
    ))
}

fn run_self_test() -> Result<String, String> {
    let good = vec![
        evaluate_template(
            "good.js",
            "seaglass-plugin-sdk\ncargo test -p seaglass-plugin-sdk\n",
        ),
        evaluate_template(
            "good.py",
            "seaglass-plugin-sdk\ncargo test -p seaglass-plugin-sdk\n",
        ),
    ];
    validate_templates(&good)?;

    let bad = vec![evaluate_template(
        "bad.js",
        "seaglass_types::plugin_limits\n",
    )];
    let error = validate_templates(&bad).expect_err("template without SDK reference must fail");
    if !error.contains("bad.js") || !error.contains(SDK_TOKEN) {
        return Err(format!("bad fixture returned unexpected error: {error}"));
    }

    Ok(
        "OK: plugin SDK template drift checker self-test covered missing SDK references"
            .to_string(),
    )
}

fn evaluate_template(path: &str, text: &str) -> TemplateStatus {
    TemplateStatus {
        path: path.to_string(),
        has_sdk_token: text.contains(SDK_TOKEN),
        has_conformance_token: text.contains(CONFORMANCE_TOKEN),
    }
}

fn validate_templates(statuses: &[TemplateStatus]) -> Result<(), String> {
    for status in statuses {
        if !status.has_sdk_token {
            return Err(format!(
                "{} does not reference {SDK_TOKEN} as the ABI source of truth",
                status.path
            ));
        }
        if !status.has_conformance_token {
            return Err(format!(
                "{} does not reference {CONFORMANCE_TOKEN} for conformance checks",
                status.path
            ));
        }
    }
    Ok(())
}
