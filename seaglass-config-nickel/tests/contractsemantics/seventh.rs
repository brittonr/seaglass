#[test]
fn strict_pipeline_error_exposes_structured_mode_contract_summary() {
    let error = strict_pipeline_error(cyclic_pipeline_source(), "strict graph cycles should fail");
    let diagnostic = error.diagnostic();

    assert_eq!(
        diagnostic.category,
        seaglass_config_nickel::NickelErrorCategory::ContractViolation
    );
    assert_eq!(diagnostic.mode.as_deref(), Some("PipelineStrict"));
    assert_eq!(
        diagnostic.contract_family.as_deref(),
        Some("PipelineStrict")
    );
    assert_eq!(diagnostic.type_name.as_deref(), Some("PipelineStrict"));
    assert_eq!(
        diagnostic.source_label.as_deref(),
        Some("authored pipeline source")
    );
    assert_eq!(diagnostic.field_context.as_deref(), Some("pipeline graph"));
    assert!(diagnostic.safe_message.contains("cycle"));
}

#[test]
fn strict_graph_failures_omit_credential_bearing_node_ids_from_public_diagnostics() {
    let secret = "violet-anvil";
    let source = r#"{ version = "0.1.0", pipeline = [{ id = "cOoKiE: session=violet-anvil", name = "Invalid id" }] }"#;
    let text_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
            .must_err("unsafe node id should fail graph validation");

    let directory = tempfile::tempdir().must("isolated authored pipeline");
    let path = directory.path().join("pipeline.ncl");
    std::fs::write(&path, source).must("write authored pipeline");
    let file_error =
        seaglass_config_nickel::evaluate_pipeline_strict_file::<serde_json::Value>(&path)
            .must_err("unsafe node id should fail file graph validation");

    for error in [text_error, file_error] {
        let diagnostic = error.diagnostic();
        assert_eq!(
            diagnostic.category,
            seaglass_config_nickel::NickelErrorCategory::ContractViolation
        );
        assert!(!error.to_string().contains(secret), "{error}");
        assert!(!diagnostic.safe_message.contains(secret), "{diagnostic:?}");
    }
}

#[test]
fn strict_typed_projection_errors_do_not_echo_credential_bearing_values() {
    #[derive(Debug, serde::Deserialize)]
    #[expect(
        dead_code,
        reason = "projection deliberately fails before typed fields can be used"
    )]
    struct NumericMetadata {
        name: u64,
    }
    #[derive(Debug, serde::Deserialize)]
    #[expect(
        dead_code,
        reason = "projection deliberately fails before typed fields can be used"
    )]
    struct NumericPipeline {
        metadata: NumericMetadata,
    }

    let secret = "violet-anvil";
    let source =
        r#"{ version = "0.1.0", metadata = { name = "bEaReR violet-anvil" }, pipeline = [] }"#;
    let valid: serde_json::Value = seaglass_config_nickel::evaluate_pipeline_strict_str(source)
        .must("authored pipeline is structurally valid");
    assert_eq!(valid["metadata"]["name"], "bEaReR violet-anvil");
    let text_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<NumericPipeline>(source)
            .must_err("numeric projection must reject text name");

    let directory = tempfile::tempdir().must("isolated authored pipeline");
    let path = directory.path().join("pipeline.ncl");
    std::fs::write(&path, source).must("write authored pipeline");
    let file_error =
        seaglass_config_nickel::evaluate_pipeline_strict_file::<NumericPipeline>(&path)
            .must_err("numeric file projection must reject text name");

    for error in [text_error, file_error] {
        assert!(
            matches!(
                error,
                seaglass_config_nickel::NickelError::Deserialization(_)
            ),
            "{error:?}"
        );
        assert!(!error.to_string().contains(secret), "{error}");
        assert!(!error.diagnostic().safe_message.contains(secret));
    }
}

#[test]
fn strict_mapping_typed_projection_errors_do_not_echo_authored_values() {
    #[derive(Debug, serde::Deserialize)]
    #[expect(
        dead_code,
        reason = "projection deliberately fails before typed fields can be used"
    )]
    struct NumericMetadata {
        name: u64,
    }
    #[derive(Debug, serde::Deserialize)]
    #[expect(
        dead_code,
        reason = "projection deliberately fails before typed fields can be used"
    )]
    struct NumericDocument {
        metadata: NumericMetadata,
    }

    let secret = "violet-anvil";
    let source = r#"{
        metadata = { name = "violet-anvil", version = "0.1.0" },
        source = { format = "csv" },
        target = { format = "parquet" },
        mappings = [{ source_field = "name", target_field = "renamed", transformation_type = "RenameColumn", params = { new_name = "renamed" } }],
    }"#;
    let valid: serde_json::Value = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .must("authored mapping is structurally valid");
    assert_eq!(valid["metadata"]["name"], secret);
    let text_error = seaglass_config_nickel::evaluate_mapping_strict_str::<NumericDocument>(source)
        .must_err("numeric mapping projection must reject text name");

    let directory = tempfile::tempdir().must("isolated authored mapping");
    let path = directory.path().join("mapping.ncl");
    std::fs::write(&path, source).must("write authored mapping");
    let file_error = seaglass_config_nickel::evaluate_mapping_strict_file::<NumericDocument>(&path)
        .must_err("numeric mapping file projection must reject text name");

    for error in [text_error, file_error] {
        assert!(
            matches!(
                error,
                seaglass_config_nickel::NickelError::Deserialization(_)
            ),
            "{error:?}"
        );
        assert!(!error.to_string().contains(secret), "{error}");
        assert!(!error.diagnostic().safe_message.contains(secret));
    }
}

