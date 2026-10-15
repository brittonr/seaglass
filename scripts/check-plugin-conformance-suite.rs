#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Validate the plugin/provider conformance suite manifest.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MANIFEST_PATH: &str = "docs/plugin-conformance-suite.ncl";
const SELF_TEST_FLAG: &str = "--self-test";

const REQUIRED_GOOD_KINDS: &[&str] = &[
    "pure_transform_plan",
    "provider_boundary",
    "object_store_s3",
];

const REQUIRED_BAD_IDS: &[&str] = &[
    "malformed-manifest",
    "abi-version-mismatch",
    "invalid-plan",
    "denied-capability",
    "oversized-payload",
    "redaction-leak",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Good,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    package: String,
    binary: String,
    test: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Fixture {
    id: String,
    outcome: Outcome,
    kind: String,
    target: Target,
    diagnostic: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct TargetFact {
    package: String,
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
    let fixtures = parse_manifest(&manifest)?;
    let facts = discover_targets(&fixtures)?;
    validate_fixtures(&fixtures, &facts)?;
    Ok(format!(
        "OK: plugin conformance suite has {} fixtures and {} discovered targets",
        fixtures.len(),
        facts.len()
    ))
}

fn run_self_test() -> Result<String, String> {
    let manifest = sample_manifest();
    let fixtures = parse_manifest(&manifest)?;
    let facts = sample_facts(&fixtures);
    validate_fixtures(&fixtures, &facts)?;

    let missing_bad = manifest.replace("denied-capability", "denied-capability-renamed");
    let missing_fixtures = parse_manifest(&missing_bad)?;
    let missing_error = validate_fixtures(&missing_fixtures, &facts).expect_err("missing bad fixture must fail");
    if !missing_error.contains("denied-capability") {
        return Err(format!("missing bad fixture returned unexpected error: {missing_error}"));
    }

    let unknown_target = manifest.replace("known_positive", "missing_conformance_target");
    let unknown_fixtures = parse_manifest(&unknown_target)?;
    let unknown_error = validate_fixtures(&unknown_fixtures, &facts).expect_err("unknown target must fail");
    if !unknown_error.contains("missing_conformance_target") {
        return Err(format!("unknown target returned unexpected error: {unknown_error}"));
    }

    Ok("OK: plugin conformance checker self-test covered missing bad fixtures and unknown targets".to_string())
}

fn parse_manifest(text: &str) -> Result<Vec<Fixture>, String> {
    let mut fixtures = Vec::new();
    let mut pending: Option<(String, Outcome, String)> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with("good ") || line.starts_with("bad ") {
            let quoted = quoted_strings(line);
            if quoted.len() < 2 {
                return Err(format!("fixture line missing id/kind: {line}"));
            }
            let outcome = if line.starts_with("good ") {
                Outcome::Good
            } else {
                Outcome::Bad
            };
            pending = Some((quoted[0].clone(), outcome, quoted[1].clone()));
            continue;
        }

        if line.starts_with("(target ") {
            let Some((id, outcome, kind)) = pending.take() else {
                return Err(format!("target without fixture: {line}"));
            };
            let quoted = quoted_strings(line);
            if quoted.len() < 3 {
                return Err(format!("target line missing package/binary/test: {line}"));
            }
            let diagnostic = if outcome == Outcome::Good {
                "accepted".to_string()
            } else {
                "negative fixture rejects invalid behavior".to_string()
            };
            fixtures.push(Fixture {
                id,
                outcome,
                kind,
                target: Target {
                    package: quoted[0].clone(),
                    binary: quoted[1].clone(),
                    test: quoted[2].clone(),
                },
                diagnostic,
            });
        }
    }

    if fixtures.is_empty() {
        return Err("manifest contains no conformance fixtures".to_string());
    }
    Ok(fixtures)
}

fn validate_fixtures(fixtures: &[Fixture], facts: &[TargetFact]) -> Result<(), String> {
    let fixture_ids: BTreeSet<_> = fixtures.iter().map(|fixture| fixture.id.as_str()).collect();
    let good_kinds: BTreeSet<_> = fixtures
        .iter()
        .filter(|fixture| fixture.outcome == Outcome::Good)
        .map(|fixture| fixture.kind.as_str())
        .collect();
    let bad_ids: BTreeSet<_> = fixtures
        .iter()
        .filter(|fixture| fixture.outcome == Outcome::Bad)
        .map(|fixture| fixture.id.as_str())
        .collect();

    if fixture_ids.len() != fixtures.len() {
        return Err("duplicate conformance fixture id".to_string());
    }
    for kind in REQUIRED_GOOD_KINDS {
        if !good_kinds.contains(kind) {
            return Err(format!("missing known-good conformance fixture for kind {kind}"));
        }
    }
    for id in REQUIRED_BAD_IDS {
        if !bad_ids.contains(id) {
            return Err(format!("missing required negative conformance fixture {id}"));
        }
    }

    let fact_set: BTreeSet<_> = facts.iter().cloned().collect();
    for fixture in fixtures {
        if fixture.outcome == Outcome::Bad && fixture.diagnostic.trim().is_empty() {
            return Err(format!("negative fixture {} has no diagnostic", fixture.id));
        }
        let normalized = TargetFact {
            package: fixture.target.package.clone(),
            binary: fixture.target.binary.clone(),
            test: test_leaf_name(&fixture.target.test),
        };
        if !fact_set.contains(&normalized) {
            return Err(format!(
                "fixture {} references unknown target {}::{}::{}",
                fixture.id, fixture.target.package, fixture.target.binary, fixture.target.test
            ));
        }
    }
    Ok(())
}

fn discover_targets(fixtures: &[Fixture]) -> Result<Vec<TargetFact>, String> {
    let mut roots = BTreeSet::new();
    for fixture in fixtures {
        roots.insert((fixture.target.package.clone(), fixture.target.binary.clone()));
    }

    let mut facts = Vec::new();
    for (package, binary) in roots {
        for path in target_files(&package, &binary)? {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("read target file {}: {error}", path.display()))?;
            for line in text.lines() {
                if let Some(test) = test_name(line) {
                    facts.push(TargetFact {
                        package: package.clone(),
                        binary: binary.clone(),
                        test,
                    });
                }
            }
        }
    }
    Ok(facts)
}

