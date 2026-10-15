#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Validate the typed determinism proof map and generated Markdown view.
//!
//! Functional core: parse in-memory Nickel-shaped rows, validate proof/non-proof
//! contracts, and render Markdown. The shell only reads files and prints errors.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const MAP_PATH: &str = "docs/determinism-proof-map.ncl";
const VIEW_PATH: &str = "docs/determinism-proof-map.md";
const JSON_VIEW_PATH: &str = "docs/determinism-proof-map.json";
const SELF_TEST_FLAG: &str = "--self-test";
const WRITE_VIEWS_FLAG: &str = "--write-views";
const PROOF_GRADE: &str = "proof-grade";
const COMPAT_SHELL: &str = "compat-shell";
const OBSERVATIONAL_ONLY: &str = "observational-only";
const UNSUPPORTED: &str = "unsupported";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Surface {
    id: String,
    owner: String,
    classification: String,
    reason: String,
    explicit_facts: Vec<String>,
    receipt_fields: Vec<String>,
    positive_tests: Vec<String>,
    negative_tests: Vec<String>,
    verification_command: String,
    boundary_references: Vec<String>,
    non_substitution_note: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_test()
    } else if args.iter().any(|arg| arg == WRITE_VIEWS_FLAG) {
        write_views_shell(
            Path::new(MAP_PATH),
            Path::new(VIEW_PATH),
            Path::new(JSON_VIEW_PATH),
        )
    } else {
        run_shell(Path::new(MAP_PATH), Path::new(VIEW_PATH))
    };

    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run_shell(map_path: &Path, view_path: &Path) -> Result<String, String> {
    let surfaces = validated_surfaces_from_path(map_path)?;
    let expected = render_markdown(&surfaces);
    let actual = fs::read_to_string(view_path)
        .map_err(|error| format!("failed to read {}: {error}", view_path.display()))?;
    if actual != expected {
        return Err(format!(
            "{} is stale; regenerate from {}",
            view_path.display(),
            map_path.display()
        ));
    }
    let json_path = Path::new(JSON_VIEW_PATH);
    let expected_json = render_json_view(&surfaces);
    let actual_json = fs::read_to_string(json_path)
        .map_err(|error| format!("failed to read {}: {error}", json_path.display()))?;
    if actual_json != expected_json {
        return Err(format!(
            "{} is stale; regenerate from {}",
            json_path.display(),
            map_path.display()
        ));
    }
    Ok(format!(
        "determinism proof map ok: {} surfaces validated",
        surfaces.len()
    ))
}

fn write_views_shell(
    map_path: &Path,
    view_path: &Path,
    json_path: &Path,
) -> Result<String, String> {
    let surfaces = validated_surfaces_from_path(map_path)?;
    fs::write(view_path, render_markdown(&surfaces))
        .map_err(|error| format!("failed to write {}: {error}", view_path.display()))?;
    fs::write(json_path, render_json_view(&surfaces))
        .map_err(|error| format!("failed to write {}: {error}", json_path.display()))?;
    Ok(format!(
        "determinism proof map views regenerated: {}, {}",
        view_path.display(),
        json_path.display()
    ))
}

fn validated_surfaces_from_path(map_path: &Path) -> Result<Vec<Surface>, String> {
    let map = fs::read_to_string(map_path)
        .map_err(|error| format!("failed to read {}: {error}", map_path.display()))?;
    let surfaces = parse_surfaces(&map)?;
    validate_surfaces(&surfaces)?;
    Ok(surfaces)
}

fn parse_surfaces(input: &str) -> Result<Vec<Surface>, String> {
    let mut surfaces = Vec::new();
    let mut in_surfaces = false;
    let mut current: Option<Surface> = None;
    let mut array_key: Option<String> = None;
    let mut array_values = Vec::new();

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if !in_surfaces {
            if line.starts_with("surfaces") && line.contains('[') {
                in_surfaces = true;
            }
            continue;
        }

        if let Some(key) = array_key.as_ref() {
            array_values.extend(quoted_strings(line));
            if line.contains(']') {
                if let Some(surface) = current.as_mut() {
                    assign_array(surface, key, std::mem::take(&mut array_values))?;
                }
                array_key = None;
            }
            continue;
        }

        if line == "{" {
            current = Some(Surface::default());
            continue;
        }
        if line == "}," || line == "}" {
            if let Some(surface) = current.take() {
                surfaces.push(surface);
                continue;
            }
            if line == "}" {
                break;
            }
        }
        let Some(surface) = current.as_mut() else {
            continue;
        };
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_end_matches(',');
            if value.starts_with('[') {
                let strings = quoted_strings(value);
                if value.contains(']') {
                    assign_array(surface, key, strings)?;
                } else {
                    array_key = Some(key.to_string());
                    array_values = strings;
                }
                continue;
            }
            assign_scalar(surface, key, value)?;
        }
    }

    if surfaces.is_empty() {
        return Err("proof map contains no surfaces".to_string());
    }
    Ok(surfaces)
}

