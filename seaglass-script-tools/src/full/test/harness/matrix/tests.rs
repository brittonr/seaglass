const EXPECTED_COMPLETE_WORKSPACE_MEMBERS: usize = 2;
const EXPECTED_COMPLETE_AREAS: usize = 1;
const EXPECTED_COMPLETE_RAIL_COMMANDS: usize = 8;

const COMPLETE_WORKSPACE: &str = r#"
[workspace]
members = [
  "crate-a",
  "crate-b",
]
"#;

const DOCS_FIXTURE_WORKSPACE: &str = r#"
[workspace]
members = ["fixture-crate"]
"#;

const COMPLETE_MATRIX: &str = r#"
let FullTestHarnessMatrix = {} in
{
  workspace_areas = [
    {
      area = "fixture-area",
      members = ["crate-a", "crate-b"],
      rails = [
        {
          name = "fixture rail",
          command = "scripts/check-fixture.sh",
          kind = "unit",
          default_local = false,
          evidence = ["target/fixture.log"],
        },
      ],
      positive_cases = ["happy path"],
      negative_cases = ["bad input"],
      failure_handoff = "attach logs",
    },
  ],
  cross_cutting_rails = [
    {
      name = "cross integration rail",
      command = "scripts/check-cross-integration.sh",
      kind = "integration",
      default_local = false,
      evidence = ["target/cross-integration.log"],
    },
    {
      name = "cross negative rail",
      command = "scripts/check-cross-negative.sh",
      kind = "negative",
      default_local = false,
      evidence = ["target/cross-negative.log"],
    },
    {
      name = "cross browser rail",
      command = "scripts/check-cross-browser.sh",
      kind = "browser",
      default_local = false,
      evidence = ["target/cross-browser.log"],
    },
    {
      name = "cross visual rail",
      command = "scripts/check-cross-visual.sh",
      kind = "visual",
      default_local = false,
      evidence = ["target/cross-visual.log"],
    },
    {
      name = "cross live rail",
      command = "scripts/check-cross-live.sh",
      kind = "live",
      default_local = false,
      evidence = ["target/cross-live.log"],
    },
    {
      name = "cross property rail",
      command = "scripts/check-cross-property.sh",
      kind = "property-stress",
      default_local = false,
      evidence = ["target/cross-property.log"],
    },
    {
      name = "cross release rail",
      command = "scripts/check-cross-release.sh",
      kind = "release-readiness",
      default_local = false,
      evidence = ["target/cross-release.log"],
    },
  ],
  required_coverage_kinds = ["unit", "integration", "negative", "browser", "visual", "live", "property-stress", "release-readiness"],
} | FullTestHarnessMatrix
"#;

const COMPLETE_DOC: &str = r#"
# Full test harness

Run scripts/check-full-test-harness-matrix.sh.
Run scripts/check-full-test-harness-matrix.sh --model.
Run scripts/check-full-test-harness-matrix.sh --report.
Reject unsupported rail kinds, stale `Run with:` comments, and unclassified ignored tests.
Run cargo nextest run --workspace -P ci.
Run await runOmpBrowserRail() in active OMP JavaScript Eval.
Run scripts/dogfood-release-readiness.sh.
Positive and negative coverage is required.
"#;

const COMPLETE_SCRIPT: &str = r#"
exec cargo run -p seaglass-script-tools --bin check-full-test-harness-matrix -- "$@"
"#;

const COMPLETE_BIN: &str = r#"
fn main() { let _ = run_analysis; }
"#;

const COMPLETE_RELEASE: &str = r#"
Full test harness matrix
scripts/check-full-test-harness-matrix.sh
"#;

const COMPLETE_SUPPORT: &str = r#"
Full test harness matrix
scripts/check-full-test-harness-matrix.sh
"#;

const COMPLETE_README: &str = r#"
See docs/full-test-harness.md.
"#;

fn project_root() -> std::path::PathBuf {
    let mut root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.pop();
    root
}

fn evaluate_docs_contract_fixture(path: &std::path::Path) -> String {
    match seaglass_nickel_eval::evaluate_file::<serde_json::Value>(path) {
        Ok(value) => match super::parse::matrix_from_canonical_value(value) {
            Ok(_) => "unexpected pass".to_string(),
            Err(error) => error.to_string(),
        },
        Err(error) => error.to_string(),
    }
}

