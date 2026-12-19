use super::*;

const RECEIPT_OWNER_TEXT: &str = "pub const EXECUTION_RECEIPT_SCHEMA_VERSION: u32 = 3;\n";
const RECEIPT_MIRROR_TEXT: &str = "\nconst EXECUTION_RECEIPT_SCHEMA_VERSION: u32 = 3;\n";

fn source(path: &str, text: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        text: text.to_string(),
    }
}

/// The receipt mirror pair plus one file per boundary-guard path that satisfies every guard.
fn receipt_files(owner: &str, mirror: &str) -> Vec<SourceFile> {
    let mut files = vec![
        source(receipt_version::OWNER_PATH, owner),
        source(receipt_version::MIRROR_PATH, mirror),
    ];
    files.extend(
        boundary_fixture()
            .into_iter()
            .map(|(path, text)| SourceFile { path, text }),
    );
    files
}

/// Fixture path for a guarded path: the file itself, or a file inside a guarded directory.
fn guarded_fixture_path(guarded: &str) -> String {
    if guarded.ends_with('/') {
        format!("{guarded}lib.rs")
    } else {
        guarded.to_string()
    }
}

fn boundary_fixture() -> std::collections::BTreeMap<String, String> {
    let mut files = std::collections::BTreeMap::new();
    for guard in boundary_guards::GUARDS {
        for forbidden in guard.forbidden {
            for path in forbidden.paths {
                files
                    .entry(guarded_fixture_path(path))
                    .or_insert_with(String::new);
            }
        }
        for required in guard.required {
            let text = files
                .entry(guarded_fixture_path(required.path))
                .or_insert_with(String::new);
            for pattern in required.patterns {
                text.push_str(&pattern.example());
                text.push('\n');
            }
        }
    }
    files
}

fn boundary_findings(files: std::collections::BTreeMap<String, String>) -> Vec<Finding> {
    let files: Vec<SourceFile> = files
        .into_iter()
        .map(|(path, text)| SourceFile { path, text })
        .collect();
    evaluate(&files)
        .findings
        .into_iter()
        .filter(|finding| matches!(finding.rule, Rule::BoundaryGuard(_)))
        .collect()
}

fn rules_for(file: SourceFile) -> Vec<Rule> {
    let mut files = receipt_files(RECEIPT_OWNER_TEXT, RECEIPT_MIRROR_TEXT);
    files.push(file);
    evaluate(&files)
        .findings
        .into_iter()
        .map(|finding| finding.rule)
        .collect()
}

#[test]
fn clean_tree_passes() {
    let report = evaluate(&receipt_files(RECEIPT_OWNER_TEXT, RECEIPT_MIRROR_TEXT));

    assert!(report.is_success(), "{:?}", report.findings);
    assert_eq!(report.scanned_file_count, 2 + boundary_fixture().len());
}

#[test]
fn rejects_parallel_pipeline_config_type() {
    let file = source(
        "seaglass-types/src/pipeline/config.rs",
        "#[derive(Debug)]\npub struct ExecutionConfig {\n    pub cache_enabled: bool,\n}\n",
    );

    assert_eq!(rules_for(file), vec![Rule::PipelineConfigRedefinition]);
}

#[test]
fn accepts_kernel_config_types_reexports_and_allowlisted_mapping_type() {
    let kernel = source(
        "seaglass-kernel/src/pipeline/config/execution.rs",
        "pub struct ExecutionConfig {}\npub enum ValidationFailureMode {}\n",
    );
    let reexport = source(
        "seaglass-types/src/pipeline/config.rs",
        "pub use seaglass_kernel::pipeline::{ExecutionConfig, Metadata};\npub struct MetadataView {}\n",
    );
    let mapping = source(
        "seaglass-types/src/mapping/schema.rs",
        "pub struct ValidationConfig {}\n",
    );

    assert!(rules_for(kernel).is_empty());
    assert!(rules_for(reexport).is_empty());
    assert!(rules_for(mapping).is_empty());
}

#[test]
fn declared_config_type_reads_scoped_visibility() {
    assert_eq!(
        config_types::declared_config_type("pub(crate) enum ValidationFailureMode {"),
        Some("ValidationFailureMode")
    );
    assert_eq!(
        config_types::declared_config_type("pub struct IoConfigBuilder {"),
        None
    );
    assert_eq!(
        config_types::declared_config_type("struct Metadata {"),
        None
    );
}