fn target_files(package: &str, binary: &str) -> Result<Vec<PathBuf>, String> {
    if binary == "lib" {
        return collect_rs_files(&Path::new(package).join("src"));
    }
    Ok(vec![Path::new(package)
        .join("tests")
        .join(format!("{binary}.rs"))])
}

fn collect_rs_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    collect_rs_files_inner(root, &mut files)?;
    Ok(files)
}

fn collect_rs_files_inner(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(path).map_err(|error| format!("read dir {}: {error}", path.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files_inner(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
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

fn test_leaf_name(value: &str) -> String {
    value.rsplit("::").next().unwrap_or(value).to_string()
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

fn sample_facts(fixtures: &[Fixture]) -> Vec<TargetFact> {
    fixtures
        .iter()
        .map(|fixture| TargetFact {
            package: fixture.target.package.clone(),
            binary: fixture.target.binary.clone(),
            test: test_leaf_name(&fixture.target.test),
        })
        .collect()
}

fn sample_manifest() -> String {
    let mut text = String::new();
    for kind in REQUIRED_GOOD_KINDS {
        text.push_str(&format!(
            "good \"good-{kind}\" \"{kind}\" []\n  (target \"pkg\" \"bin\" \"known_positive\"),\n"
        ));
    }
    for id in REQUIRED_BAD_IDS {
        text.push_str(&format!(
            "bad \"{id}\" \"bad-kind\" []\n  (target \"pkg\" \"bin\" \"known_negative\")\n"
        ));
    }
    text
}
