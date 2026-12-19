#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const SELECTED_ROW_INDEX: usize = 7;
const SELECTED_COLUMN_INDEX: usize = 3;
const HIGHLIGHTED_ROW_INDEX: usize = 2;
const DEFAULT_TRANSFORMATION_INDEX: u32 = 0;
const DEFAULT_TRANSFORMATION_TYPE: &str = "UpperCase";
const UI_SELECTED_NODE_ID: &str = "ui-selected-node";
const CACHE_INPUT_HASH: u64 = 101;
const CACHE_OUTPUT_HASH: u64 = 202;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct BaseTransformationInput<'a> {
    column_name: &'a str,
    description: &'a str,
}

fn base_transformation(
    input: BaseTransformationInput<'_>,
) -> seaglass_types::pipeline::transformation::Transformation {
    debug_assert!(
        !input.column_name.is_empty(),
        "column name should not be empty"
    );
    debug_assert!(
        !input.description.is_empty(),
        "description should not be empty"
    );

    let mut transformation = seaglass_types::pipeline::transformation::Transformation::new(
        DEFAULT_TRANSFORMATION_TYPE,
        input.column_name,
        input.description,
    )
    .with_output_mode(seaglass_types::pipeline::transformation::OutputMode::Replace)
    .with_index(DEFAULT_TRANSFORMATION_INDEX);
    transformation.enabled = false;
    transformation
}

// --- Pipeline serde round-trip ---

#[test]
fn pipeline_serde_round_trip() -> TestResult {
    let pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    let json = serde_json::to_string(&pipeline)?;
    let deserialized: seaglass_types::pipeline::pipeline::Pipeline = serde_json::from_str(&json)?;
    assert_eq!(pipeline.version, deserialized.version);
    assert_eq!(pipeline.pipeline.len(), deserialized.pipeline.len());
    assert_eq!(
        pipeline.metadata.created_at,
        deserialized.metadata.created_at
    );
    assert!(deserialized.pipeline.is_empty());
    Ok(())
}

#[test]
fn pipeline_with_nodes_round_trip() -> TestResult {
    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    let node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("node-1").expect("valid fixture ID"), "Test Node");
    pipeline.pipeline.push(node);

    let json = serde_json::to_string(&pipeline)?;
    let deserialized: seaglass_types::pipeline::pipeline::Pipeline = serde_json::from_str(&json)?;
    assert_eq!(deserialized.pipeline.len(), 1);
    assert_eq!(deserialized.pipeline[0].id, "node-1");
    assert_eq!(deserialized.pipeline[0].name, "Test Node");
    assert_eq!(deserialized.pipeline[0].transformation_count(), 0);
    Ok(())
}

#[test]
fn pipeline_durable_spec_round_trip_preserves_wrapper_json() -> TestResult {
    const CREATED_AT: &str = "2026-04-21T00:00:00Z";
    const NODE_X: f32 = 12.0;
    const NODE_Y: f32 = 24.0;

    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    pipeline.metadata.created_at = CREATED_AT.into();
    pipeline.execution.parallel = true;
    pipeline.validation.stop_on_error = true;

    let mut node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("node-1").expect("valid fixture ID"), "Test Node");
    node.position = Some(seaglass_types::pipeline::position::Position::new(
        NODE_X, NODE_Y,
    ));
    node.add_transformation(base_transformation(BaseTransformationInput {
        column_name: "price",
        description: "round price",
    }));
    node.mark_clean();
    pipeline.pipeline.push(node);

    debug_assert!(
        !pipeline.pipeline.is_empty(),
        "fixture should contain one node"
    );
    let original_json = serde_json::to_value(&pipeline)?;
    let durable_spec = pipeline.durable_spec();
    let restored = seaglass_types::pipeline::pipeline::Pipeline::from_durable_spec(&durable_spec)?;
    let restored_json = serde_json::to_value(&restored)?;

    assert_eq!(restored_json, original_json);
    Ok(())
}

