#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"
---

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const SUCCESS_EXIT: u8 = 0;
const FAILURE_EXIT: u8 = 1;
const PIPELINE_SRC: &str = "seaglass-pipeline/src";
const BASELINE_LIB: &str = "seaglass-pipeline/src/lib.rs";
const BASELINE_REASON: &str = "workspace Tiger Style rollout keeps legacy compatibility surfaces explicit while targeted cleanup continues";
const TIGERSTYLE_MARKER: &str = "tigerstyle::";
const ALLOW_MARKER: &str = "allow(";
const INNER_ATTR_PREFIX: &str = "#![";
const PLAIN_ALLOW_PREFIX: &str = "#[allow(";
const CFG_ATTR_MARKER: &str = "cfg_attr(";
const REASON_MARKER: &str = "reason =";
const EXCEPTION_MARKER: &str = "tigerstyle-ratchet-exception:";
const REQUIREMENT_MARKER: &str = "r[";
const SELF_TEST_ARG: &str = "--self-test";
const ROOT_ARG: &str = "--root";
const CURRENT_DIR: &str = ".";
const RUST_EXTENSION: &str = "rs";
const COMMENT_CONTEXT_LINES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    path: String,
    line: usize,
    message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AllowScope {
    BaselineCrateAllow,
    BroadInnerAllow,
    PlainTigerAllow,
    ScopedCfgAttrAllow,
}

fn main() -> ExitCode {
    match run(env::args().collect()) {
        Ok(()) => ExitCode::from(SUCCESS_EXIT),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(FAILURE_EXIT)
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    if args.iter().any(|arg| arg == SELF_TEST_ARG) {
        return run_self_tests();
    }

    let root = root_from_args(&args)?;
    let findings = scan_root(&root)?;
    if findings.is_empty() {
        println!("pipeline Tiger Style broad-allow ratchet: PASS");
        println!("root: {}", root.display());
        println!("baseline allowed: {BASELINE_LIB}");
        return Ok(());
    }

    println!("pipeline Tiger Style broad-allow ratchet: FAIL");
    for finding in &findings {
        println!("{}:{}: {}", finding.path, finding.line, finding.message);
    }
    Err(format!(
        "{} broad Tiger Style allow regression(s) found; add a scoped cfg_attr reason or an active Cairn exception",
        findings.len()
    ))
}

fn root_from_args(args: &[String]) -> Result<PathBuf, String> {
    let mut root = PathBuf::from(CURRENT_DIR);
    let mut index = 1usize;
    while index < args.len() {
        if args[index] == ROOT_ARG {
            let Some(value) = args.get(index + 1) else {
                return Err("--root requires a path".to_string());
            };
            root = PathBuf::from(value);
            index += 2;
        } else {
            index += 1;
        }
    }
    Ok(root)
}

fn scan_root(root: &Path) -> Result<Vec<Finding>, String> {
    let src = root.join(PIPELINE_SRC);
    let mut files = Vec::new();
    collect_rust_files(&src, &mut files)?;
    files.sort();

    let mut findings = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        let relative = relative_path(root, &path);
        findings.extend(classify_content(relative.as_str(), &content));
    }
    Ok(findings)
}

fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("failed to read directory entry: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some(RUST_EXTENSION) {
            files.push(path);
        }
    }
    Ok(())
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn classify_content(path: &str, content: &str) -> Vec<Finding> {
    let lines: Vec<&str> = content.lines().collect();
    let mut findings = Vec::new();
    for (offset, line) in lines.iter().enumerate() {
        if !line.contains(TIGERSTYLE_MARKER) || !line.contains(ALLOW_MARKER) {
            continue;
        }
        match classify_allow(path, &lines, offset) {
            AllowScope::BaselineCrateAllow | AllowScope::ScopedCfgAttrAllow => {}
            AllowScope::BroadInnerAllow => findings.push(Finding {
                path: path.to_string(),
                line: offset + 1,
                message: "broad crate/file Tiger Style allow requires an active Cairn exception".to_string(),
            }),
            AllowScope::PlainTigerAllow => findings.push(Finding {
                path: path.to_string(),
                line: offset + 1,
                message: "plain Tiger Style allow must use compile-safe scoped cfg_attr with reason".to_string(),
            }),
        }
    }
    findings
}

