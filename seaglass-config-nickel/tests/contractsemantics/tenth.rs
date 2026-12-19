#[test]
fn strict_pipeline_contract_errors_withhold_endpoint_credentials() {
    let directory = tempfile::tempdir().must("isolated authored pipeline directory");
    let path = directory.path().join("pipeline.ncl");

    let malformed_source = r#"{
      version = 2,
      io = { source_endpoint = {
        provider = "plugin:warehouse", endpoint = "incoming",
        params = { api_token = "violet-anvil" },
      } },
      pipeline = [],
    }"#;
    let malformed_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(malformed_source)
            .must_err("a contract error must not disclose credentials in unrelated fields");
    assert!(
        !malformed_error.to_string().contains("violet-anvil"),
        "{malformed_error}"
    );

    std::fs::write(&path, malformed_source).must("rewrite authored pipeline");
    let malformed_file_error = seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths::<
        serde_json::Value,
    >(&path, &[])
    .must_err("file contract errors must not disclose endpoint credentials");
    assert!(
        !malformed_file_error.to_string().contains("violet-anvil"),
        "{malformed_file_error}"
    );

    let malformed_bearer = r#"{ version = 2, io = { source_endpoint = { provider = "plugin:warehouse", endpoint = "incoming", params = { tag = "bEaReR violet-anvil" } } }, pipeline = [] }"#;
    let malformed_cookie =
        malformed_bearer.replace("bEaReR violet-anvil", "cOoKiE: session=violet-anvil");
    for source in [malformed_bearer, malformed_cookie.as_str()] {
        let error =
            seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
                .must_err("contract failures cannot echo auth material under a neutral key");
        assert!(!error.to_string().contains("violet-anvil"), "{error}");
        std::fs::write(&path, source).must("rewrite authored pipeline");
        let file_error = seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths::<
            serde_json::Value,
        >(&path, &[])
        .must_err("file contract failures cannot echo auth material");
        assert!(
            !file_error.to_string().contains("violet-anvil"),
            "{file_error}"
        );
    }

    let invalid_provider = r#"{ version = "0.1.0", io = { source_endpoint = { provider = "", endpoint = "incoming", params = { "X-API-Key" = "violet-anvil" } } }, pipeline = [] }"#;
    let encoded_query = invalid_provider.replace(
        "\"X-API-Key\" = \"violet-anvil\"",
        "dsn_ref = \"https://host/path?pa%73sword=violet-anvil\"",
    );
    for source in [invalid_provider, encoded_query.as_str()] {
        let error =
            seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
                .must_err("provider contract failure must not echo credentials");
        assert!(!error.to_string().contains("violet-anvil"), "{error}");
    }
}

#[test]
fn strict_pipeline_rejects_unmarked_inline_values_under_sensitive_ref_keys() {
    let source = r#"{ version = "0.1.0", io = { source_endpoint = { provider = "plugin:warehouse", endpoint = "incoming", params = { dsn_ref = "violet-anvil" } } }, pipeline = [] }"#;
    let text_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
            .must_err("a raw string in a credential reference must be rejected");
    assert!(text_error.to_string().contains("io.source_endpoint"));
    assert!(!text_error.to_string().contains("violet-anvil"));

    let directory = tempfile::tempdir().must("isolated authored pipeline");
    let path = directory.path().join("pipeline.ncl");
    std::fs::write(&path, source).must("write authored pipeline");
    let file_error =
        seaglass_config_nickel::evaluate_pipeline_strict_file::<serde_json::Value>(&path)
            .must_err("a raw string in a file credential reference must be rejected");
    assert!(file_error.to_string().contains("io.source_endpoint"));
    assert!(!file_error.to_string().contains("violet-anvil"));

    let safe = source.replace("violet-anvil", "cred://warehouse/source");
    seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(&safe)
        .must("opaque host reference remains valid");

    let malformed = source.replace("version = \"0.1.0\"", "version = 2");
    let malformed_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(&malformed)
            .must_err("contract failure must not quote an inline credential under a ref key");
    assert!(
        !malformed_error.to_string().contains("violet-anvil"),
        "{malformed_error}"
    );
    std::fs::write(&path, &malformed).must("write malformed pipeline");
    let malformed_file_error =
        seaglass_config_nickel::evaluate_pipeline_strict_file::<serde_json::Value>(&path)
            .must_err("file contract failure must not quote an inline credential under a ref key");
    assert!(
        !malformed_file_error.to_string().contains("violet-anvil"),
        "{malformed_file_error}"
    );
}

#[test]
fn strict_pipeline_rejects_invalid_role_and_column_selector_shapes() {
    for role in ["source", "Reader", ""] {
        let source = format!(
            r#"{{ version = "0.1.0", pipeline = [{{ id = "node", name = "Node", role = "{role}" }}] }}"#
        );
        let error = strict_pipeline_error(&source, "invalid role");
        assert!(
            error.to_string().contains("expected one of: Source"),
            "{error}"
        );
    }
    let invalid_selectors = [
        r#"json_column_paths = { column = 2 }"#,
        r#"xml_column_paths = ["name/text()"]"#,
    ];
    for invalid_selector in invalid_selectors {
        let source = format!(
            r#"{{ version = "0.1.0", io = {{ {invalid_selector} }}, pipeline = [{{ id = "node", name = "Node" }}] }}"#
        );
        let error = strict_pipeline_error(&source, "invalid column selectors");
        assert!(
            error.to_string().contains("string column selector"),
            "{error}"
        );
    }
}

