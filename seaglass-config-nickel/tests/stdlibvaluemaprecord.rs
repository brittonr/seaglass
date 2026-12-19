#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

include!("support/mod.rs");

fn strict_mapping_with(
    mapping: &str,
) -> Result<serde_json::Value, seaglass_config_nickel::NickelError> {
    let source = format!(
        "let M = import \"mappings.ncl\" in {{ metadata = {{ name = \"ValueMap\", version = \"1.0\" }}, source = {{ format = \"csv\" }}, target = {{ format = \"csv\" }}, mappings = [{mapping}] }}"
    );
    seaglass_config_nickel::evaluate_mapping_strict_str(&source)
}

fn value_map_document(params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "metadata": {"name": "ValueMap", "version": "1.0"},
        "source": {"format": "csv"},
        "target": {"format": "csv"},
        "mappings": [{
            "source_field": "status",
            "target_field": "destination",
            "transformation_type": "ValueMap",
            "params": params,
        }],
    })
}

#[test]
fn record_value_map_encodes_escaped_strings_and_unknown_default() {
    let document = strict_mapping_with(
        r#"M.value_map "Status" "is_active" {
            Active = "true",
            "quo\"te\\中" = "v\"\\界",
        } "unknown""#,
    )
    .must("record-authored ValueMap must satisfy the strict MappingDocument contract");

    let params = &document["mappings"][0]["params"];
    let mappings_json = params["mappings"]
        .as_str()
        .must("strict ValueMap mapping parameter must be a JSON string");
    let lookup: std::collections::BTreeMap<String, String> =
        serde_json::from_str(mappings_json).must("record mappings must be valid JSON");
    assert_eq!(
        lookup.get("quo\"te\\中").map(String::as_str),
        Some("v\"\\界")
    );
    assert_eq!(lookup.get("Active").map(String::as_str), Some("true"));
    assert_eq!(params["default"], "unknown");
}

#[test]
fn record_value_map_rejects_non_string_values() {
    let error = strict_mapping_with(r#"M.value_map "Status" "is_active" { Active = 1 } "unknown""#)
        .must_err("record mapping values must be strings, not numbers");
    assert!(matches!(
        error,
        seaglass_config_nickel::NickelError::ContractViolation { .. }
            | seaglass_config_nickel::NickelError::Evaluation { .. }
    ));
}

#[test]
fn mapping_encoder_round_trips_typed_values() {
    let typed = value_map_document(serde_json::json!({
        "mappings": r#"{"quo\"te\\中":"v\"\\界","%{missing}":"literal%{text}"}"#,
        "default": "unknown",
    }));
    let nickel = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&typed)
        .must("valid string mappings should encode");
    let evaluated: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(&nickel)
        .must("typed generated Nickel should satisfy the strict mapping contract");
    assert_eq!(evaluated["mappings"][0]["target_field"], "destination");
    assert_eq!(evaluated["mappings"][0]["params"]["default"], "unknown");
    let mappings = evaluated["mappings"][0]["params"]["mappings"]
        .as_str()
        .must("mappings must remain a JSON string");
    let lookup: std::collections::BTreeMap<String, String> =
        serde_json::from_str(mappings).must("generated record must serialize to JSON");
    assert_eq!(lookup["quo\"te\\中"], "v\"\\界");
    assert_eq!(lookup["%{missing}"], "literal%{text}");

    for params in [
        serde_json::json!({"mappings": r#"{"one":1,"flag":true}"#, "default": "unknown"}),
        serde_json::json!({"mappings": "{broken%{missing}", "default": "unknown"}),
        serde_json::json!({"mappings": r#"{"one":"mapped"}"#}),
    ] {
        let original = value_map_document(params);
        let emitted = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&original)
            .must("unsupported typed mappings should use the exact raw record");
        let restored: serde_json::Value =
            seaglass_config_nickel::evaluate_mapping_strict_str(&emitted)
                .must("raw ValueMap must still satisfy strict mapping contract");
        assert_eq!(restored["mappings"][0], original["mappings"][0]);
    }
}

#[test]
fn mapping_encoder_preserves_unsupported_wire_fields() {
    let missing = value_map_document(serde_json::json!({"default": "unknown"}));
    let emitted = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&missing)
        .must("missing mappings must not be replaced by an invented JSON object");
    let raw: serde_json::Value = seaglass_config_nickel::evaluate_str(&emitted)
        .must("raw Nickel should preserve missing mappings");
    assert_eq!(raw["mappings"][0], missing["mappings"][0]);
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&emitted).is_err(),
        "strict MappingDocument must reject a ValueMap without mappings"
    );

    let extra = value_map_document(serde_json::json!({
        "mappings": "{}", "default": "unknown", "custom key": "opaque",
    }));
    let emitted = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&extra)
        .must("unsupported extra parameter must not be silently dropped");
    let raw: serde_json::Value = seaglass_config_nickel::evaluate_str(&emitted)
        .must("raw Nickel should retain unsupported params");
    assert_eq!(raw["mappings"][0], extra["mappings"][0]);
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&emitted).is_err(),
        "strict mapping rejects unsupported parameters"
    );
}

#[test]
fn mapping_encoder_round_trips_nullable_nested_values() {
    for params in [
        serde_json::json!({"mappings": "{}", "default": null}),
        serde_json::json!({"mappings": "{}", "default": "unknown", "extra": {"x": null}}),
        serde_json::json!({"mappings": "{}", "default": "unknown", "extra": ["ok", null]}),
    ] {
        let original = serde_json::json!({
            "mappings": [{
                "source_field": "name",
                "target_field": "lower_name",
                "transformation_type": "LowerCase",
            }, {
                "source_field": "status",
                "target_field": "mapped",
                "transformation_type": "ValueMap",
                "params": params,
            }],
        });
        let nickel = seaglass_config_nickel::mapping_to_nickel_with_stdlib(&original)
            .must("serialize nullable mapping without dropping authored fields");
        let restored: serde_json::Value =
            seaglass_config_nickel::evaluate_str(&nickel).must("evaluate nullable mapping");
        assert_eq!(
            restored, original,
            "nullable mapping changed on round-trip:\n{nickel}"
        );
    }
}