fn classify_allow(path: &str, lines: &[&str], offset: usize) -> AllowScope {
    let line = lines[offset].trim_start();
    if path == BASELINE_LIB && line.starts_with(INNER_ATTR_PREFIX) && line.contains(BASELINE_REASON) {
        return AllowScope::BaselineCrateAllow;
    }
    if line.starts_with(PLAIN_ALLOW_PREFIX) {
        return AllowScope::PlainTigerAllow;
    }
    if line.starts_with(INNER_ATTR_PREFIX) {
        if has_active_exception(lines, offset) {
            return AllowScope::ScopedCfgAttrAllow;
        }
        return AllowScope::BroadInnerAllow;
    }
    if cfg_attr_context_has_reason(lines, offset) {
        return AllowScope::ScopedCfgAttrAllow;
    }
    AllowScope::PlainTigerAllow
}

fn cfg_attr_context_has_reason(lines: &[&str], offset: usize) -> bool {
    let start = offset.saturating_sub(COMMENT_CONTEXT_LINES);
    let end = (offset + COMMENT_CONTEXT_LINES).min(lines.len().saturating_sub(1));
    let context = &lines[start..=end];
    context.iter().any(|line| line.contains(CFG_ATTR_MARKER))
        && context.iter().any(|line| line.contains(REASON_MARKER))
}

fn has_active_exception(lines: &[&str], offset: usize) -> bool {
    let start = offset.saturating_sub(COMMENT_CONTEXT_LINES);
    lines[start..=offset]
        .iter()
        .any(|line| line.contains(EXCEPTION_MARKER) && line.contains(REQUIREMENT_MARKER))
}

fn run_self_tests() -> Result<(), String> {
    assert_passes(
        "scoped cfg_attr passes",
        "seaglass-pipeline/src/executor/example.rs",
        "#[cfg_attr(dylint, allow(tigerstyle::ambient_clock, reason = \"shell timing only\"))]\nfn f() {}\n",
    )?;
    assert_passes(
        "baseline lib allow passes",
        BASELINE_LIB,
        &format!(
            "#![cfg_attr(any(dylint, dylint_lib = \"tigerstyle\"), allow(tigerstyle::magic_number, reason = \"{BASELINE_REASON}\"))]\n"
        ),
    )?;
    assert_fails(
        "plain allow fails",
        "seaglass-pipeline/src/executor/example.rs",
        "#[allow(tigerstyle::magic_number)]\nfn f() {}\n",
    )?;
    assert_fails(
        "new inner allow fails",
        "seaglass-pipeline/src/executor/example.rs",
        "#![cfg_attr(dylint, allow(tigerstyle::magic_number, reason = \"too broad\"))]\n",
    )?;
    assert_passes(
        "active exception passes",
        "seaglass-pipeline/src/executor/example.rs",
        "// tigerstyle-ratchet-exception: r[tigerstyle.pipeline-broad-allow-guard]\n#![cfg_attr(dylint, allow(tigerstyle::magic_number, reason = \"temporary active exception\"))]\n",
    )?;
    println!("pipeline Tiger Style broad-allow ratchet self-test: PASS");
    Ok(())
}

fn assert_passes(name: &str, path: &str, content: &str) -> Result<(), String> {
    let findings = classify_content(path, content);
    if findings.is_empty() {
        return Ok(());
    }
    Err(format!("self-test {name:?} expected pass, got {findings:?}"))
}

fn assert_fails(name: &str, path: &str, content: &str) -> Result<(), String> {
    let findings = classify_content(path, content);
    if findings.is_empty() {
        return Err(format!("self-test {name:?} expected failure"));
    }
    Ok(())
}
