#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Focused guard for the `seaglass-web` shared UI dependency boundary.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const SCAN_ROOT: &str = "seaglass-web/src";
const WEB_MANIFEST: &str = "seaglass-web/Cargo.toml";
const REQUIRED_OWNER_PATH: &str = "seaglass_ui shared component/primitive";
const SELF_TEST_FLAG: &str = "--self-test";
const ROOT_FLAG: &str = "--root";
const RUST_EXTENSION: &str = "rs";
const PROGRAM_NAME_ARG_COUNT: usize = 1;
const FIRST_ARG_INDEX: usize = 0;
const FLAG_ONLY_ARG_COUNT: usize = 1;
const FLAG_WITH_VALUE_ARG_COUNT: usize = 2;
const FLAG_VALUE_OFFSET: usize = 1;
const LINE_NUMBER_BASE: usize = 1;
const CHAR_QUOTE: char = '\'';
const STRING_QUOTE: char = '"';
const ESCAPE_CHAR: char = '\\';
const COMMENT_SLASH: char = '/';
const PATH_SEPARATOR: &str = "::";
const USE_PREFIX: &str = "use ";

const FORBIDDEN_CRATES: &[&str] = &[
    "met_core",
    "met_layout",
    "met_overlay",
    "met_widgets",
    "ratcore",
    "dioxus_primitives",
];

const FORBIDDEN_MANIFEST_DEPENDENCIES: &[&str] = &[
    "met-core",
    "met-layout",
    "met-overlay",
    "met-widgets",
    "ratcore",
    "dioxus-primitives",
];

