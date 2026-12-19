use super::*;

#[test]
fn human_size_formats_legacy_style_units() {
    assert_eq!(bundle::human_size(999), "999B");
    assert_eq!(bundle::human_size(2048), "2.0K");
}

#[test]
fn inline_style_replacer_handles_simple_mapping() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("component.rs");
    std::fs::write(&file, "rsx! { div { style: \"display: flex;\" } }").unwrap();
    let replaced = css::replace_inline_styles_in_file(&file).unwrap();
    assert_eq!(replaced, 1);
    assert!(std::fs::read_to_string(file)
        .unwrap()
        .contains("class: \"d-flex\""));
}

#[test]
fn nickel_parser_reads_visual_config_defaults() {
    let config = r#"
            app_url | default = "http://localhost:8090",
            build_profile | default = "wasm-dev",
        "#;
    assert_eq!(
        browser::config::parse_nickel_port(browser::config::NickelField {
            config,
            name: "app_url"
        }),
        Some("8090".to_string())
    );
    assert_eq!(
        browser::config::parse_nickel_string(browser::config::NickelField {
            config,
            name: "build_profile"
        }),
        Some("wasm-dev".to_string())
    );
}

#[test]
fn nickel_parser_strips_inline_comments_after_quotes() {
    let config = r#"
            build_profile | default = "wasm-dev", # fast build
            app_url | default = "http://localhost:8090", # dev server
        "#;
    assert_eq!(
        browser::config::parse_nickel_string(browser::config::NickelField {
            config,
            name: "build_profile"
        }),
        Some("wasm-dev".to_string())
    );
    assert_eq!(
        browser::config::parse_nickel_port(browser::config::NickelField {
            config,
            name: "app_url"
        }),
        Some("8090".to_string())
    );
}


#[test]
fn octet_rustflags_adds_dylint_cfg() {
    assert_eq!(
        octet::rustflags_with_dylint_cfg(Some("-Ctarget-cpu=native")),
        "-Ctarget-cpu=native --cfg=dylint"
    );
    assert_eq!(
        octet::rustflags_with_dylint_cfg(Some("--cfg dylint -Awarnings")),
        "--cfg dylint -Awarnings"
    );
}

#[test]
fn octet_encoded_rustflags_adds_dylint_cfg() {
    let flags = octet::encoded_rustflags_with_dylint_cfg(Some("-Awarnings"));
    assert_eq!(flags, "-Awarnings\u{1f}--cfg=dylint");

    let existing = "--cfg\u{1f}dylint\u{1f}-Awarnings";
    assert_eq!(
        octet::encoded_rustflags_with_dylint_cfg(Some(existing)),
        existing
    );
}

#[test]
fn octet_rustflags_treats_blank_as_missing() {
    assert_eq!(octet::rustflags_with_dylint_cfg(None), "--cfg=dylint");
    assert_eq!(
        octet::rustflags_with_dylint_cfg(Some("  \t  ")),
        "--cfg=dylint"
    );
}

#[test]
fn octet_defaults_cargo_incremental_off_unless_set() {
    let incremental = |command: &std::process::Command| {
        command
            .get_envs()
            .find(|(key, _)| *key == "CARGO_INCREMENTAL")
            .map(|(_, value)| value.map(std::ffi::OsStr::to_os_string))
    };
    let mut unset = std::process::Command::new("cargo");
    octet::apply_incremental_default(&mut unset, None);
    assert_eq!(incremental(&unset), Some(Some("0".into())));

    let mut set = std::process::Command::new("cargo");
    octet::apply_incremental_default(&mut set, Some(std::ffi::OsStr::new("1")));
    assert_eq!(incremental(&set), None, "a caller's CARGO_INCREMENTAL is inherited");
}

#[test]
fn octet_stderr_detects_product_compile_diagnostics() {
    let stderr =
        "error: source file is too long\n  --> seaglass-document/src/common/schema.rs:1:1\n";

    assert!(octet::stderr_has_product_diagnostic(stderr));
}

#[test]
fn octet_stderr_allows_external_only_compile_diagnostics() {
    let stderr =
        "error: module filename is invalid\n  --> patches/polars-core/src/any_value.rs:1:1\n";

    assert!(!octet::stderr_has_product_diagnostic(stderr));
}

