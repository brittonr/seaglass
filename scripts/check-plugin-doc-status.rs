#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Guard current plugin-system docs against over-promoting unsupported plugin host behavior.
//!
//! The pure core classifies lines in memory. The shell only discovers files and reads text.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DISPLAY_LINE_OFFSET: usize = 1;
const CONTEXT_GRACE_LINES: usize = 8;
const SELF_TEST_FLAG: &str = "--self-test";

const SCAN_ROOTS: &[&str] = &[
    "README.md",
    "docs",
    "examples",
    "plugin-templates",
    ".cairn/specs",
];

const SCAN_EXTENSIONS: &[&str] = &["md", "ncl", "js", "py", "json"];

const ALLOWED_CONTEXT_MARKERS: &[&str] = &[
    "unsupported",
    "not supported",
    "future",
    "future work",
    "staged",
    "draft",
    "template only",
    "compatibility-only",
    "compatibility only",
    "does not",
    "do not",
    "not currently",
    "not ",
    "not a ",
    "not an ",
    "no ",
    "without",
    "non-goal",
    "out of scope",
    "denied",
    "reject",
    "rejected",
    "fails closed",
    "deny-by-default",
    "separate change",
    "before implementation",
    "planned",
];

const PLUGIN_CONTEXT_TERMS: &[&str] = &["plugin", "registry", "transformation"];

struct ClaimRule {
    class: &'static str,
    terms: &'static [&'static str],
    scoped_terms: &'static [&'static str],
}