#[test]
fn standalone_io_contract_accepts_requests_and_selectors_without_changing_legacy_fields() {
    let source = r#"{
      input_files = ["legacy.csv"],
      source_endpoint = { provider = "local-file", endpoint = "read", params = { table = "data" } },
      json_row_pointer = "/rows",
      json_column_paths = { name = "/details/name" },
      xml_row_path = "/document/row",
      xml_column_paths = { name = "@name" },
    }"#;
    let checked = contract_accepts(
        source,
        seaglass_config_nickel::contracts::IO_CONFIG,
        "IoConfig",
    );
    assert_eq!(checked["input_files"][0], "legacy.csv");
    assert_eq!(checked["source_endpoint"]["params"]["table"], "data");
    assert_eq!(checked["json_column_paths"]["name"], "/details/name");
    assert_eq!(checked["xml_column_paths"]["name"], "@name");
}

#[test]
fn strict_pipeline_accepts_multi_endpoint_maps_and_provider_transform() {
    let valid_source = r#"
    let T = import "transforms.ncl" in
    {
      version = "0.1.0",
      io = {
        source_endpoint = { provider = "sample-source", endpoint = "read_primary" },
        source_endpoints = {
          ref_lookup = {
            provider = "sample-source",
            endpoint = "read_lookup",
            params = { limit = 50, strict = true, entity = "cost_centers" },
          },
        },
        sink_endpoints = {
          stage_main = {
            provider = "sample-sink",
            endpoint = "write_stage",
            params = { dry_run = true, batch_size = 200 },
          },
        },
      },
      pipeline = [{
        id = "validate",
        name = "Validate",
        transformations = [
          T.provider_transform "sample-validator" "validate_rows" {
            as_of = "2026-01-15",
            strict = true,
            max_errors = 25,
          },
        ],
      }],
    }
    "#;
    let evaluated: serde_json::Value =
        seaglass_config_nickel::evaluate_pipeline_strict_str(valid_source)
            .must("multi-endpoint pipeline with ProviderTransform must evaluate cleanly");
    assert_eq!(
        evaluated["io"]["source_endpoints"]["ref_lookup"]["params"]["limit"],
        50
    );
    assert_eq!(
        evaluated["io"]["sink_endpoints"]["stage_main"]["params"]["dry_run"],
        true
    );
    let step = &evaluated["pipeline"][0]["transformations"][0];
    assert_eq!(step["type"], "ProviderTransform");
    assert_eq!(step["params"]["provider"], "sample-validator");
    assert_eq!(step["params"]["endpoint"], "validate_rows");
    assert_eq!(step["params"]["strict"], "true");
    assert_eq!(step["params"]["max_errors"], "25");

    let pipeline: seaglass_types::pipeline::Pipeline =
        serde_json::from_value(evaluated).must("evaluated pipeline must decode into Pipeline");
    assert_eq!(pipeline.io.source_endpoints().len(), 1);
    assert_eq!(pipeline.io.sink_endpoints().len(), 1);
    let params = pipeline.pipeline[0].transformations[0]
        .params
        .as_ref()
        .must("ProviderTransform must carry params");
    let transform = seaglass_kernel::pipeline::ProviderTransformSpec::from_param_pairs(
        params
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    )
    .must("ProviderTransform must parse cleanly");
    assert_eq!(transform.provider(), "sample-validator");
    assert_eq!(transform.endpoint(), "validate_rows");
    assert_eq!(transform.params()["max_errors"], "25");
}

#[test]
fn strict_pipeline_rejects_invalid_multi_endpoint_and_provider_transform() {
    for bad_source in [
        r#"{ version = "0.1.0", io = { source_endpoints = { lookup = { provider = "p", endpoint = "e", params = { password = "secret" } } } }, pipeline = [{ id = "n", name = "N" }] }"#,
        r#"{ version = "0.1.0", io = { sink_endpoints = { out = { provider = "p", endpoint = "e", params = { api_token = "tok" } } } }, pipeline = [{ id = "n", name = "N" }] }"#,
        r#"{ version = "0.1.0", pipeline = [{ id = "n", name = "N", transformations = [{ "type" = "ProviderTransform", column = "_row", params = { provider = "p", endpoint = "e", api_token = "tok" } }] }] }"#,
        r#"{ version = "0.1.0", pipeline = [{ id = "n", name = "N", transformations = [{ "type" = "ProviderTransform", column = "_row", params = { provider = "p" } }] }] }"#,
        r#"{ version = "0.1.0", pipeline = [{ id = "n", name = "N", transformations = [{ "type" = "ProviderTransform", column = "_row", params = { provider = "p", endpoint = "e", ratio = 1.5 } }] }] }"#,
    ] {
        assert!(
            seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(bad_source)
                .is_err(),
            "expected invalid multi-endpoint / ProviderTransform pipeline to be rejected: {bad_source}"
        );
    }
}