fn evaluate_docs_checker_fixture(path: &std::path::Path) -> String {
    let value = match seaglass_nickel_eval::evaluate_file::<serde_json::Value>(path) {
        Ok(value) => value,
        Err(error) => return error.to_string(),
    };
    let matrix = match super::parse::matrix_from_canonical_value(value) {
        Ok(matrix) => matrix,
        Err(error) => return error.to_string(),
    };
    let texts = docs_fixture_texts();
    match super::validate::check_contract_validated_with_metadata(texts, &[], matrix) {
        Ok(_) => "unexpected pass".to_string(),
        Err(error) => error.to_string(),
    }
}

fn complete_texts<'a>() -> super::validate::Texts<'a> {
    super::validate::Texts {
        workspace_manifest: COMPLETE_WORKSPACE,
        matrix: COMPLETE_MATRIX,
        matrix_doc: COMPLETE_DOC,
        check_script: COMPLETE_SCRIPT,
        check_bin: COMPLETE_BIN,
        release_source: COMPLETE_RELEASE,
        release_doc: COMPLETE_RELEASE,
        support_doc: COMPLETE_SUPPORT,
        readme: COMPLETE_README,
    }
}

fn docs_fixture_texts<'a>() -> super::validate::Texts<'a> {
    let mut texts = complete_texts();
    texts.workspace_manifest = DOCS_FIXTURE_WORKSPACE;
    texts
}

fn ui_allocation_matrix() -> String {
    COMPLETE_MATRIX
        .replace(
            "area = \"fixture-area\"",
            "area = \"ui-web-platform-shell\"",
        )
        .replace(
            "positive_cases = [\"happy path\"]",
            "positive_cases = [\"fast component contracts cover rendered props\", \"browser integration covers WASM boot\"]",
        )
        .replace(
            "negative_cases = [\"bad input\"]",
            "negative_cases = [\"fast component contracts reject disabled controls\", \"browser integration captures failure bundle redaction\"]",
        )
        .replace(
            "failure_handoff = \"attach logs\"",
            "failure_handoff = \"attach component rail stdout and browser failure bundle path\"",
        )
}

#[test]
fn accepts_complete() -> super::Result<()> {
    let validated = super::validate::check(complete_texts())?;

    assert_eq!(
        validated.report.workspace_members,
        EXPECTED_COMPLETE_WORKSPACE_MEMBERS
    );
    assert_eq!(validated.report.workspace_areas, EXPECTED_COMPLETE_AREAS);
    assert_eq!(
        validated.report.required_matrix_tokens,
        super::REQUIRED_MATRIX_TOKENS.len()
    );
    assert_eq!(
        validated.selection_model.rails.len(),
        EXPECTED_COMPLETE_RAIL_COMMANDS
    );
    assert_eq!(
        validated.selection_model.rails[0].owner_area,
        "fixture-area"
    );
    assert_eq!(validated.selection_model.rails[0].kind, "unit");
    assert!(validated.selection_model.rails[0]
        .scope_warning
        .contains("Generated selection"));
    Ok(())
}

#[test]
fn accepts_ui_coverage_allocation_contract() -> super::Result<()> {
    let matrix = ui_allocation_matrix();
    let mut texts = complete_texts();
    texts.matrix = &matrix;

    let validated = super::validate::check(texts)?;

    assert_eq!(validated.report.workspace_areas, EXPECTED_COMPLETE_AREAS);
    assert_eq!(
        validated.selection_model.rails[0].owner_area,
        super::UI_WEB_PLATFORM_AREA
    );
    Ok(())
}