#[test]
fn pipeline_apply_durable_spec_preserves_runtime_only_shell_state() -> TestResult {
    const POSITION_X: f32 = 5.0;
    const POSITION_Y: f32 = 6.0;

    let mut live_pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    live_pipeline.selected_node_id = Some("selected-node".into());
    live_pipeline.file_loaded = true;
    live_pipeline.selected_row = Some(SELECTED_ROW_INDEX);
    live_pipeline.selected_col = Some(SELECTED_COLUMN_INDEX);
    let highlighted_rows = vec![(HIGHLIGHTED_ROW_INDEX, Some("red".into()))];
    live_pipeline.highlighted_rows = highlighted_rows.clone();

    let mut durable_source = seaglass_types::pipeline::pipeline::Pipeline::new();
    let mut source_node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("node-2").expect("valid fixture ID"), "From Kernel");
    source_node.position = Some(seaglass_types::pipeline::position::Position::new(
        POSITION_X, POSITION_Y,
    ));
    durable_source.pipeline.push(source_node);
    let durable_spec = durable_source.durable_spec();

    live_pipeline.apply_durable_spec(&durable_spec)?;

    assert_eq!(
        live_pipeline.selected_node_id.as_deref(),
        Some("selected-node")
    );
    assert!(live_pipeline.file_loaded);
    assert_eq!(live_pipeline.selected_row, Some(SELECTED_ROW_INDEX));
    assert_eq!(live_pipeline.selected_col, Some(SELECTED_COLUMN_INDEX));
    assert_eq!(live_pipeline.highlighted_rows, highlighted_rows);

    let json = serde_json::to_value(&live_pipeline)?;
    assert!(json.get("selected_node_id").is_none());
    assert_eq!(json["pipeline"][0]["id"], "node-2");
    assert_eq!(json["pipeline"][0]["position"]["x"], POSITION_X);
    assert_eq!(json["pipeline"][0]["position"]["y"], POSITION_Y);
    Ok(())
}

#[test]
fn invalid_durable_version_does_not_change_live_pipeline() -> TestResult {
    use seaglass_types::parsed::ParseError;
    use seaglass_types::pipeline::Pipeline;

    let mut live = Pipeline::new();
    live.metadata.name = "unchanged".into();
    live.add_node(Some("original node".into()), None).expect("valid generated node");
    let before = live.durable_spec();
    let mut imported = before.clone();
    imported.metadata.name = "untrusted".into();

    imported.version = "broken".into();
    let error = live.apply_durable_spec(&imported).expect_err("invalid version");
    assert_eq!(error, ParseError::InvalidFormat { field: "version", value: "broken".into() });
    assert_eq!(live.durable_spec(), before, "failed apply mutated the live pipeline");
    assert_eq!(Pipeline::from_durable_spec(&imported).unwrap_err(), error);
    Ok(())
}

#[test]
fn invalid_durable_version_does_not_expose_inline_credentials() {
    use seaglass_types::parsed::ParseError;
    use seaglass_types::pipeline::Pipeline;

    let mut spec = Pipeline::new().durable_spec();
    spec.version = "bEaReR violet-anvil".into();
    let error = Pipeline::validate_durable_spec(&spec).expect_err("invalid version");
    assert!(
        matches!(&error, ParseError::InvalidFormat { field: "version", .. }),
        "expected the invalid field to remain identifiable"
    );
    assert!(
        !format!("{error:?} {error}").contains("violet-anvil"),
        "invalid version exposed inline authority"
    );
}

#[test]
fn pipeline_ui_state_projection_round_trips_selection_without_durable_fields() -> TestResult {
    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    pipeline.selected_node_id = Some(UI_SELECTED_NODE_ID.to_string());

    let ui_state = pipeline.ui_state();
    let mut restored = seaglass_types::pipeline::pipeline::Pipeline::new();
    restored.apply_ui_state(&ui_state);

    assert_eq!(ui_state.selected_node_id(), Some(UI_SELECTED_NODE_ID));
    assert_eq!(
        restored.selected_node_id.as_deref(),
        Some(UI_SELECTED_NODE_ID)
    );
    let durable_json = serde_json::to_value(restored.durable_spec())?;
    assert!(durable_json.get("selected_node_id").is_none());
    Ok(())
}

#[test]
fn pipeline_ui_state_projection_missing_selection_fails_closed() {
    let pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    let ui_state = pipeline.ui_state();

    let error = ui_state
        .require_selected_node_id()
        .expect_err("empty compatibility selection should remain explicit");

    assert_eq!(error.to_string(), "pipeline UI state has no selected node");
}

#[test]
fn pipeline_durable_spec_excludes_runtime_only_shell_state() -> TestResult {
    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::new();
    pipeline.selected_node_id = Some("runtime-selected".into());
    pipeline.file_loaded = true;
    pipeline.selected_row = Some(SELECTED_ROW_INDEX);
    pipeline.selected_col = Some(SELECTED_COLUMN_INDEX);
    pipeline.highlighted_rows = vec![(HIGHLIGHTED_ROW_INDEX, Some("red".into()))];
    pipeline
        .pipeline
        .push(seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("node-3").expect("valid fixture ID"), "Durable Node"));

    let durable_json = serde_json::to_value(pipeline.durable_spec())?;

    assert_eq!(durable_json["pipeline"][0]["id"], "node-3");
    assert!(durable_json.get("selected_node_id").is_none());
    assert!(durable_json.get("original_df").is_none());
    assert!(durable_json.get("file_loaded").is_none());
    assert!(durable_json.get("selected_row").is_none());
    assert!(durable_json.get("selected_col").is_none());
    assert!(durable_json.get("highlighted_rows").is_none());
    Ok(())
}