#[test]
fn rejects_conversion_from_kernel_config() {
    let file = source(
        "seaglass-web/src/model.rs",
        "impl From<seaglass_kernel::pipeline::Metadata> for ViewMetadata {\n}\n",
    );

    assert_eq!(rules_for(file), vec![Rule::PipelineConfigConversion]);
}

#[test]
fn rejects_silent_parameter_parse() {
    let file = source(
        "seaglass-transform-polars/src/implementations/numbers/basic.rs",
        "fn decimals(params: &Params) -> u32 {\n    params\n        .get(super::common::PARAM_DECIMALS)\n        .and_then(|value| value.parse::<u32>().ok())\n        .unwrap_or_default();\n    0\n}\n",
    );

    let findings = evaluate(&[file]).findings;
    let silent: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == Rule::SilentParamParse)
        .collect();

    assert_eq!(silent.len(), 1, "{findings:?}");
    assert_eq!(silent[0].line, Some(4));
}

#[test]
fn accepts_parse_without_parameter_lookup_or_with_error() {
    assert!(param_parse::silent_parse_offsets("let n = text.parse::<u32>().ok()").is_empty());
    assert!(param_parse::silent_parse_offsets(
        "let n = params.get(\"n\").map(|value| value.parse::<u32>()).transpose()?"
    )
    .is_empty());
    assert_eq!(
        param_parse::silent_parse_offsets("let n = params.get(\"n\").and_then(|v| v.parse().ok())")
            .len(),
        1
    );
}

#[test]
fn ignores_parse_in_test_modules_and_other_crates() {
    let test_module = source(
        "seaglass-transformations/src/lib.rs",
        "#[cfg(test)]\nmod tests {\n    fn f() { params.get(\"a\").and_then(|v| v.parse().ok()); }\n}\n",
    );
    let other_crate = source(
        "seaglass-cli/src/args.rs",
        "fn f() { params.get(\"a\").and_then(|v| v.parse().ok()); }\n",
    );

    assert!(rules_for(test_module).is_empty());
    assert!(rules_for(other_crate).is_empty());
}

#[test]
fn rejects_direct_regex_construction_outside_patterns() {
    let file = source(
        "seaglass-transform-polars/src/implementations/text/extract.rs",
        "fn f(pattern: &str) {\n    let regex = regex::Regex::new(pattern);\n}\n",
    );

    assert_eq!(rules_for(file), vec![Rule::DirectRegexConstruction]);
}

#[test]
fn accepts_regex_construction_in_patterns_and_allowlisted_fixed_patterns() {
    let owner = source(
        "seaglass-transform-polars/src/implementations/patterns.rs",
        "let regex = seaglass_types::regex_cache::compile_regex_pattern(&source);\n",
    );
    let fixed = source(
        "seaglass-transform-polars/src/implementations/text/common.rs",
        "fn compile_regex(pattern: &str) { regex::Regex::new(pattern) }\n",
    );

    assert!(rules_for(owner).is_empty());
    assert!(rules_for(fixed).is_empty());
}

#[test]
fn rejects_unpinned_polars_edges() {
    let file = source(
        "seaglass-demo/Cargo.toml",
        "[package]\nname = \"demo\"\n\n[dependencies]\npolars = { version = \"=0.55.2\" }\npolars-utils = \"0.55\"\n\n[dependencies.polars-io]\nversion = \"0.55.2\"\ndefault-features = false\n",
    );

    let lines: Vec<_> = evaluate(&[file])
        .findings
        .into_iter()
        .filter(|finding| finding.rule == Rule::PolarsDependencyEdge)
        .map(|finding| finding.line)
        .collect();

    assert_eq!(lines, vec![Some(5), Some(6), Some(8)]);
}

#[test]
fn accepts_workspace_and_exactly_pinned_polars_edges() {
    let file = source(
        "Cargo.toml",
        "[workspace.dependencies]\npolars = { version = \"=0.55.2\", default-features = false, features = [\"lazy\"] }\n\n[patch.crates-io]\npolars-io = { path = \"patches/polars-io\" }\n\n[features]\npolars = [\"dep:polars\"]\n\n[target.'cfg(not(target_arch = \"wasm32\"))'.dependencies]\npolars-io = { workspace = true, features = [\"ipc\"] }\npolars-parquet = { version = \"=0.55.2\", default-features = false }\n",
    );

    assert!(rules_for(file).is_empty());
    assert_eq!(polars_manifest::edge_problem("{ workspace = true }"), None);
}

