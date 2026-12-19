#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Validate the complete Seaglass UI ownership inventory and Rats dependency boundary.

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PROGRAM_NAME_ARG_COUNT: usize = 1;
const FIRST_ARG_INDEX: usize = 0;
const FLAG_STEP: usize = 1;
const FLAG_VALUE_STEP: usize = 2;
const ROOT_FLAG: &str = "--root";
const SELF_TEST_FLAG: &str = "--self-test";
const RENDER_INVENTORY_FLAG: &str = "--render-inventory";
const UI_SOURCE_ROOT: &str = "seaglass-ui/src";
const WEB_SOURCE_ROOT: &str = "seaglass-web/src";
const UI_MANIFEST: &str = "seaglass-ui/Cargo.toml";
const WEB_MANIFEST: &str = "seaglass-web/Cargo.toml";
const FLAKE_FILE: &str = "flake.nix";
const README_FILE: &str = "README.md";
const INVENTORY_FILE: &str = "docs/seaglass-ui-ownership-inventory.md";
const RUST_EXTENSION: &str = "rs";
const RATS_REVISION: &str = "76e915ae47947f24eef79045055c8f0b03102df6";
const DIRECT_PRIMITIVE_SOURCE: &str = "dioxus_primitives";
const DIRECT_PRIMITIVE_DEPENDENCY: &str = "dioxus-primitives";
const RATS_DEPENDENCY_PREFIX: &str = "ssh://git@github.com/brittonr/rats.git";

const RAW_CONTROL_TOKENS: &[&str] = &["button {", "input {", "select {", "textarea {", "table {"];

