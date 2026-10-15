#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Check formula/transformation operation coverage manifest drift.
//!
//! The pure core compares in-memory manifest rows, canonical source inventory,
//! support-state rules, and target facts. The shell only reads the Nickel
//! manifest and Rust test files.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const MANIFEST_PATH: &str = "docs/formula-transformation-coverage.ncl";
const SELF_TEST_FLAG: &str = "--self-test";

const REQUIRED_OPERATION_IDS: &[&str] = &[
    "transformation:RenameColumn",
    "transformation:RemoveColumn",
    "transformation:ReorderColumns",
    "transformation:Filter",
    "transformation:Sort",
    "transformation:Deduplicate",
    "transformation:Join",
    "transformation:ConditionalSplit",
    "formula:arithmetic_multiply",
    "formula:string_concat",
    "formula:case_expression",
    "formula:coalesce",
    "formula:boolean_comparison",
    "formula:abs_function",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestTarget {
    binary: String,
    test: String,
    kind: TargetKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Positive,
    Negative,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CoverageItem {
    id: String,
    supported: bool,
    positives: Vec<TestTarget>,
    negatives: Vec<TestTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TargetFact {
    binary: String,
    test: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_test()
    } else {
        run_shell(Path::new(MANIFEST_PATH))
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

fn run_shell(manifest_path: &Path) -> Result<String, String> {
    let manifest = fs::read_to_string(manifest_path)
        .map_err(|error| format!("read {}: {error}", manifest_path.display()))?;
    let items = parse_manifest(&manifest)?;
    let facts = discover_target_facts(&items)?;
    validate_coverage(&items, &facts)?;
    Ok(format!(
        "OK: formula/transformation coverage manifest has {} rows and {} discovered targets",
        items.len(),
        facts.len()
    ))
}

fn run_self_test() -> Result<String, String> {
    let valid = sample_manifest();
    let items = parse_manifest(&valid)?;
    let facts = sample_target_facts(&items);
    validate_coverage(&items, &facts)?;

    let missing = valid.replace("transformation:RenameColumn", "transformation:RenamedColumn");
    let missing_items = parse_manifest(&missing)?;
    let missing_error = validate_coverage(&missing_items, &facts).expect_err("missing row must fail");
    if !missing_error.contains("transformation:RenameColumn") {
        return Err(format!("missing-row fixture returned unexpected error: {missing_error}"));
    }

    let unknown_target = valid.replace("rename_column_changes_name", "rename_column_missing_test");
    let unknown_items = parse_manifest(&unknown_target)?;
    let unknown_error = validate_coverage(&unknown_items, &facts).expect_err("unknown target must fail");
    if !unknown_error.contains("rename_column_missing_test") {
        return Err(format!("unknown-target fixture returned unexpected error: {unknown_error}"));
    }

    Ok("OK: formula/transformation coverage checker self-test covered missing rows and unknown targets".to_string())
}

fn parse_manifest(text: &str) -> Result<Vec<CoverageItem>, String> {
    let mut items = Vec::new();
    let mut current: Option<CoverageItem> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with("supported_transform ") || line.starts_with("supported_formula ") {
            if let Some(item) = current.take() {
                items.push(item);
            }
            current = Some(CoverageItem {
                id: first_quoted(line)?,
                supported: true,
                positives: Vec::new(),
                negatives: Vec::new(),
            });
            continue;
        }

        if line.starts_with("(target ") {
            let target = parse_target_line(line)?;
            if let Some(item) = current.as_mut() {
                match target.kind {
                    TargetKind::Positive => item.positives.push(target),
                    TargetKind::Negative => item.negatives.push(target),
                }
            }
        }
    }

    if let Some(item) = current {
        items.push(item);
    }

    if items.is_empty() {
        return Err("manifest contains no coverage items".to_string());
    }
    Ok(items)
}

fn parse_target_line(line: &str) -> Result<TestTarget, String> {
    let quoted = quoted_strings(line);
    if quoted.len() < 2 {
        return Err(format!("target line missing binary/test: {line}"));
    }
    let kind = if line.contains("'positive") {
        TargetKind::Positive
    } else if line.contains("'negative") {
        TargetKind::Negative
    } else {
        return Err(format!("target line missing target kind: {line}"));
    };
    Ok(TestTarget {
        binary: quoted[0].clone(),
        test: quoted[1].clone(),
        kind,
    })
}

fn first_quoted(line: &str) -> Result<String, String> {
    quoted_strings(line)
        .into_iter()
        .next()
        .ok_or_else(|| format!("expected quoted string in line: {line}"))
}

fn quoted_strings(line: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut in_quote = false;
    let mut current = String::new();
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

fn validate_coverage(items: &[CoverageItem], facts: &[TargetFact]) -> Result<(), String> {
    let mut by_id = BTreeMap::new();
    for item in items {
        if by_id.insert(item.id.clone(), item).is_some() {
            return Err(format!("duplicate coverage row: {}", item.id));
        }
    }

    for required in REQUIRED_OPERATION_IDS {
        if !by_id.contains_key(*required) {
            return Err(format!("missing manifest row for operation {required}"));
        }
    }

    let fact_set: BTreeSet<_> = facts
        .iter()
        .map(|fact| (fact.binary.as_str(), fact.test.as_str()))
        .collect();

    for item in items {
        if item.supported && item.positives.is_empty() {
            return Err(format!("supported row {} has no positive target", item.id));
        }
        if item.supported && item.negatives.is_empty() {
            return Err(format!("supported row {} has no negative target", item.id));
        }
        for target in item.positives.iter().chain(&item.negatives) {
            if !fact_set.contains(&(target.binary.as_str(), target.test.as_str())) {
                return Err(format!(
                    "coverage row {} references unknown target {}::{}",
                    item.id, target.binary, target.test
                ));
            }
        }
    }

    Ok(())
}

fn discover_target_facts(items: &[CoverageItem]) -> Result<Vec<TargetFact>, String> {
    let mut binaries = BTreeSet::new();
    for item in items {
        for target in item.positives.iter().chain(&item.negatives) {
            binaries.insert(target.binary.clone());
        }
    }

    let mut facts = Vec::new();
    for binary in binaries {
        let path = Path::new("seaglass-pipeline")
            .join("tests")
            .join(format!("{binary}.rs"));
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("read target file {}: {error}", path.display()))?;
        for line in text.lines() {
            if let Some(test) = test_name(line) {
                facts.push(TargetFact {
                    binary: binary.clone(),
                    test,
                });
            }
        }
    }
    Ok(facts)
}

fn test_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("fn ")?;
    let name = rest.split('(').next()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn sample_target_facts(items: &[CoverageItem]) -> Vec<TargetFact> {
    items
        .iter()
        .flat_map(|item| item.positives.iter().chain(&item.negatives))
        .map(|target| TargetFact {
            binary: target.binary.clone(),
            test: target.test.clone(),
        })
        .collect()
}

fn sample_manifest() -> String {
    let mut rows = String::new();
    for id in REQUIRED_OPERATION_IDS {
        let kind = if id.starts_with("formula:") {
            "supported_formula"
        } else {
            "supported_transform"
        };
        rows.push_str(&format!(
            "{kind} \"{id}\"\n  (target \"schema_ops\" \"rename_column_changes_name\" 'positive)\n  (target \"schema_ops\" \"rename_missing_new_name_errors\" 'negative)\n"
        ));
    }
    rows
}