#[test]
fn rejects_ui_area_without_fast_component_negative_allocation() {
    let matrix = ui_allocation_matrix().replace(
        "fast component contracts reject disabled controls",
        "component checks reject disabled controls",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix;

    let error =
        super::validate::check(texts).expect_err("UI area must name fast negative allocation");

    assert!(matches!(
        error,
        super::Error::MissingUiCoverageAllocation { area, field, token }
        if area == super::UI_WEB_PLATFORM_AREA
            && field == super::NEGATIVE_CASES_FIELD
            && token == super::UI_FAST_COMPONENT_ALLOCATION_TOKEN
    ));
}

#[test]
fn accepts_contract_validated_canonical_matrix() -> super::Result<()> {
    let canonical = serde_json::json!({
        "required_coverage_kinds": ["unit", "negative"],
        "workspace_areas": [
            {
                "area": "fixture-area",
                "members": ["crate-a", "crate-b"],
                "rails": [
                    {
                        "name": "fixture rail from export",
                        "command": "scripts/check-fixture.sh",
                        "kind": "negative",
                        "default_local": true,
                        "evidence": ["target/fixture.log"]
                    }
                ],
                "positive_cases": ["happy path"],
                "negative_cases": ["bad input"],
                "failure_handoff": "attach logs"
            }
        ],
        "cross_cutting_rails": [
            {
                "name": "cross rail",
                "command": "scripts/check-cross.sh",
                "kind": "unit",
                "default_local": false,
                "evidence": ["target/cross.log"]
            }
        ]
    });
    let matrix = super::parse::matrix_from_canonical_value(canonical)?;

    let validated =
        super::validate::check_contract_validated_with_metadata(complete_texts(), &[], matrix)?;

    assert_eq!(
        validated.selection_model.rails[0].rail_name,
        "fixture rail from export"
    );
    assert_eq!(validated.selection_model.rails[0].kind, "negative");
    assert!(validated.selection_model.rails[0].default_local);
    Ok(())
}

#[test]
fn rejects_malformed_contract_export_without_workspace_areas() {
    let canonical = serde_json::json!({
        "required_coverage_kinds": ["unit"],
        "cross_cutting_rails": []
    });

    let error = super::parse::matrix_from_canonical_value(canonical)
        .expect_err("canonical export missing workspace_areas must fail");

    assert!(matches!(
        error,
        super::Error::PolicyCanonicalSchema {
            path: super::MATRIX_POLICY_PATH,
            ..
        }
    ));
}

#[test]
fn policy_fingerprint_names_contract_validated_export() -> super::Result<()> {
    let fingerprint = super::policy_fingerprint(br#"{"workspace_areas":[]}"#)?;

    assert_eq!(
        fingerprint.algorithm,
        seaglass_content_identity::BLAKE3_256_ALGORITHM
    );
    assert_eq!(
        fingerprint.domain,
        seaglass_content_identity::FingerprintDomain::FullTestHarnessMatrixPolicy.as_str()
    );
    assert!(!fingerprint.digest.is_empty());
    Ok(())
}

#[test]
fn workspace_manifest_parses_inline_members() {
    let manifest = r#"
[workspace]
members = ["crate-a", "crate-b"]
"#;

    let members = super::parse::workspace_members(manifest).expect("workspace members");

    assert_eq!(members, vec!["crate-a".to_string(), "crate-b".to_string()]);
}

#[test]
fn workspace_manifest_ignores_commented_members() {
    let manifest = r#"
[workspace]
members = [
  "crate-a",
  # "crate-b"
]
"#;

    let members = super::parse::workspace_members(manifest).expect("workspace members");

    assert_eq!(members, vec!["crate-a".to_string()]);
}

#[test]
fn extracts_script_path_without_command_arguments() {
    assert_eq!(
        super::script_path_from_command("scripts/check-fixture.sh --metadata-only"),
        Some("scripts/check-fixture.sh")
    );
    assert_eq!(super::script_path_from_command("cargo test -p crate"), None);
}

#[test]
fn rejects_workspace_member_without_area_member_entry() {
    let matrix_without_crate = COMPLETE_MATRIX.replace(
        "members = [\"crate-a\", \"crate-b\"]",
        "members = [\"crate-a\", \"other-crate\"]",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_without_crate;

    let error = super::validate::check(texts).expect_err("missing crate coverage must fail");

    assert!(matches!(
        error,
        super::Error::UnknownWorkspaceMember { area, member }
        if area == "fixture-area" && member == "other-crate"
    ));
}

#[test]
fn rejects_member_satisfied_only_by_comment() {
    let matrix_with_comment_only_member = COMPLETE_MATRIX.replace(
        "members = [\"crate-a\", \"crate-b\"]",
        "members = [\"crate-a\", # misleading comment: \"crate-b\"\n      ]",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_comment_only_member;

    let error = super::validate::check(texts).expect_err("comment-only member must fail");

    assert!(matches!(
        error,
        super::Error::MissingWorkspaceMember { member }
        if member == "crate-b"
    ));
}

#[test]
fn strips_comments_without_touching_hash_inside_strings() {
    let nickel = "members = [\"crate-a#not-comment\", # \"crate-b\"\n]\n";

    let stripped = super::parse::strip_line_comments(nickel);

    assert!(stripped.contains("\"crate-a#not-comment\""));
    assert!(!stripped.contains("crate-b"));
}

#[test]
fn rejects_without_negative_cases() {
    let matrix_without_negative = COMPLETE_MATRIX.replace("negative_cases", "sad_cases");
    let mut texts = complete_texts();
    texts.matrix = &matrix_without_negative;

    let error = super::validate::check(texts).expect_err("missing negative coverage must fail");

    assert!(matches!(
        error,
        super::Error::MissingField {
            context,
            field: super::NEGATIVE_CASES_FIELD,
        } if context == "fixture-area"
    ));
}

#[test]
fn rejects_area_without_failure_handoff() {
    let matrix_without_handoff = COMPLETE_MATRIX.replace(
        "failure_handoff = \"attach logs\",",
        "# failure_handoff intentionally absent from this area",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_without_handoff;

    let error = super::validate::check(texts).expect_err("each area needs a handoff");

    assert!(matches!(
        error,
        super::Error::MissingField {
            context,
            field: super::FAILURE_HANDOFF_FIELD,
        } if context == "fixture-area"
    ));
}

#[test]
fn docs_contract_negative_fixtures_fail_closed() {
    let root = project_root();
    let cases = [
        (
            "docs/fixtures/docs-contracts/negative/missing-positive-cases.ncl",
            "positive_cases",
        ),
        (
            "docs/fixtures/docs-contracts/negative/missing-negative-cases.ncl",
            "negative_cases",
        ),
        (
            "docs/fixtures/docs-contracts/negative/missing-evidence.ncl",
            "evidence",
        ),
        (
            "docs/fixtures/docs-contracts/negative/invalid-default-local.ncl",
            "default_local",
        ),
        (
            "docs/fixtures/docs-contracts/negative/missing-failure-handoff.ncl",
            "failure_handoff",
        ),
        (
            "docs/fixtures/docs-contracts/negative/invalid-kind.ncl",
            "coverage kind",
        ),
        (
            "docs/fixtures/docs-contracts/negative/empty-positive-cases.ncl",
            "non-empty array",
        ),
        (
            "docs/fixtures/docs-contracts/negative/empty-evidence.ncl",
            "non-empty array",
        ),
        (
            "docs/fixtures/docs-contracts/negative/invalid-evidence-path.ncl",
            "repository-relative evidence path",
        ),
    ];

    for (relative, expected) in cases {
        let path = root.join(relative);
        let diagnostic = evaluate_docs_contract_fixture(&path);
        assert!(
            diagnostic.contains(expected),
            "{} did not contain {expected}: {diagnostic}",
            path.display()
        );
    }
}

#[test]
fn docs_checker_negative_fixtures_fail_closed() {
    let root = project_root();
    let cases = [
        (
            "docs/fixtures/docs-contracts/negative/missing-coverage-kind-representation.ncl",
            "required coverage kind browser has no rail representation",
        ),
        (
            "docs/fixtures/docs-contracts/negative/duplicate-rail-name.ncl",
            "duplicate rail name fixture",
        ),
        (
            "docs/fixtures/docs-contracts/negative/duplicate-members.ncl",
            "duplicate workspace member fixture-crate",
        ),
    ];

    for (relative, expected) in cases {
        let path = root.join(relative);
        let diagnostic = evaluate_docs_checker_fixture(&path);
        assert!(
            diagnostic.contains(expected),
            "{} did not contain {expected}: {diagnostic}",
            path.display()
        );
    }
}

#[test]
fn rejects_area_without_rails() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let matrix_without_rails = COMPLETE_MATRIX.replace(
        r#"rails = [
        {
          name = "fixture rail",
          command = "scripts/check-fixture.sh",
          kind = "unit",
          default_local = false,
          evidence = ["target/fixture.log"],
        },
      ],"#,
        "rails = [],",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_without_rails;

    let error = super::validate::check(texts).expect_err("each area needs rails");

    assert!(matches!(
        error,
        super::Error::EmptyField {
            context,
            field: super::RAILS_FIELD,
        } if context == "fixture-area"
    ));
}

#[test]
fn rejects_duplicate_workspace_member() {
    let matrix_with_duplicate = COMPLETE_MATRIX.replace(
        "members = [\"crate-a\", \"crate-b\"]",
        "members = [\"crate-a\", \"crate-b\", \"crate-a\"]",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_duplicate;

    let error = super::validate::check(texts).expect_err("duplicate member must fail");

    assert!(matches!(
        error,
        super::Error::DuplicateWorkspaceMember { member, .. }
        if member == "crate-a"
    ));
}

#[test]
fn rejects_release_rail_without_gate() {
    let mut texts = complete_texts();
    texts.release_source = "scripts/check-full-test-harness-matrix.sh";

    let error = super::validate::check(texts).expect_err("release rail must include matrix gate");

    assert!(matches!(
        error,
        super::Error::MissingToken {
            artifact: super::RELEASE_RAIL_SOURCE_PATH,
            token: super::MATRIX_GATE_NAME,
        }
    ));
}

#[test]
fn renders_selection_report_with_scope_boundaries() -> super::Result<()> {
    let validated = super::validate::check(complete_texts())?;

    let report = super::render_selection_report(&validated.selection_model);

    assert!(report.contains("# Full test harness rail-selection report"));
    assert!(report.contains("executable-command: `scripts/check-fixture.sh`"));
    assert!(report.contains("advisory or scoped"));
    Ok(())
}

#[test]
fn rejects_unsupported_rail_kind() {
    let matrix_with_bad_kind = COMPLETE_MATRIX.replace("kind = \"unit\"", "kind = \"surprise\"");
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_bad_kind;

    let error = super::validate::check(texts).expect_err("unsupported kind must fail");

    assert!(matches!(
        error,
        super::Error::UnsupportedRailKind { context, kind }
        if context.contains("fixture rail") && kind == "surprise"
    ));
}

#[test]
fn rejects_duplicate_required_coverage_kind() {
    let matrix_with_duplicate =
        COMPLETE_MATRIX.replace("\"unit\", \"integration\"", "\"unit\", \"unit\"");
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_duplicate;

    let error = super::validate::check(texts).expect_err("duplicate kind must fail");

    assert!(matches!(
        error,
        super::Error::DuplicateRequiredCoverageKind { kind } if kind == "unit"
    ));
}

#[test]
fn rejects_missing_required_coverage_kind_representation() {
    let matrix_without_live = COMPLETE_MATRIX.replace("kind = \"live\"", "kind = \"unit\"");
    let mut texts = complete_texts();
    texts.matrix = &matrix_without_live;

    let error = super::validate::check(texts).expect_err("missing live rail must fail");

    assert!(matches!(
        error,
        super::Error::MissingCoverageKindRepresentation { kind } if kind == "live"
    ));
}

#[test]
fn rejects_duplicate_rail_name() {
    let matrix_with_duplicate = COMPLETE_MATRIX.replace(
        "name = \"cross integration rail\"",
        "name = \"fixture rail\"",
    );
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_duplicate;

    let error = super::validate::check(texts).expect_err("duplicate rail name must fail");

    assert!(matches!(
        error,
        super::Error::DuplicateRailName { name, contexts }
        if name == "fixture rail" && contexts.contains("cross-cutting")
    ));
}

#[test]
fn rejects_invalid_evidence_path() {
    let matrix_with_bad_path = COMPLETE_MATRIX.replace("target/fixture.log", "../secret.log");
    let mut texts = complete_texts();
    texts.matrix = &matrix_with_bad_path;

    let error = super::validate::check(texts).expect_err("parent traversal must fail");

    assert!(matches!(
        error,
        super::Error::InvalidEvidencePath { context, path, reason }
        if context.contains("fixture rail")
            && path == "../secret.log"
            && reason == super::EVIDENCE_PATH_REASON_TRAVERSAL
    ));
}

#[test]
fn accepts_classified_ignored_test_metadata() -> super::Result<()> {
    let metadata = [super::metadata::MetadataFile {
        path: "crate/tests/negative.rs".to_string(),
        text: r#"
#[test]
#[ignore = "stdio bridge now drains malformed stdin without process failure; parser unit tests cover malformed frames"]
fn ignored_negative_case() {}
"#
        .to_string(),
    }];

    let validated = super::validate::check_with_metadata(complete_texts(), &metadata)?;

    assert_eq!(
        validated.selection_model.rails.len(),
        EXPECTED_COMPLETE_RAIL_COMMANDS
    );
    Ok(())
}

#[test]
fn rejects_stale_run_comment_metadata() {
    let metadata = [super::metadata::MetadataFile {
        path: "crate/tests/stale.rs".to_string(),
        text: "//! Run with: cargo nextest run -p stale-crate\n".to_string(),
    }];

    let error = super::validate::check_with_metadata(complete_texts(), &metadata)
        .expect_err("stale run comment must fail");

    assert!(
        matches!(error, super::Error::MetadataDrift { summary } if summary.contains("StaleRunComment") && summary.contains("stale-crate"))
    );
}

#[test]
fn rejects_unclassified_ignored_test_metadata() {
    let metadata = [super::metadata::MetadataFile {
        path: "crate/tests/unclassified.rs".to_string(),
        text: r#"
#[test]
#[ignore = "temporary local only"]
fn ignored_without_matrix_kind() {}
"#
        .to_string(),
    }];

    let error = super::validate::check_with_metadata(complete_texts(), &metadata)
        .expect_err("unclassified ignored test must fail");

    assert!(
        matches!(error, super::Error::MetadataDrift { summary } if summary.contains("UnclassifiedIgnoredTest") && summary.contains("ignored_without_matrix_kind"))
    );
}