fn main() -> ExitCode {
    match parse_args(env::args().skip(PROGRAM_NAME_ARG_COUNT).collect()) {
        Ok(Mode::SelfTest) => exit_result(run_self_tests(), "PASS UI Rats backing guard self-test"),
        Ok(Mode::RenderInventory { root }) => match build_inventory(&root) {
            Ok(rows) => {
                print!("{}", render_inventory(&rows));
                ExitCode::SUCCESS
            }
            Err(errors) => exit_result(Err(errors), ""),
        },
        Ok(Mode::Validate { root }) => exit_result(
            validate_repo(&root),
            "PASS complete Seaglass UI Rats backing and inventory guard",
        ),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn exit_result(result: Result<(), Vec<String>>, pass_message: &str) -> ExitCode {
    match result {
        Ok(()) => {
            if !pass_message.is_empty() {
                println!("{pass_message}");
            }
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}

enum Mode {
    Validate { root: PathBuf },
    RenderInventory { root: PathBuf },
    SelfTest,
}

fn parse_args(args: Vec<String>) -> Result<Mode, String> {
    let mut root = PathBuf::from(".");
    let mut is_self_test = false;
    let mut is_render_inventory = false;
    let mut index = FIRST_ARG_INDEX;

    while index < args.len() {
        match args[index].as_str() {
            SELF_TEST_FLAG => {
                is_self_test = true;
                index += FLAG_STEP;
            }
            RENDER_INVENTORY_FLAG => {
                is_render_inventory = true;
                index += FLAG_STEP;
            }
            ROOT_FLAG => {
                let Some(value) = args.get(index + FLAG_STEP) else {
                    return Err(format!("{ROOT_FLAG} requires a path"));
                };
                root = PathBuf::from(value);
                index += FLAG_VALUE_STEP;
            }
            unknown => return Err(format!("unknown argument `{unknown}`")),
        }
    }

    if is_self_test && is_render_inventory {
        return Err("self-test and inventory rendering are mutually exclusive".to_string());
    }
    if is_self_test {
        Ok(Mode::SelfTest)
    } else if is_render_inventory {
        Ok(Mode::RenderInventory { root })
    } else {
        Ok(Mode::Validate { root })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct InventoryRow {
    path: String,
    owner: &'static str,
    classification: &'static str,
    dependencies: &'static str,
    consumers: &'static str,
    tests: &'static str,
    disposition: &'static str,
    raw_controls: usize,
}

fn validate_repo(root: &Path) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    validate_direct_primitive_boundary(root, &mut errors);
    validate_revision_coherence(root, &mut errors);

    let rows = match build_inventory(root) {
        Ok(rows) => rows,
        Err(inventory_errors) => {
            errors.extend(inventory_errors);
            Vec::new()
        }
    };
    append_upstream_gap_errors(&rows, &mut errors);
    validate_inventory_file(root, &rows, &mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_direct_primitive_boundary(root: &Path, errors: &mut Vec<String>) {
    for source_root in [UI_SOURCE_ROOT, WEB_SOURCE_ROOT] {
        let mut files = Vec::new();
        collect_rust_files(&root.join(source_root), root, &mut files, errors);
        for file in files {
            match fs::read_to_string(&file.absolute_path) {
                Ok(content) => {
                    if contains_code_token(&content, DIRECT_PRIMITIVE_SOURCE) {
                        errors.push(format!(
                            "{}: direct `{DIRECT_PRIMITIVE_SOURCE}` source use is forbidden",
                            file.display_path
                        ));
                    }
                }
                Err(error) => errors.push(format!(
                    "{}: failed to read source: {error}",
                    file.display_path
                )),
            }
        }
    }

    for manifest in [UI_MANIFEST, WEB_MANIFEST] {
        match fs::read_to_string(root.join(manifest)) {
            Ok(content) => {
                if contains_manifest_dependency(&content, DIRECT_PRIMITIVE_DEPENDENCY) {
                    errors.push(format!(
                        "{manifest}: direct `{DIRECT_PRIMITIVE_DEPENDENCY}` dependency is forbidden"
                    ));
                }
            }
            Err(error) => errors.push(format!("{manifest}: failed to read manifest: {error}")),
        }
    }
}

fn validate_revision_coherence(root: &Path, errors: &mut Vec<String>) {
    for path in [UI_MANIFEST, FLAKE_FILE, README_FILE] {
        match fs::read_to_string(root.join(path)) {
            Ok(content) => {
                if !content.contains(RATS_REVISION) {
                    errors.push(format!(
                        "{path}: reviewed Rats revision `{RATS_REVISION}` is missing"
                    ));
                }
            }
            Err(error) => errors.push(format!("{path}: failed to read revision input: {error}")),
        }
    }

    if let Ok(manifest) = fs::read_to_string(root.join(UI_MANIFEST)) {
        for line in manifest
            .lines()
            .filter(|line| line.contains(RATS_DEPENDENCY_PREFIX))
        {
            if !line.contains(RATS_REVISION) {
                errors.push(format!(
                    "{UI_MANIFEST}: mixed or stale Rats revision in `{}`",
                    line.trim()
                ));
            }
        }
    }
}

fn build_inventory(root: &Path) -> Result<Vec<InventoryRow>, Vec<String>> {
    let mut errors = Vec::new();
    let mut files = Vec::new();
    collect_rust_files(&root.join(UI_SOURCE_ROOT), root, &mut files, &mut errors);
    collect_rust_files(&root.join(WEB_SOURCE_ROOT), root, &mut files, &mut errors);
    files.sort_by(|left, right| left.display_path.cmp(&right.display_path));

    let mut rows = Vec::with_capacity(files.len());
    for file in files {
        match fs::read_to_string(&file.absolute_path) {
            Ok(content) => rows.push(classify_file(&file.display_path, &content)),
            Err(error) => errors.push(format!(
                "{}: failed to read inventory source: {error}",
                file.display_path
            )),
        }
    }

    if errors.is_empty() {
        Ok(rows)
    } else {
        Err(errors)
    }
}

fn classify_file(path: &str, content: &str) -> InventoryRow {
    if path.starts_with(WEB_SOURCE_ROOT) {
        return classify_web_file(path, content);
    }

    let raw_controls = raw_control_count(content);
    if path.starts_with("seaglass-ui/src/components/") {
        let is_rats_backed = content.contains("met_") || content.contains("crate::components::");
        if is_rats_backed {
            ui_row(
                path,
                "Rats-backed component adapter",
                "delegate to Rats",
                raw_controls,
            )
        } else {
            ui_row(
                path,
                "Seaglass application widget",
                "retain explicit Seaglass owner",
                raw_controls,
            )
        }
    } else if path == "seaglass-ui/src/primitives/terminal_table.rs"
        || path == "seaglass-ui/src/primitives/terminal_table/mod.rs"
    {
        InventoryRow {
            path: path.to_string(),
            owner: "Seaglass UI",
            classification: "Upstream Rats capability gap",
            dependencies: "local Dioxus table markup",
            consumers: "no production consumer found",
            tests: "none",
            disposition: "block completion until retired or Rats-backed",
            raw_controls,
        }
    } else if path.starts_with("seaglass-ui/src/primitives/") {
        let is_test_support = path.ends_with("showcase.rs");
        if is_test_support {
            ui_row(
                path,
                "Test support",
                "retain test-only support",
                raw_controls,
            )
        } else {
            ui_row(
                path,
                "Rats-backed compatibility adapter",
                "delegate to Rats",
                raw_controls,
            )
        }
    } else if path.starts_with("seaglass-ui/src/traits/") {
        ui_row(
            path,
            "Seaglass application port",
            "retain application-owned port",
            raw_controls,
        )
    } else if path.starts_with("seaglass-ui/src/layout/") {
        ui_row(
            path,
            "Seaglass application widget",
            "retain docking composition",
            raw_controls,
        )
    } else {
        ui_row(
            path,
            "Compatibility export",
            "retain composition/export boundary",
            raw_controls,
        )
    }
}

fn ui_row(
    path: &str,
    classification: &'static str,
    disposition: &'static str,
    raw_controls: usize,
) -> InventoryRow {
    InventoryRow {
        path: path.to_string(),
        owner: "Seaglass UI",
        classification,
        dependencies: "seaglass-ui and pinned Rats",
        consumers: "seaglass-web or compatibility callers",
        tests: "UI component contracts and unit tests",
        disposition,
        raw_controls,
    }
}

fn web_row(path: &str, classification: &'static str, raw_controls: usize) -> InventoryRow {
    InventoryRow {
        path: path.to_string(),
        owner: "Seaglass Web",
        classification,
        dependencies: "Seaglass application state and seaglass-ui",
        consumers: "Seaglass web composition root",
        tests: "web component, browser, and boundary rails",
        disposition: "retain application authority in Seaglass",
        raw_controls,
    }
}

fn raw_control_count(content: &str) -> usize {
    RAW_CONTROL_TOKENS
        .iter()
        .map(|token| content.matches(token).count())
        .sum()
}

fn is_application_specific_web_surface(path: &str) -> bool {
    [
        "seaglass-web/src/flow/",
        "seaglass-web/src/components/dtables/",
        "seaglass-web/src/components/virtual_table.rs",
        "seaglass-web/src/components/layout/",
        "seaglass-web/src/components/sql_",
        "seaglass-web/src/components/transformation",
        "seaglass-web/src/components/dynamic_transformation_form/",
        "seaglass-web/src/components/advanced_validation/",
        "seaglass-web/src/components/validation_",
        "seaglass-web/src/components/column/",
        "seaglass-web/src/components/bulk/",
        "seaglass-web/src/components/agent_panel.rs",
        "seaglass-web/src/components/aggregation_builder.rs",
        "seaglass-web/src/components/command/palette/",
        "seaglass-web/src/components/file_picker.rs",
        "seaglass-web/src/components/nickel_preview.rs",
        "seaglass-web/src/components/nodecomp.rs",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
}

fn classify_web_file(path: &str, content: &str) -> InventoryRow {
    let raw_controls = raw_control_count(content);
    if path.starts_with("seaglass-web/src/components/")
        || path.starts_with("seaglass-web/src/flow/")
    {
        if raw_controls > 0 && !is_application_specific_web_surface(path) {
            web_row(path, "Shared-control migration candidate", raw_controls)
        } else {
            web_row(path, "Seaglass application composition", raw_controls)
        }
    } else if path.starts_with("seaglass-web/src/services/")
        || path.starts_with("seaglass-web/src/platform/")
        || path.starts_with("seaglass-web/src/adapters/")
        || path.ends_with("/ids.rs")
        || path.ends_with("/time.rs")
    {
        web_row(path, "Web or platform adapter", raw_controls)
    } else {
        web_row(path, "Seaglass application shell", raw_controls)
    }
}

fn render_inventory(rows: &[InventoryRow]) -> String {
    let mut output = String::from(
        "# Seaglass UI ownership inventory\n\nThis inventory is generated by `scripts/check-ui-rats-backing.rs --render-inventory`.\n\n| Path | Owner | Classification | Dependencies | Consumers | Tests | Disposition | Raw controls |\n| --- | --- | --- | --- | --- | --- | --- | ---: |\n",
    );
    for row in rows {
        output.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} | {} | {} |\n",
            row.path,
            row.owner,
            row.classification,
            row.dependencies,
            row.consumers,
            row.tests,
            row.disposition,
            row.raw_controls
        ));
    }
    output
}

fn validate_inventory_file(root: &Path, rows: &[InventoryRow], errors: &mut Vec<String>) {
    let expected: BTreeSet<String> = rows.iter().map(|row| row.path.clone()).collect();
    let content = match fs::read_to_string(root.join(INVENTORY_FILE)) {
        Ok(content) => content,
        Err(error) => {
            errors.push(format!(
                "{INVENTORY_FILE}: failed to read inventory: {error}"
            ));
            return;
        }
    };
    let actual = inventory_paths(&content);
    append_inventory_set_errors(&expected, &actual, errors);
    let expected_content = render_inventory(rows);
    if content != expected_content {
        errors.push(format!(
            "{INVENTORY_FILE}: inventory content drifted; regenerate with `scripts/check-ui-rats-backing.rs --render-inventory`"
        ));
    }
}

fn append_upstream_gap_errors(rows: &[InventoryRow], errors: &mut Vec<String>) {
    for row in rows
        .iter()
        .filter(|row| row.classification == "Upstream Rats capability gap")
    {
        errors.push(format!(
            "{}: unresolved upstream Rats capability gap",
            row.path
        ));
    }
}

fn inventory_paths(content: &str) -> BTreeSet<String> {
    content
        .lines()
        .filter_map(|line| {
            let prefix = "| `";
            let remainder = line.strip_prefix(prefix)?;
            let end = remainder.find('`')?;
            Some(remainder[..end].to_string())
        })
        .collect()
}

fn append_inventory_set_errors(
    expected: &BTreeSet<String>,
    actual: &BTreeSet<String>,
    errors: &mut Vec<String>,
) {
    for missing in expected.difference(actual) {
        errors.push(format!(
            "{INVENTORY_FILE}: missing source entry `{missing}`"
        ));
    }
    for stale in actual.difference(expected) {
        errors.push(format!("{INVENTORY_FILE}: stale source entry `{stale}`"));
    }
}

struct SourceFile {
    absolute_path: PathBuf,
    display_path: String,
}

fn collect_rust_files(
    directory: &Path,
    root: &Path,
    files: &mut Vec<SourceFile>,
    errors: &mut Vec<String>,
) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(format!(
                "{}: failed to read directory: {error}",
                directory.display()
            ));
            return;
        }
    };
    for entry in entries {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if path.is_dir() {
                    collect_rust_files(&path, root, files, errors);
                } else if path.extension() == Some(OsStr::new(RUST_EXTENSION)) {
                    let display_path = normalize_path(path.strip_prefix(root).unwrap_or(&path));
                    files.push(SourceFile {
                        absolute_path: path,
                        display_path,
                    });
                }
            }
            Err(error) => errors.push(format!(
                "{}: failed to read directory entry: {error}",
                directory.display()
            )),
        }
    }
}