#[test]
fn strict_mapping_contract_errors_omit_credential_bearing_source_excerpts() {
    let secret = "violet-anvil";
    let source = r#"{ metadata = { name = "bEaReR violet-anvil", version = 2 }, source = { format = "csv" }, target = { format = "parquet" }, mappings = [{ source_field = "name", target_field = "renamed", transformation_type = "RenameColumn", params = { new_name = "renamed" } }] }"#;
    let text_error =
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(source)
            .must_err("invalid metadata version must fail mapping contract");

    let directory = tempfile::tempdir().must("isolated authored mapping");
    let path = directory.path().join("mapping.ncl");
    std::fs::write(&path, source).must("write authored mapping");
    let file_error =
        seaglass_config_nickel::evaluate_mapping_strict_file::<serde_json::Value>(&path)
            .must_err("invalid metadata version must fail mapping file contract");

    for error in [text_error, file_error] {
        let diagnostic = error.diagnostic();
        assert_eq!(
            diagnostic.category,
            seaglass_config_nickel::NickelErrorCategory::ContractViolation
        );
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!diagnostic.safe_message.contains(secret), "{diagnostic:?}");
    }
}

#[test]
fn strict_file_failures_omit_credential_bearing_path_labels() {
    let secret = "violet-anvil";
    let directory = tempfile::tempdir().must("isolated authored files");
    let pipeline_path = directory.path().join("bEaReR violet-anvil-pipeline.ncl");
    std::fs::write(&pipeline_path, r#"{ version = 2, pipeline = [] }"#)
        .must("write invalid pipeline");
    let mapping_path = directory.path().join("bEaReR violet-anvil-mapping.ncl");
    std::fs::write(&mapping_path, r#"{ metadata = { name = "bad", version = 2 }, source = { format = "csv" }, target = { format = "parquet" }, mappings = [{ source_field = "name", target_field = "renamed", transformation_type = "RenameColumn", params = { new_name = "renamed" } }] }"#)
        .must("write invalid mapping");

    for error in [
        seaglass_config_nickel::evaluate_pipeline_strict_file::<serde_json::Value>(&pipeline_path)
            .must_err("invalid pipeline version must fail"),
        seaglass_config_nickel::evaluate_mapping_strict_file::<serde_json::Value>(&mapping_path)
            .must_err("invalid mapping version must fail"),
    ] {
        let diagnostic = error.diagnostic();
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!diagnostic.safe_message.contains(secret), "{diagnostic:?}");
        assert!(!diagnostic
            .source_label
            .as_deref()
            .unwrap_or_default()
            .contains(secret));
    }

    let benign_path = directory.path().join("invalid-pipeline.ncl");
    std::fs::write(&benign_path, r#"{ version = 2, pipeline = [] }"#)
        .must("write ordinary invalid pipeline");
    let benign_error =
        seaglass_config_nickel::evaluate_pipeline_strict_file::<serde_json::Value>(&benign_path)
            .must_err("ordinary invalid pipeline must fail");
    let benign_label = benign_path.display().to_string();
    assert_eq!(
        benign_error.diagnostic().source_label.as_deref(),
        Some(benign_label.as_str())
    );
}

#[test]
fn generic_contract_failures_omit_credential_bearing_source_excerpts() {
    let secret = "violet-anvil";
    let source = r#"{ dsn_ref = "violet-anvil" }"#;
    let text_error =
        seaglass_config_nickel::evaluator::evaluate_with_contract::<serde_json::Value>(
            seaglass_config_nickel::evaluator::ContractSource {
                source,
                contract: seaglass_config_nickel::contracts::COMMON,
                type_name: "PositiveInteger",
            },
        )
        .must_err("record must fail positive-integer contract");
    let directory = tempfile::tempdir().must("isolated generic contract files");
    let path = directory.path().join("source.ncl");
    std::fs::write(&path, source).must("write invalid generic contract value");
    let file_error = seaglass_config_nickel::evaluator::evaluate_file_with_contract::<
        serde_json::Value,
    >(seaglass_config_nickel::evaluator::ContractFile {
        path: &path,
        contract: seaglass_config_nickel::contracts::COMMON,
        type_name: "PositiveInteger",
    })
    .must_err("record file must fail positive-integer contract");
    for error in [text_error, file_error] {
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!error.diagnostic().safe_message.contains(secret));
    }
}
