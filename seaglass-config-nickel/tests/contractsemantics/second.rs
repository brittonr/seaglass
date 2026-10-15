#[test]
fn strict_pipeline_mode_accepts_valid_sparse_ordering() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(VALID_STRICT_PIPELINE)
        .must("strict authored pipeline should pass");

    assert_eq!(value["pipeline"][0]["id"], "node-a");
}

#[test]
fn strict_pipeline_mode_accepts_declared_extension_transforms_as_contract_data() {
    let source = format!(
        r#"{{
          version = "0.1.0",
          pipeline = [{{
            id = "node-a",
            name = "extension-owned",
            transformations = [
              {{ "type" = "{DECLARED_PLUGIN_TRANSFORM}", params = {{ provider = "acme" }}, index = 0 }},
              {{ "type" = "{DECLARED_CUSTOM_TRANSFORM}", params = {{ provider = "lab" }}, index = 1 }},
            ],
          }}],
        }}"#
    );
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(&source)
        .must("strict authored pipeline should accept declared extension markers");

    assert_eq!(
        value["pipeline"][0]["transformations"][0]["type"],
        DECLARED_PLUGIN_TRANSFORM
    );
    assert_eq!(
        value["pipeline"][0]["transformations"][1]["type"],
        DECLARED_CUSTOM_TRANSFORM
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_rejects_typo_like_unknown_transform_names() {
    let fixtures = [
        StrictNegativeFixture {
            family: "near-miss built-in",
            source: r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Trimm", index = 0 }] }] }"#,
            expected_diagnostic: TYPO_TRANSFORM,
        },
        StrictNegativeFixture {
            family: "unqualified legacy plugin name",
            source: r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "PluginOwned", index = 0 }] }] }"#,
            expected_diagnostic: LEGACY_UNKNOWN_TRANSFORM,
        },
        StrictNegativeFixture {
            family: "invalid extension marker",
            source: r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "plugin:MissingProvider", index = 0 }] }] }"#,
            expected_diagnostic: "plugin:<provider>.<transform>",
        },
    ];

    for fixture in fixtures {
        assert_contract_error_mentions(
            strict_pipeline_error(fixture.source, fixture.family),
            fixture.expected_diagnostic,
        );
    }
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn compatibility_import_mode_preserves_legacy_unknown_transform_names() {
    let source = r#"{
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "legacy",
        transformations = [{ "type" = "PluginOwned", params = { arbitrary = 42 }, index = 0 }],
      }],
    }"#;

    let strict_error = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::PipelineContractSource {
        source,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::StrictAuthored,
    })
    .must_err("strict authored mode should reject unqualified unknown transform names");
    let compatibility_value = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::PipelineContractSource {
        source,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::CompatibilityImport,
    })
    .must("compatibility import mode should preserve legacy unknown transform names");

    assert_contract_error_mentions(strict_error, LEGACY_UNKNOWN_TRANSFORM);
    assert_eq!(
        compatibility_value["pipeline"][0]["transformations"][0]["type"],
        LEGACY_UNKNOWN_TRANSFORM
    );
}

#[test]
fn strict_pipeline_mode_accepts_first_class_sink_intent() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
        r#"{
          version = "0.1.0",
          pipeline = [{ id = "node-a", name = "A" }],
          sinks = [
            {
              id = "sink-a",
              node_id = "node-a",
              target = { kind = "local_file", identity = "output.csv" },
              format = "csv",
              write_policy = { mode = "overwrite", allow_overwrite = true },
              bounds = { max_rows = 100, max_bytes = 1024 },
              accepted_schema = {
                strict = true,
                columns = [{ name = "name", data_type = "text", nullable = false }],
              },
              role_metadata = {
                role = "sink",
                provider = "plugin:local-file",
                authority = "declared",
                accepted_schema = {
                  strict = true,
                  columns = [{ name = "name", data_type = "text", nullable = false }],
                },
                compatibility_node_id = "node-a",
                output_policy = "consumes_rows",
              },
            },
            {
              id = "sink-memory",
              target = { kind = "memory", identity = "preview" },
              format = "json",
              write_policy = { mode = "dry_run" },
            },
          ],
        }"#,
    )
    .must("strict authored pipeline should accept first-class sink intent");

    assert_eq!(value["sinks"][0]["target"]["kind"], "local_file");
    assert_eq!(value["sinks"][0]["role_metadata"]["role"], "sink");
    assert_eq!(
        value["sinks"][0]["role_metadata"]["output_policy"],
        "consumes_rows"
    );
    assert_eq!(value["sinks"][1]["target"]["kind"], "memory");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"))]
fn strict_pipeline_mode_rejects_malformed_first_class_sink_intent() {
    let fixtures = [
        StrictNegativeFixture {
            family: "blank sink target",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ target = { kind = "local_file", identity = "" }, format = "csv", write_policy = { mode = "create" } }],
            }"#,
            expected_diagnostic: "non-empty string",
        },
        StrictNegativeFixture {
            family: "unsupported sink format",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ target = { kind = "local_file", identity = "output.csv" }, format = "sqlite", write_policy = { mode = "create" } }],
            }"#,
            expected_diagnostic: "expected one of",
        },
        StrictNegativeFixture {
            family: "missing sink write policy",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ target = { kind = "local_file", identity = "output.csv" }, format = "csv" }],
            }"#,
            expected_diagnostic: "write_policy",
        },
        StrictNegativeFixture {
            family: "invalid sink bounds",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" }, bounds = { max_rows = 0 } }],
            }"#,
            expected_diagnostic: "positive integer",
        },
        StrictNegativeFixture {
            family: "malformed accepted schema",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" }, accepted_schema = { columns = [{ name = "" }] } }],
            }"#,
            expected_diagnostic: "non-empty string",
        },
        StrictNegativeFixture {
            family: "sink node reference outside graph",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ id = "sink-a", node_id = "missing", target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" } }],
            }"#,
            expected_diagnostic: "node_id references missing pipeline node",
        },
        StrictNegativeFixture {
            family: "sink role metadata missing authority",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ id = "sink-a", node_id = "node-a", target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" }, role_metadata = { role = "sink", provider = "plugin:local-file", output_policy = "consumes_rows", accepted_schema = { columns = [{ name = "name" }] } } }],
            }"#,
            expected_diagnostic: "authority",
        },
        StrictNegativeFixture {
            family: "sink role metadata wrong role",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ id = "sink-a", node_id = "node-a", target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" }, role_metadata = { role = "transform", provider = "plugin:local-file", authority = "declared", output_policy = "consumes_rows", accepted_schema = { columns = [{ name = "name" }] } } }],
            }"#,
            expected_diagnostic: "role 'sink'",
        },
        StrictNegativeFixture {
            family: "sink role metadata missing accepted schema",
            source: r#"{
              version = "0.1.0",
              pipeline = [{ id = "node-a", name = "A" }],
              sinks = [{ id = "sink-a", node_id = "node-a", target = { kind = "local_file", identity = "output.csv" }, format = "csv", write_policy = { mode = "create" }, role_metadata = { role = "sink", provider = "plugin:local-file", authority = "declared", output_policy = "consumes_rows" } }],
            }"#,
            expected_diagnostic: "accepted_schema columns",
        },
    ];

    for fixture in fixtures {
        assert_contract_error_mentions(
            strict_pipeline_error(fixture.source, fixture.family),
            fixture.expected_diagnostic,
        );
    }
}