#[test]
fn rejects_kernel_dependencies_outside_the_reviewed_set() {
    let file = source(
        "seaglass-kernel/Cargo.toml",
        "[package]\nname = \"seaglass-kernel\"\n\n[dependencies]\nlibm = \"0.2\"\nuuid = { version = \"1\", features = [\"v4\"] }\n\n[dependencies.seaglass-types]\npath = \"../seaglass-types\"\n\n[target.'cfg(unix)'.dependencies]\nrand = \"0.8\"\n\n[dev-dependencies]\nproptest = \"1\"\n",
    );

    let lines: Vec<_> = evaluate(&[file])
        .findings
        .into_iter()
        .filter(|finding| finding.rule == Rule::KernelDependency)
        .map(|finding| finding.line)
        .collect();

    assert_eq!(lines, vec![Some(6), Some(8), Some(12)]);
}

#[test]
fn accepts_reviewed_kernel_dependencies_and_other_crates() {
    let kernel = source(
        "seaglass-kernel/Cargo.toml",
        "[dependencies]\nlibm = \"0.2\"\nserde = { version = \"1.0\", default-features = false }\n\n[dev-dependencies]\nproptest = \"1\"\n",
    );
    let other = source(
        "seaglass-types/Cargo.toml",
        "[dependencies]\nuuid = \"1\"\n",
    );

    assert!(rules_for(kernel).is_empty());
    assert!(rules_for(other).is_empty());
}

#[test]
fn kernel_root_must_stay_no_std() {
    let root = source(
        "seaglass-kernel/src/lib.rs",
        "#![allow(clippy::module_name_repetitions)]\nextern crate alloc;\n",
    );

    assert_eq!(rules_for(root), vec![Rule::KernelDependency]);
}

#[test]
fn rejects_csv_reader_without_prefix_check() {
    let file = source(
        "seaglass-data-io/src/new_reader.rs",
        "fn read(bytes: &[u8]) {\n    CsvReadOptions::default().with_has_header(true);\n}\n",
    );

    assert_eq!(rules_for(file), vec![Rule::UncheckedCsvReader]);
}

#[test]
fn accepts_csv_reader_in_prefix_checking_module_and_option_return_types() {
    let checked = source(
        "seaglass-pipeline/src/executor/new_loading.rs",
        "fn read(bytes: &[u8]) {\n    reject_unsupported_csv_prefix(bytes)?;\n    CsvReader::new(cursor);\n}\n",
    );
    let signature = source(
        "seaglass-pipeline/src/options.rs",
        "pub fn options() -> CsvReadOptions {\n    todo_options()\n}\n",
    );

    assert!(rules_for(checked).is_empty());
    assert!(rules_for(signature).is_empty());
    assert_eq!(
        csv_readers::reader_constructor("let options = CsvReadOptions {"),
        Some("CsvReadOptions{")
    );
}

#[test]
fn csv_allowlist_entries_have_reasons() {
    assert!(csv_readers::ALLOWLIST
        .iter()
        .all(|(path, reason)| path.ends_with(".rs") && !reason.is_empty()));
}

#[test]
fn rejects_drifted_receipt_schema_mirror() {
    let report = evaluate(&receipt_files(
        "pub const EXECUTION_RECEIPT_SCHEMA_VERSION: u32 = 4;\n",
        RECEIPT_MIRROR_TEXT,
    ));

    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, Rule::ReceiptSchemaVersionMirror);
    assert_eq!(report.findings[0].path, receipt_version::MIRROR_PATH);
    assert_eq!(report.findings[0].line, Some(2));
}

#[test]
fn rejects_missing_receipt_schema_mirror() {
    let report = evaluate(&receipt_files(
        RECEIPT_OWNER_TEXT,
        "const OTHER: u32 = 3;\n",
    ));

    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].line, None);
}

#[test]
fn rejects_shared_dataframe_component_props() {
    let file = source(
        "seaglass-web/src/components/table.rs",
        "#[component]\nfn Table(frame: Option<SharedDataFrame>) -> Element { todo() }\n\n#[derive(Props, Clone, PartialEq)]\npub struct GridProps {\n    rows: Vec<(String, seaglass_dataframe_model::shared_df::SharedDataFrame)>,\n}\n",
    );

    let findings: Vec<_> = evaluate(&[file])
        .findings
        .into_iter()
        .filter(|finding| finding.rule == Rule::ComponentFrameProp)
        .map(|finding| finding.line)
        .collect();

    assert_eq!(findings, vec![Some(2), Some(5)]);
}

