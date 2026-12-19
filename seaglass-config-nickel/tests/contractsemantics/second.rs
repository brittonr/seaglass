#[test]
fn strict_pipeline_mode_accepts_valid_sparse_ordering() {
    let value: serde_json::Value =
        seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(VALID_STRICT_PIPELINE)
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
    let value: serde_json::Value =
        seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(&source)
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
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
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
fn strict_pipeline_rejects_unmodeled_sink_intent() {
    let error = strict_pipeline_error(
        r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A" }],
            sinks = [{ target = { kind = "memory", identity = "preview" },
                format = "json", write_policy = { mode = "dry_run" } }] }"#,
        "typed pipeline cannot represent sinks",
    );
    assert_contract_error_mentions(error, "sinks: not supported");
}

#[test]
fn strict_pipeline_accepts_all_serde_node_role_variants() {
    for role in ["Source", "Transform", "Sink", "Compatibility", "Unknown"] {
        let source = format!(
            r#"{{ version = "0.1.0", pipeline = [{{ id = "node", name = "Node", role = "{role}" }}] }}"#
        );
        let pipeline: seaglass_types::pipeline::Pipeline =
            seaglass_config_nickel::evaluate_pipeline_strict_str(&source)
                .must("Rust must deserialize every accepted role");
        assert_eq!(
            serde_json::to_value(pipeline.pipeline[0].role).must("serialize role"),
            serde_json::json!(role)
        );
    }
}

#[test]
fn strict_pipeline_rejects_malformed_or_authority_bearing_endpoint_requests() {
    let invalid = [
        (r#"{ provider = "local-file" }"#, "endpoint"),
        (
            r#"{ provider = "", endpoint = "read" }"#,
            "symbolic provider name",
        ),
        (
            r#"{ provider = "https://external.example", endpoint = "read" }"#,
            "symbolic provider name",
        ),
        (
            r#"{ provider = "local-file", endpoint = "read", params = { ratio = 1.5 } }"#,
            "scalar (string, integer, or boolean) endpoint parameter",
        ),
        (
            r#"{ provider = "local-file", endpoint = "read", params = { items = ["a", "b"] } }"#,
            "scalar (string, integer, or boolean) endpoint parameter",
        ),
        (
            r#"{ provider = "local-file", endpoint = "read", params = { nested = { a = 1 } } }"#,
            "scalar (string, integer, or boolean) endpoint parameter",
        ),
        (
            r#"{ provider = "local-file", endpoint = "read", capabilities = ["network"] }"#,
            "allows only provider, endpoint, and params",
        ),
    ];
    for (request, diagnostic) in invalid {
        let source = format!(
            r#"{{ version = "0.1.0", io = {{ source_endpoint = {request} }}, pipeline = [{{ id = "node", name = "Node" }}] }}"#
        );
        let error = strict_pipeline_error(&source, "invalid endpoint request");
        assert!(
            error.to_string().contains(diagnostic),
            "expected {diagnostic:?} in {error}"
        );
    }
    assert_eq!(invalid.len(), 7);
}

#[test]
fn strict_pipeline_accepts_typed_scalar_endpoint_params() {
    let typed_scalars = r#"{
      version = "0.1.0",
      io = {
        source_endpoint = {
          provider = "mock-source",
          endpoint = "read_rows",
          params = {
            entity = "records",
            limit = 25,
            offset = 0,
            delta = -5,
            include_inactive = false,
            strict = true,
          },
        },
      },
      pipeline = [{ id = "node", name = "Node" }],
    }"#;
    let evaluated: serde_json::Value =
        seaglass_config_nickel::evaluate_pipeline_strict_str(typed_scalars)
            .must("typed scalar endpoint parameters (string, integer, boolean) must be accepted");
    assert_eq!(
        evaluated["io"]["source_endpoint"]["params"]["entity"],
        "records"
    );
    assert_eq!(evaluated["io"]["source_endpoint"]["params"]["limit"], 25);
    assert_eq!(evaluated["io"]["source_endpoint"]["params"]["offset"], 0);
    assert_eq!(evaluated["io"]["source_endpoint"]["params"]["delta"], -5);
    assert_eq!(
        evaluated["io"]["source_endpoint"]["params"]["include_inactive"],
        false
    );
    assert_eq!(evaluated["io"]["source_endpoint"]["params"]["strict"], true);
}

#[test]
fn strict_pipeline_rejects_embedded_endpoint_credentials_in_text_and_file() {
    let source = r#"{
      version = "0.1.0",
      io = { source_endpoint = {
        provider = "plugin:warehouse",
        endpoint = "incoming",
        params = { dsn_ref = "postgres://user:password@host/db" },
      } },
      pipeline = [],
    }"#;

    let text_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
            .must_err("strict text evaluation must reject an inline credential");
    assert!(
        text_error.to_string().contains("io.source_endpoint"),
        "{text_error}"
    );
    assert!(
        !text_error.to_string().contains("user:password"),
        "{text_error}"
    );

    let directory = tempfile::tempdir().must("isolated authored pipeline directory");
    let path = directory.path().join("pipeline.ncl");
    std::fs::write(&path, source).must("write authored pipeline");
    let file_error = seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths::<
        serde_json::Value,
    >(&path, &[])
    .must_err("strict file evaluation must reject an inline credential");
    assert!(
        file_error.to_string().contains("io.source_endpoint"),
        "{file_error}"
    );
    assert!(
        !file_error.to_string().contains("user:password"),
        "{file_error}"
    );

    let safe_source = source.replace(
        "postgres://user:password@host/db",
        "cred://warehouse/source",
    );
    let safe: serde_json::Value =
        seaglass_config_nickel::evaluate_pipeline_strict_str(&safe_source)
            .must("opaque host-owned references remain valid");
    assert_eq!(
        safe["io"]["source_endpoint"]["params"]["dsn_ref"],
        "cred://warehouse/source"
    );
}

#[test]
fn strict_pipeline_rejects_sink_and_identity_endpoint_credentials() {
    let sink_source = r#"{
      version = "0.1.0",
      io = { sink_endpoint = {
        provider = "plugin:warehouse",
        endpoint = "outgoing",
        params = { api_token = "synthetic-inline-token" },
      } },
      pipeline = [],
    }"#;
    let sink_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(sink_source)
            .must_err("a sensitive sink parameter must be rejected");
    assert!(
        sink_error.to_string().contains("io.sink_endpoint"),
        "{sink_error}"
    );
    assert!(
        !sink_error.to_string().contains("synthetic-inline-token"),
        "{sink_error}"
    );

    for (provider, endpoint) in [
        ("postgres://user:password@host/db", "incoming"),
        ("plugin:warehouse", "postgres://user:password@host/db"),
    ] {
        let source = format!(
            r#"{{ version = "0.1.0", io = {{ source_endpoint = {{ provider = "{provider}", endpoint = "{endpoint}" }} }}, pipeline = [] }}"#
        );
        let error =
            seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(&source)
                .must_err("endpoint identity cannot contain raw authority");
        assert!(!error.to_string().contains("user:password"), "{error}");
    }
}