const CLAIM_RULES: &[ClaimRule] = &[
    ClaimRule {
        class: "broad fully-implemented status",
        terms: &["fully implemented"],
        scoped_terms: PLUGIN_CONTEXT_TERMS,
    },
    ClaimRule {
        class: "production plugin host",
        terms: &["production plugin host"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "dynamic plugin loading",
        terms: &["dynamic plugin loading"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "dynamic plugin loader",
        terms: &["dynamic", "plugin", "loader"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "external plugin hosting",
        terms: &["external plugin hosting"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "arbitrary external plugin",
        terms: &["arbitrary external plugin"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "plugin marketplace",
        terms: &["plugin marketplace"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "untrusted code hosting",
        terms: &["untrusted", "code"],
        scoped_terms: &["plugin", "host", "hosting", "execution", "sandbox"],
    },
    ClaimRule {
        class: "unrestricted wasm loading",
        terms: &["unrestricted wasm loading"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "dynamic wasm loader",
        terms: &["dynamic", "wasm", "loader"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "steel plugins wording",
        terms: &["steel plugins"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "steel package loading",
        terms: &["steel", "package", "loading"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "user-installed module loading",
        terms: &["user-installed module"],
        scoped_terms: &[],
    },
    ClaimRule {
        class: "ambient host authority",
        terms: &["ambient", "filesystem", "network"],
        scoped_terms: &["plugin", "steel", "host", "grant", "authority"],
    },
];

#[derive(Debug, Eq, PartialEq)]
struct Finding {
    path: String,
    line_number: usize,
    class: &'static str,
    line: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        return run_self_test();
    }

    match run_scan(Path::new(".")) {
        Ok(findings) => report_findings(findings),
        Err(error) => {
            eprintln!("FAIL: plugin doc status guard could not scan files: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_scan(root: &Path) -> io::Result<Vec<Finding>> {
    let mut files = Vec::new();
    for scan_root in SCAN_ROOTS {
        collect_scan_files(&root.join(scan_root), &mut files)?;
    }
    files.sort();

    let mut findings = Vec::new();
    for file in files {
        let content = fs::read_to_string(&file)?;
        let path = normalize_path(root, &file);
        findings.extend(scan_text(&path, &content));
    }
    Ok(findings)
}

fn collect_scan_files(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    if !path.exists() {
        return Ok(());
    }

    if path.is_file() {
        if should_scan_file(path) {
            files.push(path.to_path_buf());
        }
        return Ok(());
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        entries.push(entry?);
    }
    entries.sort_by_key(|entry| entry.path());

    for entry in entries {
        let child = entry.path();
        if child.is_dir() {
            collect_scan_files(&child, files)?;
        } else if should_scan_file(&child) {
            files.push(child);
        }
    }

    Ok(())
}

fn should_scan_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| SCAN_EXTENSIONS.contains(&extension))
}

fn normalize_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .trim_start_matches("./")
        .to_string()
}

fn scan_text(path: &str, content: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut bounded_context_lines = 0usize;

    for (line_index, line) in content.lines().enumerate() {
        let lower = line.to_lowercase();
        let line_context_allowed = line_has_allowed_context(&lower);
        let inherited_context_allowed = bounded_context_lines > 0;

        for rule in CLAIM_RULES {
            if line_matches_rule(&lower, rule)
                && !line_context_allowed
                && !inherited_context_allowed
            {
                findings.push(Finding {
                    path: path.to_string(),
                    line_number: line_index + DISPLAY_LINE_OFFSET,
                    class: rule.class,
                    line: line.trim().to_string(),
                });
            }
        }

        if line_context_allowed {
            bounded_context_lines = CONTEXT_GRACE_LINES;
        } else if bounded_context_lines > 0 {
            bounded_context_lines -= DISPLAY_LINE_OFFSET;
        }
    }
    findings
}

fn line_matches_rule(lower: &str, rule: &ClaimRule) -> bool {
    all_terms_present(lower, rule.terms)
        && (rule.scoped_terms.is_empty() || any_term_present(lower, rule.scoped_terms))
}

fn all_terms_present(lower: &str, terms: &[&str]) -> bool {
    terms.iter().all(|term| lower.contains(term))
}

fn any_term_present(lower: &str, terms: &[&str]) -> bool {
    terms.iter().any(|term| lower.contains(term))
}

fn line_has_allowed_context(lower: &str) -> bool {
    ALLOWED_CONTEXT_MARKERS
        .iter()
        .any(|marker| lower.contains(marker) || lower.trim_start().starts_with(marker))
}

fn report_findings(findings: Vec<Finding>) -> ExitCode {
    if findings.is_empty() {
        println!("OK: plugin docs stay within shipped/staged/unsupported status boundaries");
        return ExitCode::SUCCESS;
    }

    eprintln!(
        "FAIL: {} plugin documentation over-promotion claim(s) found:",
        findings.len()
    );
    for finding in &findings {
        eprintln!(
            "  {}:{}: {}: {}",
            finding.path, finding.line_number, finding.class, finding.line
        );
    }
    ExitCode::FAILURE
}

fn run_self_test() -> ExitCode {
    let allowed_doc = r#"
Dynamic plugin loading is unsupported future work.
Steel is a bounded built-in evaluator, not external plugin hosting.
The draft template does not provide a production plugin host.
"#;
    let rejected_doc = r#"
Seaglass supports dynamic plugin loading for arbitrary external plugins.
Steel plugins can load user-installed modules.
"#;

    let allowed_findings = scan_text("self-test/allowed.md", allowed_doc);
    let rejected_findings = scan_text("self-test/rejected.md", rejected_doc);
    let expected_rejected_findings = 4usize;

    if !allowed_findings.is_empty() {
        eprintln!("FAIL: self-test allowed fixture produced findings:");
        for finding in &allowed_findings {
            eprintln!("  {finding:?}");
        }
        return ExitCode::FAILURE;
    }

    if rejected_findings.len() != expected_rejected_findings {
        eprintln!(
            "FAIL: self-test rejected fixture produced {} findings, expected {expected_rejected_findings}",
            rejected_findings.len()
        );
        for finding in &rejected_findings {
            eprintln!("  {finding:?}");
        }
        return ExitCode::FAILURE;
    }

    println!("OK: plugin doc status guard self-test covered allowed and rejected claims");
    ExitCode::SUCCESS
}