fn contains_code_token(content: &str, token: &str) -> bool {
    content.lines().any(|line| {
        let code = line.split("//").next().unwrap_or_default();
        code.contains(token)
    })
}

fn contains_manifest_dependency(content: &str, dependency: &str) -> bool {
    let prefix = format!("{dependency} =");
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .any(|line| line.starts_with(&prefix))
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn run_self_tests() -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if contains_code_token(
        "use dioxus_primitives::button::Button;",
        DIRECT_PRIMITIVE_SOURCE,
    ) != true
    {
        errors.push("source fixture did not reject direct primitive use".to_string());
    }
    if contains_code_token(
        "// use dioxus_primitives::button::Button;",
        DIRECT_PRIMITIVE_SOURCE,
    ) {
        errors.push("comment-only source fixture produced a finding".to_string());
    }
    if !contains_manifest_dependency(
        "[dependencies]\ndioxus-primitives = { git = \"example\" }",
        DIRECT_PRIMITIVE_DEPENDENCY,
    ) {
        errors.push("manifest fixture did not reject direct primitive dependency".to_string());
    }

    let expected = BTreeSet::from(["seaglass-ui/src/lib.rs".to_string()]);
    let actual = BTreeSet::from(["seaglass-ui/src/stale.rs".to_string()]);
    let mut inventory_errors = Vec::new();
    append_inventory_set_errors(&expected, &actual, &mut inventory_errors);
    if inventory_errors.len() != FLAG_VALUE_STEP {
        errors.push(format!(
            "inventory stale/missing fixture expected two diagnostics, got {inventory_errors:?}"
        ));
    }

    let candidate = classify_web_file(
        "seaglass-web/src/components/generic.rs",
        "fn view() { rsx! { button { \"Save\" } } }",
    );
    if candidate.classification != "Shared-control migration candidate" {
        errors.push(
            "generic raw control fixture was not classified as a migration candidate".to_string(),
        );
    }

    let flat_gap = classify_file(
        "seaglass-ui/src/primitives/terminal_table.rs",
        "fn view() { rsx! { table {} } }",
    );
    let directory_gap = classify_file(
        "seaglass-ui/src/primitives/terminal_table/mod.rs",
        "fn view() { rsx! { table {} } }",
    );
    let mut gap_errors = Vec::new();
    append_upstream_gap_errors(&[flat_gap, directory_gap], &mut gap_errors);
    if gap_errors.len() != FLAG_VALUE_STEP {
        errors.push(format!(
            "upstream gap fixtures expected two diagnostics, got {gap_errors:?}"
        ));
    }

    let mut no_gap_errors = Vec::new();
    append_upstream_gap_errors(&[], &mut no_gap_errors);
    if !no_gap_errors.is_empty() {
        errors.push(format!(
            "empty upstream gap fixture produced diagnostics: {no_gap_errors:?}"
        ));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