#[test]
fn unsupported_binary_offset_frames_do_not_compare_equal() -> TestResult {
    use polars::prelude::{IntoColumn, IntoSeries, NamedFrom, Series};
    use seaglass_types::pipeline::node_comparison::{
        ComparisonLevel, compare_nodes, try_hash_dataframe,
    };
    use seaglass_types::shared_df::IntoSharedDataFrame;

    let mut first = seaglass_types::pipeline::node::Node::new(
        seaglass_types::pipeline::NodeId::try_from("comparison-node")?,
        "Comparison node",
    );
    let mut second = first.clone();
    let a = Series::new("payload".into(), &["first"]).row_encode_unordered()?.into_series();
    let b = Series::new("payload".into(), &["second"]).row_encode_unordered()?.into_series();
    let first_frame = polars::prelude::DataFrame::new(1, vec![a.into_column()])?;
    let second_frame = polars::prelude::DataFrame::new(1, vec![b.into_column()])?;
    assert!(try_hash_dataframe(&first_frame).is_err());
    assert!(try_hash_dataframe(&second_frame).is_err());
    first.input_df = Some(first_frame.into_shared());
    second.input_df = Some(second_frame.into_shared());
    first.output_df = first.input_df.clone();
    second.output_df = second.input_df.clone();
    assert!(first.input_data_hash().is_none());
    assert!(first.output_data_hash().is_none());

    let absent = seaglass_types::pipeline::node::Node::new(
        seaglass_types::pipeline::NodeId::try_from("absent-node")?,
        "Absent node",
    );
    assert!(!first.has_same_input_data(&absent));
    assert!(!first.has_same_output_data(&absent));
    assert!(!first.has_same_input_data(&second));
    assert!(!first.has_same_output_data(&second));
    let result = compare_nodes(&first, &second, ComparisonLevel::Data);
    assert!(
        !result.are_equal,
        "distinct unsupported input/output must not compare equal"
    );
    assert!(result.differences.iter().any(|d| d.contains("Input data")));
    assert!(result.differences.iter().any(|d| d.contains("Output data")));
    let mut history = seaglass_types::pipeline::node_comparison::NodeDataHistory::new(
        "comparison-node".to_string(),
    );
    history.capture_snapshot_at(&first, std::time::SystemTime::UNIX_EPOCH);
    history.capture_snapshot_at(&second, std::time::SystemTime::UNIX_EPOCH);
    assert_eq!(history.versions[0].data_hash, None);
    assert_eq!(history.versions[1].data_hash, None);
    assert_eq!(history.unique_versions().len(), 2);
    assert!(history.find_matching_version(0).is_none());
    Ok(())
}

#[test]
fn supported_data_comparison_distinguishes_missing_equal_and_changed() -> TestResult {
    use seaglass_types::pipeline::node_comparison::{
        ComparisonLevel, NodeDataHistory, compare_nodes,
    };
    use seaglass_types::shared_df::IntoSharedDataFrame;

    let mut first = seaglass_types::pipeline::node::Node::new(
        seaglass_types::pipeline::NodeId::try_from("comparison-node")?,
        "Comparison node",
    );
    let mut second = first.clone();
    assert!(first.has_same_input_data(&second));
    assert!(first.has_same_output_data(&second));

    first.input_df = Some(polars::df!("value" => [1i64])?.into_shared());
    assert!(!first.has_same_input_data(&second));
    second.input_df = first.input_df.clone();
    assert!(first.has_same_input_data(&second));
    assert!(compare_nodes(&first, &second, ComparisonLevel::Data).are_equal);

    second.input_df = Some(polars::df!("value" => [2i64])?.into_shared());
    assert!(!first.has_same_input_data(&second));
    assert!(!compare_nodes(&first, &second, ComparisonLevel::Data).are_equal);

    first.output_df = first.input_df.clone();
    second.output_df = first.output_df.clone();
    assert!(first.has_same_output_data(&second));
    second.output_df = second.input_df.clone();
    assert!(!first.has_same_output_data(&second));

    let mut history = NodeDataHistory::new("comparison-node".into());
    history.capture_snapshot_at(&first, std::time::SystemTime::UNIX_EPOCH);
    let hash = first.input_data_hash().expect("supported frame digest");
    assert_eq!(history.versions[0].data_hash, Some(hash));
    assert!(history.find_matching_version(hash).is_some());
    history.capture_snapshot_at(&first, std::time::SystemTime::UNIX_EPOCH);
    history.capture_snapshot_at(&second, std::time::SystemTime::UNIX_EPOCH);
    assert_eq!(history.unique_versions().len(), 2);
    Ok(())
}

#[path = "pipelinetypes/cases.rs"]
mod cases;
