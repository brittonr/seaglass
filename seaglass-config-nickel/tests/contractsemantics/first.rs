#[test]
fn common_semantic_invariant_contracts_accept_and_reject_boundaries() {
    assert_eq!(
        contract_accepts(
            "1",
            seaglass_config_nickel::contracts::COMMON,
            "PositiveInteger"
        ),
        serde_json::Value::from(1)
    );
    assert_contract_error_mentions(
        contract_rejects(
            "1.5",
            seaglass_config_nickel::contracts::COMMON,
            "PositiveInteger",
        ),
        "positive integer",
    );

    assert_eq!(
        contract_accepts(
            r#""2026-07-02T12:34:56Z""#,
            seaglass_config_nickel::contracts::COMMON,
            "Rfc3339Like"
        ),
        serde_json::Value::from("2026-07-02T12:34:56Z")
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#""2026-07-02""#,
            seaglass_config_nickel::contracts::COMMON,
            "Rfc3339Like",
        ),
        "RFC3339-like timestamp",
    );

    assert_eq!(
        contract_accepts(
            r#""browser-e2e""#,
            seaglass_config_nickel::contracts::COMMON,
            "ProfileName"
        ),
        serde_json::Value::from("browser-e2e")
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#""bad profile""#,
            seaglass_config_nickel::contracts::COMMON,
            "ProfileName",
        ),
        "profile name",
    );
}

#[test]
fn shared_strict_predicates_accept_valid_scalar_and_list_values() {
    assert_eq!(
        contract_accepts(
            r#""replace""#,
            seaglass_config_nickel::contracts::COMMON,
            "OutputModeStrict"
        ),
        serde_json::Value::from("replace")
    );
    assert_eq!(
        contract_accepts(
            r#""255, 102, 0""#,
            seaglass_config_nickel::contracts::COMMON,
            "RgbTriple"
        ),
        serde_json::Value::from("255, 102, 0")
    );
    assert_eq!(
        contract_accepts(
            r#""1rem 2px""#,
            seaglass_config_nickel::contracts::COMMON,
            "CssLengthList"
        ),
        serde_json::Value::from("1rem 2px")
    );
    assert_eq!(
        contract_accepts(
            r#"["theme"]"#,
            seaglass_config_nickel::contracts::COMMON,
            "NonEmptyArray"
        ),
        serde_json::Value::Array(vec![serde_json::Value::from("theme")])
    );
}