const ALLOW_LIST: &[AllowedImport] = &[];

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct AllowedImport {
    file: &'static str,
    crate_name: &'static str,
    owner_reason: &'static str,
    expiry_condition: &'static str,
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct Finding {
    path: String,
    line_number: usize,
    crate_name: String,
    required_owner_path: &'static str,
}

fn main() -> ExitCode {
    match parse_args(env::args().skip(PROGRAM_NAME_ARG_COUNT).collect()) {
        Ok(Mode::SelfTest) => exit_from_result(
            run_self_tests(),
            "PASS web shared UI boundary guard self-test",
        ),
        Ok(Mode::Scan { root }) => exit_from_result(
            scan_repo(&root),
            "PASS web shared UI dependency boundary guard",
        ),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn exit_from_result(result: Result<(), Vec<String>>, pass_message: &str) -> ExitCode {
    match result {
        Ok(()) => {
            println!("{pass_message}");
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
    SelfTest,
    Scan { root: PathBuf },
}

fn parse_args(args: Vec<String>) -> Result<Mode, String> {
    let mut root = PathBuf::from(".");
    let mut self_test = false;
    let mut index = FIRST_ARG_INDEX;

    while index < args.len() {
        let arg = &args[index];
        if arg == SELF_TEST_FLAG {
            self_test = true;
            index += FLAG_ONLY_ARG_COUNT;
        } else if arg == ROOT_FLAG {
            let value_index = index + FLAG_VALUE_OFFSET;
            let Some(value) = args.get(value_index) else {
                return Err(format!("{ROOT_FLAG} requires a path value"));
            };
            root = PathBuf::from(value);
            index += FLAG_WITH_VALUE_ARG_COUNT;
        } else {
            return Err(format!("unknown argument `{arg}`"));
        }
    }

    if self_test {
        Ok(Mode::SelfTest)
    } else {
        Ok(Mode::Scan { root })
    }
}

fn scan_repo(root: &Path) -> Result<(), Vec<String>> {
    let mut errors = validate_allow_list();
    scan_manifest(root, &mut errors);
    let scan_root = root.join(SCAN_ROOT);
    let files = collect_rust_files(&scan_root, root, &mut errors);

    for file in files {
        let display_path = normalize_path(&file.display_path);
        match fs::read_to_string(&file.absolute_path) {
            Ok(content) => {
                let findings = detect_forbidden_imports(&display_path, &content);
                append_unallowed_findings(&findings, &mut errors);
            }
            Err(error) => errors.push(format!(
                "{}: failed to read web shared UI boundary input: {error}",
                display_path
            )),
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn scan_manifest(root: &Path, errors: &mut Vec<String>) {
    let path = root.join(WEB_MANIFEST);
    match fs::read_to_string(&path) {
        Ok(content) => {
            for dependency in detect_forbidden_manifest_dependencies(&content) {
                errors.push(format!(
                    "{WEB_MANIFEST}: direct shared UI dependency `{dependency}` is forbidden; depend on `seaglass-ui`"
                ));
            }
        }
        Err(error) => errors.push(format!(
            "{WEB_MANIFEST}: failed to read web shared UI manifest: {error}"
        )),
    }
}

fn detect_forbidden_manifest_dependencies(content: &str) -> Vec<String> {
    let mut dependencies = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        for dependency in FORBIDDEN_MANIFEST_DEPENDENCIES {
            let dependency_prefix = format!("{dependency} =");
            if trimmed.starts_with(&dependency_prefix) {
                dependencies.push((*dependency).to_owned());
            }
        }
    }
    dependencies
}

struct SourceFile {
    absolute_path: PathBuf,
    display_path: PathBuf,
}

fn collect_rust_files(scan_root: &Path, root: &Path, errors: &mut Vec<String>) -> Vec<SourceFile> {
    let mut files = Vec::new();
    collect_rust_files_into(scan_root, root, &mut files, errors);
    files.sort_by(|left, right| left.display_path.cmp(&right.display_path));
    files
}

fn collect_rust_files_into(
    directory: &Path,
    root: &Path,
    files: &mut Vec<SourceFile>,
    errors: &mut Vec<String>,
) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(format!(
                "{}: failed to read web shared UI scan directory: {error}",
                normalize_path(directory)
            ));
            return;
        }
    };

    for entry in entries {
        match entry {
            Ok(entry) => collect_entry(entry.path(), root, files, errors),
            Err(error) => errors.push(format!(
                "{}: failed to read web shared UI directory entry: {error}",
                normalize_path(directory)
            )),
        }
    }
}

fn collect_entry(
    path: PathBuf,
    root: &Path,
    files: &mut Vec<SourceFile>,
    errors: &mut Vec<String>,
) {
    if path.is_dir() {
        collect_rust_files_into(&path, root, files, errors);
    } else if path.extension() == Some(OsStr::new(RUST_EXTENSION)) {
        let display_path = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        files.push(SourceFile {
            absolute_path: path,
            display_path,
        });
    }
}

fn detect_forbidden_imports(path: &str, content: &str) -> Vec<Finding> {
    let mut findings = Vec::new();

    for (line_index, line) in content.lines().enumerate() {
        let code = strip_comments_and_strings(line);
        for crate_name in FORBIDDEN_CRATES {
            if line_uses_forbidden_crate(&code, crate_name) {
                findings.push(Finding {
                    path: path.to_owned(),
                    line_number: line_index + LINE_NUMBER_BASE,
                    crate_name: (*crate_name).to_owned(),
                    required_owner_path: REQUIRED_OWNER_PATH,
                });
            }
        }
    }

    findings
}

fn line_uses_forbidden_crate(code: &str, crate_name: &str) -> bool {
    has_direct_path_use(code, crate_name) || has_use_item(code, crate_name)
}

fn has_direct_path_use(code: &str, crate_name: &str) -> bool {
    let path_prefix = format!("{crate_name}{PATH_SEPARATOR}");
    code.contains(&path_prefix)
}

fn has_use_item(code: &str, crate_name: &str) -> bool {
    let trimmed = code.trim_start();
    if !trimmed.starts_with(USE_PREFIX) {
        return false;
    }

    contains_rust_path_token(trimmed.trim_start_matches(USE_PREFIX), crate_name)
}

fn contains_rust_path_token(code: &str, token: &str) -> bool {
    let mut search_start = 0usize;

    while let Some(relative_index) = code[search_start..].find(token) {
        let start = search_start + relative_index;
        let end = start + token.len();
        if is_token_boundary(code, start, end) {
            return true;
        }
        search_start = end;
    }

    false
}

fn is_token_boundary(code: &str, start: usize, end: usize) -> bool {
    let before = code[..start].chars().next_back();
    let after = code[end..].chars().next();

    !is_identifier_char(before) && !is_identifier_char(after)
}

fn is_identifier_char(value: Option<char>) -> bool {
    value.is_some_and(|character| character == '_' || character.is_ascii_alphanumeric())
}

fn strip_comments_and_strings(line: &str) -> String {
    let mut output = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;

    while let Some(character) = chars.next() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == ESCAPE_CHAR {
                escaped = true;
            } else if character == STRING_QUOTE {
                in_string = false;
            }
            output.push(' ');
        } else if in_char {
            if escaped {
                escaped = false;
            } else if character == ESCAPE_CHAR {
                escaped = true;
            } else if character == CHAR_QUOTE {
                in_char = false;
            }
            output.push(' ');
        } else if starts_line_comment(character, chars.peek().copied()) {
            break;
        } else if character == STRING_QUOTE {
            in_string = true;
            output.push(' ');
        } else if character == CHAR_QUOTE {
            in_char = true;
            output.push(' ');
        } else {
            output.push(character);
        }
    }

    output
}

fn starts_line_comment(current: char, next: Option<char>) -> bool {
    current == COMMENT_SLASH && next == Some(COMMENT_SLASH)
}

fn append_unallowed_findings(findings: &[Finding], errors: &mut Vec<String>) {
    for finding in findings {
        if !is_allowed(finding) {
            errors.push(format_finding(finding));
        }
    }
}

fn is_allowed(finding: &Finding) -> bool {
    ALLOW_LIST.iter().any(|entry| {
        entry.file == finding.path
            && entry.crate_name == finding.crate_name
            && !entry.owner_reason.is_empty()
            && !entry.expiry_condition.is_empty()
    })
}

fn validate_allow_list() -> Vec<String> {
    let mut errors = Vec::new();

    for entry in ALLOW_LIST {
        if entry.file.is_empty() {
            errors.push("web shared UI allow-list entry is missing an exact file".to_owned());
        }
        if entry.crate_name.is_empty() {
            errors.push(
                "web shared UI allow-list entry is missing a forbidden crate path".to_owned(),
            );
        }
        if entry.owner_reason.is_empty() {
            errors.push("web shared UI allow-list entry is missing an owner reason".to_owned());
        }
        if entry.expiry_condition.is_empty() {
            errors.push("web shared UI allow-list entry is missing an expiry condition".to_owned());
        }
    }

    errors
}

fn format_finding(finding: &Finding) -> String {
    format!(
        "{}:{}: direct shared UI import `{}` is forbidden; use `{}` wrappers or add an explicit owner/expiry allow-list entry",
        finding.path, finding.line_number, finding.crate_name, finding.required_owner_path
    )
}

fn normalize_path(path: impl AsRef<Path>) -> String {
    path.as_ref().to_string_lossy().replace('\\', "/")
}

fn run_self_tests() -> Result<(), Vec<String>> {
    let test_cases = [
        TestCase {
            name: "accepts wrapper usage and ordinary dioxus shell imports",
            content: r#"
use dioxus::prelude::*;
use seaglass_ui::components::Button;
use seaglass_ui::primitives::TerminalDialog;

fn render() {
    let text = "met_widgets::Button in help text is not a Rust path";
    // use met_overlay::Modal;
    let _class = 'x';
}
"#,
            expected: ExpectedFindings::None,
        },
        TestCase {
            name: "rejects direct met_widgets import",
            content: "use met_widgets::Button;\n",
            expected: ExpectedFindings::Crates(&["met_widgets"]),
        },
        TestCase {
            name: "rejects direct met_overlay import",
            content: "use met_overlay::{Modal, Popover};\n",
            expected: ExpectedFindings::Crates(&["met_overlay"]),
        },
        TestCase {
            name: "rejects direct met_layout alias import",
            content: "use met_layout as layout;\n",
            expected: ExpectedFindings::Crates(&["met_layout"]),
        },
        TestCase {
            name: "rejects direct met_core path usage",
            content: "fn view() { let _ = met_core::theme::Token::default(); }\n",
            expected: ExpectedFindings::Crates(&["met_core"]),
        },
        TestCase {
            name: "rejects direct dioxus_primitives import",
            content: "use dioxus_primitives::button::Button;\n",
            expected: ExpectedFindings::Crates(&["dioxus_primitives"]),
        },
        TestCase {
            name: "rejects direct ratcore import",
            content: "use ratcore::headless_components::TabsState;\n",
            expected: ExpectedFindings::Crates(&["ratcore"]),
        },
    ];

    let mut errors = Vec::new();
    for test_case in test_cases {
        check_self_test_case(test_case, &mut errors);
    }
    check_manifest_self_tests(&mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_manifest_self_tests(errors: &mut Vec<String>) {
    let accepted = "[dependencies]\nseaglass-ui = { path = \"../seaglass-ui\" }\n";
    let rejected = "[dependencies]\nmet-widgets = { git = \"example\" }\ndioxus-primitives = { git = \"example\" }\n";

    let accepted_findings = detect_forbidden_manifest_dependencies(accepted);
    if !accepted_findings.is_empty() {
        errors.push(format!(
            "manifest accepted fixture produced findings: {accepted_findings:?}"
        ));
    }

    let rejected_findings = detect_forbidden_manifest_dependencies(rejected);
    let expected = vec!["met-widgets".to_owned(), "dioxus-primitives".to_owned()];
    if rejected_findings != expected {
        errors.push(format!(
            "manifest rejected fixture expected {expected:?}, got {rejected_findings:?}"
        ));
    }
}

struct TestCase {
    name: &'static str,
    content: &'static str,
    expected: ExpectedFindings,
}

enum ExpectedFindings {
    None,
    Crates(&'static [&'static str]),
}

fn check_self_test_case(test_case: TestCase, errors: &mut Vec<String>) {
    let findings = detect_forbidden_imports("fixture.rs", test_case.content);
    match test_case.expected {
        ExpectedFindings::None => {
            if !findings.is_empty() {
                errors.push(format!(
                    "{}: expected no findings, got {:?}",
                    test_case.name, findings
                ));
            }
        }
        ExpectedFindings::Crates(expected_crates) => {
            let found_crates: Vec<&str> = findings
                .iter()
                .map(|finding| finding.crate_name.as_str())
                .collect();
            if found_crates != expected_crates {
                errors.push(format!(
                    "{}: expected crates {:?}, got {:?}",
                    test_case.name, expected_crates, found_crates
                ));
            }
        }
    }
}