#[test]
fn octet_filter_drops_external_source_findings() {
    const FILTERED_EXTERNAL_FINDINGS: usize = 5;
    const EXTERNAL_VENDOR_FINDINGS: usize = 4;
    const PATCHED_VENDOR_FINDINGS: usize = 1;
    const PRODUCT_FINDINGS: usize = 1;

    let output = r#"{"lint":"module_file_count","file":"/nix/store/tool/lib/rustlib/src/rust/library/core/src/clone.rs"}
{"lint":"path_segment_repetition","file":"/home/brittonr/.cargo/registry/src/index.crates.io-abc/dioxus-hooks/src/lib.rs"}
{"lint":"module_file_count","file":"/home/brittonr/.cargo/git/checkouts/components-abc/primitives/src/accordion.rs"}
{"lint":"underscore_in_module_filename","file":"patches/polars-core/src/chunked_array/arg_min_max.rs"}
{"lint":"non_trait_imports","file":"vendor/h3-iroh/src/lib.rs"}
{"lint":"module_file_count","file":"seaglass-script-tools/src/lib.rs"}
"#;

    let findings = octet::findings_without_external_sources(output);

    assert_eq!(findings.filtered_count, FILTERED_EXTERNAL_FINDINGS);
    assert_eq!(
        findings.count(octet::SourceOwnership::ExternalVendor),
        EXTERNAL_VENDOR_FINDINGS
    );
    assert_eq!(
        findings.count(octet::SourceOwnership::PatchedVendor),
        PATCHED_VENDOR_FINDINGS
    );
    assert_eq!(
        findings.count(octet::SourceOwnership::Product),
        PRODUCT_FINDINGS
    );
    assert!(findings.diagnostics.is_empty());
    assert!(findings.kept.contains("seaglass-script-tools/src/lib.rs"));
    assert!(!findings.kept.contains("/nix/store/tool"));
    assert!(!findings.kept.contains("/.cargo/registry/src/"));
    assert!(!findings.kept.contains("/.cargo/git/checkouts/"));
    assert!(!findings.kept.contains("patches/polars-core"));
    assert!(!findings.kept.contains("vendor/h3-iroh"));
}

#[test]
fn octet_filter_reports_non_product_local_buckets() {
    const PRODUCT_FINDINGS: usize = 1;
    const GENERATED_FINDINGS: usize = 1;
    const TEST_SUPPORT_FINDINGS: usize = 2;

    let output = r#"{"lint":"module_file_count","file":"./seaglass-web/src/app.rs"}
{"lint":"non_trait_imports","file":"seaglass-constants/src/generated/spacing.rs"}
{"lint":"path_segment_repetition","file":"test-support/seaglass-runtime-fixtures/src/lib.rs"}
{"lint":"module_file_count","file":"tests/e2e/interaction.rs"}
"#;

    let findings = octet::findings_without_external_sources(output);

    assert_eq!(findings.filtered_count, 0);
    assert_eq!(
        findings.count(octet::SourceOwnership::Product),
        PRODUCT_FINDINGS
    );
    assert_eq!(
        findings.count(octet::SourceOwnership::Generated),
        GENERATED_FINDINGS
    );
    assert_eq!(
        findings.count(octet::SourceOwnership::TestSupport),
        TEST_SUPPORT_FINDINGS
    );
    assert!(findings.kept.contains("seaglass-web/src/app.rs"));
    assert!(findings
        .kept
        .contains("seaglass-constants/src/generated/spacing.rs"));
    assert!(findings
        .kept
        .contains("test-support/seaglass-runtime-fixtures"));
    assert!(findings.kept.contains("tests/e2e/interaction.rs"));
}

#[test]
fn octet_filter_reports_malformed_and_unknown_inputs() {
    const MALFORMED_FINDINGS: usize = 3;
    const UNKNOWN_FINDINGS: usize = 2;
    const EXPECTED_DIAGNOSTICS: usize = MALFORMED_FINDINGS.saturating_add(UNKNOWN_FINDINGS);

    let output = r#"{"lint":"module_file_count"}
{"lint":"module_file_count","file":false}
not json
{"lint":"underscore_in_module_filename","file":"patches/local-experiment/src/lib.rs"}
{"lint":"non_trait_imports","file":"third-party/generated-crate/src/lib.rs"}
"#;

    let findings = octet::findings_without_external_sources(output);

    assert_eq!(findings.filtered_count, 0);
    assert_eq!(
        findings.count(octet::SourceOwnership::Malformed),
        MALFORMED_FINDINGS
    );
    assert_eq!(
        findings.count(octet::SourceOwnership::Unknown),
        UNKNOWN_FINDINGS
    );
    assert_eq!(findings.diagnostics.len(), EXPECTED_DIAGNOSTICS);
    assert!(findings.kept.contains("module_file_count"));
    assert!(findings.kept.contains("not json"));
    assert!(findings.kept.contains("patches/local-experiment"));
    assert!(findings.kept.contains("third-party/generated-crate"));
    assert!(findings.diagnostics.iter().any(|diagnostic| {
        diagnostic.reason == "patched source is missing an explicit vendor path policy"
    }));
}

#[test]
fn octet_filter_never_counts_patched_polars_as_product() {
    const FILTERED_EXTERNAL_FINDINGS: usize = 1;
    const PATCHED_VENDOR_FINDINGS: usize = 1;

    let output = r#"{"lint":"module_file_count","file":"patches/polars-io/src/cloud/options.rs"}
"#;

    let findings = octet::findings_without_external_sources(output);

    assert_eq!(findings.filtered_count, FILTERED_EXTERNAL_FINDINGS);
    assert_eq!(
        findings.count(octet::SourceOwnership::PatchedVendor),
        PATCHED_VENDOR_FINDINGS
    );
    assert_eq!(findings.count(octet::SourceOwnership::Product), 0);
    assert!(findings.kept.is_empty());
}

#[test]
fn mark_browser_summary_promotes_pending_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("browser-matrix-summary.json");
    std::fs::write(
        &path,
        "{\n  \"ok\": false,\n  \"visual_editor\": \"pending\"\n}\n",
    )
    .unwrap();
    evidence::mark_browser_summary_ok(&path).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("\"ok\": true"));
    assert!(text.contains("\"visual_editor\": \"passed\""));
}