fn assign_scalar(surface: &mut Surface, key: &str, value: &str) -> Result<(), String> {
    let value = quoted_value(value).ok_or_else(|| format!("{key} must be a quoted string"))?;
    match key {
        "id" => surface.id = value,
        "owner" => surface.owner = value,
        "classification" => surface.classification = value,
        "reason" => surface.reason = value,
        "verification_command" => surface.verification_command = value,
        "non_substitution_note" => surface.non_substitution_note = value,
        _ => {}
    }
    Ok(())
}

fn assign_array(surface: &mut Surface, key: &str, values: Vec<String>) -> Result<(), String> {
    match key {
        "explicit_facts" => surface.explicit_facts = values,
        "receipt_fields" => surface.receipt_fields = values,
        "positive_tests" => surface.positive_tests = values,
        "negative_tests" => surface.negative_tests = values,
        "boundary_references" => surface.boundary_references = values,
        _ => return Err(format!("unknown proof-map array field: {key}")),
    }
    Ok(())
}

fn validate_surfaces(surfaces: &[Surface]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for surface in surfaces {
        validate_required("id", &surface.id)?;
        validate_required("owner", &surface.owner)?;
        validate_required("classification", &surface.classification)?;
        validate_required("reason", &surface.reason)?;
        validate_required("verification_command", &surface.verification_command)?;
        validate_required("non_substitution_note", &surface.non_substitution_note)?;
        validate_classification(&surface.classification)?;
        if !ids.insert(surface.id.clone()) {
            return Err(format!("duplicate proof-map surface id: {}", surface.id));
        }
        if surface.classification == PROOF_GRADE {
            validate_non_empty("explicit_facts", &surface.explicit_facts, &surface.id)?;
            validate_non_empty("receipt_fields", &surface.receipt_fields, &surface.id)?;
            validate_non_empty("positive_tests", &surface.positive_tests, &surface.id)?;
            validate_non_empty("negative_tests", &surface.negative_tests, &surface.id)?;
            validate_replay_or_replacement_evidence(surface)?;
        } else {
            validate_non_empty(
                "boundary_references",
                &surface.boundary_references,
                &surface.id,
            )?;
        }
    }
    Ok(())
}

fn validate_required(field: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("proof-map field {field} must not be empty"));
    }
    Ok(())
}

fn validate_classification(classification: &str) -> Result<(), String> {
    match classification {
        PROOF_GRADE | COMPAT_SHELL | OBSERVATIONAL_ONLY | UNSUPPORTED => Ok(()),
        _ => Err(format!(
            "unsupported proof-map classification: {classification}"
        )),
    }
}

fn validate_non_empty(field: &str, values: &[String], id: &str) -> Result<(), String> {
    if values.is_empty() || values.iter().any(|value| value.trim().is_empty()) {
        return Err(format!("surface {id} must provide non-empty {field}"));
    }
    Ok(())
}

fn validate_replay_or_replacement_evidence(surface: &Surface) -> Result<(), String> {
    let evidence = proof_evidence_text(surface).to_lowercase();
    if evidence.contains("replay") || evidence.contains("replacement-evidence") {
        return Ok(());
    }
    Err(format!(
        "proof-grade surface {} must cite replay rail or replacement-evidence",
        surface.id
    ))
}

fn proof_evidence_text(surface: &Surface) -> String {
    let mut text = String::new();
    text.push_str(&surface.id);
    text.push('\n');
    text.push_str(&surface.reason);
    text.push('\n');
    text.push_str(&surface.verification_command);
    text.push('\n');
    text.push_str(&surface.positive_tests.join("\n"));
    text.push('\n');
    text.push_str(&surface.negative_tests.join("\n"));
    text.push('\n');
    text.push_str(&surface.boundary_references.join("\n"));
    text
}