#[test]
fn shared_strict_predicates_reject_malformed_scalar_and_list_values() {
    let fixtures = [
        (r#""NewColumn""#, "OutputModeStrict", "replace, newcolumn"),
        (r#""999, 102, 0""#, "RgbTriple", "between 0 and 255"),
        (r#""12pt""#, "CssLength", "CSS length"),
        (r#""1px invalid""#, "CssLengthList", "CSS lengths"),
        (r#""xlsx""#, "FileFormat", "expected one of"),
        (r#""""#, "KeyChord", "keybinding chord"),
        (r#""ftp://example.test""#, "UrlLike", "http(s) URL"),
        (r#"[]"#, "NonEmptyArray", "non-empty array"),
    ];

    for (source, type_name, expected) in fixtures {
        assert_contract_error_mentions(
            contract_rejects(source, seaglass_config_nickel::contracts::COMMON, type_name),
            expected,
        );
    }
}

#[test]
fn shared_strict_output_mode_rejects_misspelled_variants() {
    assert_contract_error_mentions(
        contract_rejects(
            r#""NewColumn""#,
            seaglass_config_nickel::contracts::COMMON,
            "OutputModeStrict",
        ),
        "replace, newcolumn",
    );
}

#[test]
fn strict_pipeline_delimiter_names_normalize_to_their_character() {
    // JSON accepts `comma`, `semicolon`, `tab`, and `pipe`; writing the same name into
    // Nickel used to fail the single-character contract, so a converted document did not load.
    for (authored, expected) in [
        ("comma", ","),
        ("semicolon", ";"),
        ("TAB", "\t"),
        ("pipe", "|"),
        ("\\t", "\t"),
        ("X", "X"),
    ] {
        let source = format!(
            r#"{{ version = "0.1.0", io = {{ delimiter = "{authored}" }}, pipeline = [{{ id = "node-a", name = "A" }}] }}"#
        );
        let value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str::<
            serde_json::Value,
        >(&source)
        .must("a delimiter name should pass the strict contract");
        assert_eq!(value["io"]["delimiter"], expected, "{authored}");
    }

    let error = strict_pipeline_error(
        r#"{
          version = "0.1.0",
          io = { delimiter = "ab" },
          pipeline = [{ id = "node-a", name = "A" }],
        }"#,
        "a two-character delimiter is neither a name nor one character",
    );
    assert_contract_error_mentions(error, "single-character delimiter");
    assert_eq!(
        seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str::<serde_json::Value>(
            r#"{ version = "0.1.0", io = { delimiter = "comma" }, pipeline = [{ id = "node-a", name = "A" }] }"#,
        )
        .must("comma alias should evaluate")["io"]["delimiter"],
        ","
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn strict_pipeline_metadata_timestamp_is_rfc3339_like() {
    seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str::<serde_json::Value>(
        r#"{
          version = "0.1.0",
          metadata = { created_at = "2026-07-02T12:34:56Z" },
          pipeline = [{ id = "node-a", name = "A" }],
        }"#,
    )
    .must("RFC3339-like metadata timestamp should pass strict authored mode");

    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              metadata = { created_at = "2026-07-02" },
              pipeline = [{ id = "node-a", name = "A" }],
            }"#,
            "date-only timestamp should fail",
        ),
        "RFC3339-like timestamp",
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn config_defaults_reject_fractional_units_and_memory_budget_mismatch() {
    assert_contract_error_mentions(
        contract_rejects(
            r#"{ request_timeout_secs = 0.5, download_timeout_secs = 300, upload_timeout_secs = 300 }"#,
            seaglass_config_nickel::contracts::CONFIG_DEFAULTS_CONFIG,
            "NetworkConfig",
        ),
        "positive integer",
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#"{
              budget_mb = { wasm = 512, native = 2048 },
              limit_bytes = { wasm = 1, native = 2147483648 },
            }"#,
            seaglass_config_nickel::contracts::CONFIG_DEFAULTS_CONFIG,
            "MemoryConfig",
        ),
        "memory limit_bytes must cover budget_mb in MiB",
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn strict_pipeline_negative_fixture_matrix_rejects_named_families() {
    let fixtures = [
        StrictNegativeFixture {
            family: "primitive",
            source: r#"{ version = "bad", pipeline = [] }"#,
            expected_diagnostic: "semantic version",
        },
        StrictNegativeFixture {
            family: "nested-record",
            source: r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", position = { x = "left", y = 20 } }] }"#,
            expected_diagnostic: "Number",
        },
        StrictNegativeFixture {
            family: "parser-alignment",
            source: r#"{ version = "0.1.0", io = { input_format = "xlsx" }, pipeline = [{ id = "node-a", name = "A" }] }"#,
            expected_diagnostic: "expected one of",
        },
        StrictNegativeFixture {
            family: "graph",
            source: r#"{ version = "0.1.0", pipeline = [
              { id = "node-a", name = "A", input_source = "node-b" },
              { id = "node-b", name = "B", input_source = "node-a" },
            ] }"#,
            expected_diagnostic: "cycle",
        },
        StrictNegativeFixture {
            family: "semantic-invariant",
            source: r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", validations = [{ name = "tags", error_message = "bad", tags = ["quality", "quality"], index = 0 }] }] }"#,
            expected_diagnostic: "duplicates tag",
        },
    ];

    for fixture in fixtures {
        assert_contract_error_mentions(
            strict_pipeline_error(fixture.source, fixture.family),
            fixture.expected_diagnostic,
        );
    }
}