#[test]
fn accepts_frame_handle_props_and_non_component_frames() {
    let file = source(
        "seaglass-web/src/components/table.rs",
        "#[component]\nfn Table(frame: Option<FrameHandle>) -> Element { todo() }\n\nfn helper(frame: &SharedDataFrame) {}\n",
    );

    assert!(rules_for(file).is_empty());
}

#[test]
fn render_finding_uses_path_line_rule_format() {
    let rendered = render_finding(&finding(Rule::SilentParamParse, "a.rs", Some(3), "message"));

    assert_eq!(rendered, "a.rs:3 [silent-param-parse]: message");
}

#[test]
fn every_forbidden_boundary_pattern_fails_on_a_seeded_violation() {
    for guard in boundary_guards::GUARDS {
        for forbidden in guard.forbidden {
            for path in forbidden.paths {
                for pattern in forbidden.patterns {
                    let mut files = boundary_fixture();
                    let fixture_path = guarded_fixture_path(path);
                    let text = files.get_mut(&fixture_path).expect("fixture file");
                    text.push_str(&pattern.example());
                    text.push('\n');

                    let findings = boundary_findings(files);

                    assert!(
                        findings
                            .iter()
                            .any(|finding| finding.rule == Rule::BoundaryGuard(guard.label)
                                && finding.path == fixture_path
                                && finding.line.is_some()),
                        "{} did not reject {pattern:?} in {fixture_path}: {findings:?}",
                        guard.label
                    );
                }
            }
        }
    }
}

#[test]
fn every_required_boundary_symbol_fails_when_missing() {
    for guard in boundary_guards::GUARDS {
        for required in guard.required {
            for pattern in required.patterns {
                let mut files = boundary_fixture();
                let fixture_path = guarded_fixture_path(required.path);
                let text = files.get_mut(&fixture_path).expect("fixture file");
                *text = text.replace(&format!("{}\n", pattern.example()), "");

                let findings = boundary_findings(files);

                assert!(
                    findings
                        .iter()
                        .any(|finding| finding.rule == Rule::BoundaryGuard(guard.label)
                            && finding.path == required.path
                            && finding.text.contains("required boundary symbol is missing")),
                    "{} accepted a missing {pattern:?} in {}: {findings:?}",
                    guard.label,
                    required.path
                );
            }
        }
    }
}

#[test]
fn boundary_fixture_satisfies_every_guard() {
    assert_eq!(boundary_findings(boundary_fixture()), Vec::new());
}

#[test]
fn missing_guarded_file_fails_instead_of_passing_vacuously() {
    let mut files = boundary_fixture();
    files.remove("seaglass-test-harness/tests/interactionfile.rs");

    let findings = boundary_findings(files);

    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].rule,
        Rule::BoundaryGuard("e2e-reset-isolation-scope")
    );
    assert_eq!(
        findings[0].path,
        "seaglass-test-harness/tests/interactionfile.rs"
    );
}

#[test]
fn boundary_guards_skip_test_modules_comments_and_exempt_lines() {
    let mut files = boundary_fixture();
    files
        .get_mut("seaglass-types/src/debug.rs")
        .expect("fixture file")
        .push_str("// tracing:: is documented here\n#[cfg(test)]\nmod tests {\n    use tracing::info;\n}\n");
    files
        .get_mut("seaglass-viewmodel/src/commands/run_pipeline_command.rs")
        .expect("fixture file")
        .push_str("let data = seaglass_runtime::with_true_e2e_demo_data();\n");

    assert_eq!(boundary_findings(files), Vec::new());
}

#[test]
fn boundary_patterns_keep_their_shell_regex_semantics() {
    use boundary_guards::Pattern;

    assert!(Pattern::Spaced("static", "DEBUG").matches("static  DEBUG_FLAG: bool = false;"));
    assert!(!Pattern::Spaced("static", "DEBUG").matches("staticDEBUG"));
    assert!(Pattern::HexColor.matches("color: \"#00ffAA\""));
    assert!(!Pattern::HexColor.matches("#[derive(Debug)] #abc12"));
    assert!(Pattern::ManifestKey("web-sys").matches("web-sys = { workspace = true }"));
    assert!(!Pattern::ManifestKey("web-sys").matches("  web-sys = \"0.3\""));
    assert!(!Pattern::ManifestKey("js-sys").matches("js-sys-extra = \"1\""));
    assert!(Pattern::Ordered("fn undo", "Result").matches("fn undo(&mut self) -> Result<()>;"));
    assert!(!Pattern::Ordered("fn undo", "Result").matches("Result fn undo()"));
}