fn render_markdown(surfaces: &[Surface]) -> String {
    let mut output = String::from(
        "# Determinism proof map\n\nGenerated from `docs/determinism-proof-map.ncl`. Do not edit by hand; run `scripts/check-determinism-proof-map.rs` after changing the Nickel source.\n\n| Surface | Owner | Classification | Reason | Verification |\n| --- | --- | --- | --- | --- |\n",
    );
    for surface in surfaces {
        output.push_str(&format!(
            "| `{}` | {} | {} | {} | `{}` |\n",
            escape_cell(&surface.id),
            escape_cell(&surface.owner),
            escape_cell(&surface.classification),
            escape_cell(&surface.reason),
            escape_cell(&surface.verification_command)
        ));
    }
    output
}

fn escape_cell(value: &str) -> String {
    value.replace('|', "\\|")
}

fn render_json_view(surfaces: &[Surface]) -> String {
    let mut output =
        String::from("{\n  \"source\": \"docs/determinism-proof-map.ncl\",\n  \"surfaces\": [\n");
    for (index, surface) in surfaces.iter().enumerate() {
        let suffix = if index + 1 == surfaces.len() { "" } else { "," };
        output.push_str(&format!(
            "    {{\"id\":\"{}\",\"owner\":\"{}\",\"classification\":\"{}\",\"reason\":\"{}\",\"verification_command\":\"{}\"}}{}\n",
            escape_json(&surface.id),
            escape_json(&surface.owner),
            escape_json(&surface.classification),
            escape_json(&surface.reason),
            escape_json(&surface.verification_command),
            suffix
        ));
    }
    output.push_str("  ]\n}\n");
    output
}

fn escape_json(value: &str) -> String {
    let mut escaped = String::new();
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn quoted_value(value: &str) -> Option<String> {
    quoted_strings(value).into_iter().next()
}

fn quoted_strings(value: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut chars = value.char_indices();
    while let Some((start_index, ch)) = chars.next() {
        if ch != '"' {
            continue;
        }
        let content_start = start_index + ch.len_utf8();
        for (end_index, end_ch) in chars.by_ref() {
            if end_ch == '"' {
                strings.push(value[content_start..end_index].to_string());
                break;
            }
        }
    }
    strings
}

fn run_self_test() -> Result<String, String> {
    let valid = r#"
surfaces | Array Surface = [
  {
    id = "proof.surface",
    owner = "testing",
    classification = "proof-grade",
    reason = "proof row",
    explicit_facts = ["timestamp"],
    receipt_fields = ["receipt.timestamp"],
    positive_tests = ["replay positive"],
    negative_tests = ["negative"],
    verification_command = "check proof",
    boundary_references = ["docs/ref.md"],
    non_substitution_note = "proof only",
  },
  {
    id = "compat.surface",
    owner = "testing",
    classification = "compat-shell",
    reason = "compat row",
    explicit_facts = [],
    receipt_fields = [],
    positive_tests = ["compat positive"],
    negative_tests = ["compat negative"],
    verification_command = "check compat",
    boundary_references = ["docs/ref.md"],
    non_substitution_note = "not proof",
  },
]
"#;
    let valid = valid.to_string();
    let parsed = parse_surfaces(&valid)?;
    validate_surfaces(&parsed)?;
    let rendered = render_markdown(&parsed);
    if !rendered.contains("proof.surface") || !rendered.contains("compat.surface") {
        return Err("self-test render omitted expected surfaces".to_string());
    }
    let rendered_json = render_json_view(&parsed);
    if !rendered_json.contains("\"proof.surface\"") || !rendered_json.contains("\"compat.surface\"")
    {
        return Err("self-test json render omitted expected surfaces".to_string());
    }

    let missing_negative =
        valid.replace("negative_tests = [\"negative\"],", "negative_tests = [],");
    let parsed_missing = parse_surfaces(&missing_negative)?;
    if validate_surfaces(&parsed_missing).is_ok() {
        return Err("self-test expected proof-grade missing negative tests to fail".to_string());
    }

    let duplicate = valid.replace("compat.surface", "proof.surface");
    let parsed_duplicate = parse_surfaces(&duplicate)?;
    if validate_surfaces(&parsed_duplicate).is_ok() {
        return Err("self-test expected duplicate ids to fail".to_string());
    }

    let invalid_class = valid.replace("compat-shell", "too-strong");
    let parsed_invalid = parse_surfaces(&invalid_class)?;
    if validate_surfaces(&parsed_invalid).is_ok() {
        return Err("self-test expected invalid classification to fail".to_string());
    }

    let missing_replay = valid.replace("replay positive", "positive");
    let parsed_missing_replay = parse_surfaces(&missing_replay)?;
    if validate_surfaces(&parsed_missing_replay).is_ok() {
        return Err("self-test expected proof row without replay evidence to fail".to_string());
    }

    Ok("determinism proof map self-test ok".to_string())
}
