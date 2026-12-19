#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::backend::{polars, select_backend_for_pipeline, SelectedBackend};
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::logical::{
    BackendCapabilities, LogicalFeature, LogicalInput, LogicalOperation, LogicalPlan,
    LogicalPlanError,
};
use seaglass_pipeline::runtime::RuntimeBackend;
use seaglass_pipeline::{InputSource, Node, OutputMode, Pipeline, Transformation, Validation};
use seaglass_types::parsed::TransformationType;
use seaglass_types::validation::ValidationMode;

const NODE_ID: &str = "node_backend_seam";
const NODE_NAME: &str = "Backend Seam";
const NAME_COLUMN: &str = "name";
const FILTER_DESCRIPTION: &str = "Keep named rows";
const FILTER_PREDICATE: &str = "name != ''";
const SORT_DESCRIPTION: &str = "Sort names";
const VALIDATION_NAME: &str = "name_present";
const VALIDATION_DESCRIPTION: &str = "Name must be present";
const VALIDATION_ERROR: &str = "Name is required";
const LIMITED_BACKEND: &str = "limited";
const TRANSFORM_ORDER: u32 = 0;
const EXPECTED_OPERATION_COUNT: usize = 2;

const ALL_LOGICAL_FEATURES: &[LogicalFeature] = &[
    LogicalFeature::Expression,
    LogicalFeature::Filter,
    LogicalFeature::Aggregate,
    LogicalFeature::Join,
    LogicalFeature::Sort,
    LogicalFeature::Validation,
];

fn execution_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn semantic_pipeline() -> Pipeline {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
    node.input_source = InputSource::Original;
    node.transformations.push(filter_transform());
    node.transformations.push(sort_transform());
    node.validations.push(validation_rule());
    pipeline.pipeline.push(node);
    pipeline
}

fn filter_only_pipeline() -> Pipeline {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
    node.input_source = InputSource::Original;
    node.transformations.push(filter_transform());
    pipeline.pipeline.push(node);
    pipeline
}

fn filter_transform() -> Transformation {
    Transformation {
        type_name: TransformationType::Filter,
        column: NAME_COLUMN.to_string(),
        description: FILTER_DESCRIPTION.to_string(),
        enabled: true,
        params: None,
        where_clause: Some(FILTER_PREDICATE.to_string()),
        validate: None,
        output_mode: OutputMode::Replace,
        index: TRANSFORM_ORDER,
    }
}

fn sort_transform() -> Transformation {
    Transformation {
        type_name: TransformationType::Sort,
        column: NAME_COLUMN.to_string(),
        description: SORT_DESCRIPTION.to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: TRANSFORM_ORDER,
    }
}

fn validation_rule() -> Validation {
    Validation {
        name: VALIDATION_NAME.to_string(),
        description: Some(VALIDATION_DESCRIPTION.to_string()),
        expression: Some(FILTER_PREDICATE.to_string()),
        column: Some(NAME_COLUMN.to_string()),
        severity: Some("warning".to_string()),
        active: true,
        where_clause: None,
        enabled: true,
        error_message: VALIDATION_ERROR.to_string(),
        mode: ValidationMode::Warn,
        index: TRANSFORM_ORDER,
        color: None,
        tags: Vec::new(),
    }
}

fn feature_label(feature: LogicalFeature) -> &'static str {
    match feature {
        LogicalFeature::Expression => "expression",
        LogicalFeature::Filter => "filter",
        LogicalFeature::Aggregate => "aggregate",
        LogicalFeature::Join => "join",
        LogicalFeature::Sort => "sort",
        LogicalFeature::Validation => "validation",
    }
}

fn selected_backend(pipeline: &Pipeline) -> Result<SelectedBackend, String> {
    select_backend_for_pipeline(pipeline, &execution_options())
        .map_err(|error| format!("backend selection should accept seam pipeline: {error}"))
}

#[test]
fn selection_returns_polars_with_logical_plan_matching_pipeline() -> Result<(), String> {
    let pipeline = semantic_pipeline();
    let selected = select_backend_for_pipeline(&pipeline, &execution_options())
        .map_err(|error| format!("backend selection should pass: {error}"))?;
    let expected_plan = LogicalPlan::from_pipeline(&pipeline);
    let features = selected.logical_plan.required_features();

    assert_eq!(selected.backend, RuntimeBackend::Polars);
    assert_eq!(selected.logical_plan, expected_plan);
    assert_expected_logical_plan_shape(&selected.logical_plan)?;
    assert!(features.contains(&LogicalFeature::Filter));
    assert!(features.contains(&LogicalFeature::Sort));
    assert!(features.contains(&LogicalFeature::Validation));
    assert!(!features.contains(&LogicalFeature::Join));

    Ok(())
}

fn assert_expected_logical_plan_shape(plan: &LogicalPlan) -> Result<(), String> {
    assert_eq!(plan.nodes.len(), 1);
    let node = plan
        .nodes
        .first()
        .ok_or_else(|| "logical plan should include one node".to_string())?;
    assert_eq!(node.id, NODE_ID);
    assert_eq!(node.input, LogicalInput::Original);
    assert_eq!(node.operations.len(), EXPECTED_OPERATION_COUNT);
    assert_eq!(node.validations.len(), 1);

    match node.operations.first() {
        Some(LogicalOperation::Filter(predicate)) => {
            assert_eq!(predicate.expression, FILTER_PREDICATE);
        }
        Some(other) => {
            return Err(format!(
                "expected first operation to be filter, got {other:?}"
            ));
        }
        None => {
            return Err("logical plan should include a first operation".to_string());
        }
    }

    match node.operations.get(1) {
        Some(LogicalOperation::Sort(sort)) => {
            assert_eq!(sort.params.len(), 0);
        }
        Some(other) => {
            return Err(format!(
                "expected second operation to be sort, got {other:?}"
            ));
        }
        None => {
            return Err("logical plan should include a second operation".to_string());
        }
    }

    let validation = node
        .validations
        .first()
        .ok_or_else(|| "logical plan should include one validation".to_string())?;
    assert_eq!(validation.name, VALIDATION_NAME);
    assert!(validation.enabled);
    assert_eq!(
        validation
            .predicate
            .as_ref()
            .map(|predicate| predicate.expression.as_str()),
        Some(FILTER_PREDICATE)
    );

    Ok(())
}

#[test]
fn polars_capabilities_cover_every_logical_feature() {
    let capabilities = polars::capabilities();

    for feature in ALL_LOGICAL_FEATURES {
        assert!(
            capabilities.supports(*feature),
            "Polars backend must cover logical feature {}",
            feature_label(*feature)
        );
    }
}

#[test]
fn limited_backend_rejects_pipeline_before_execution() -> Result<(), String> {
    let plan = LogicalPlan::from_pipeline(&filter_only_pipeline());
    let restricted_backend =
        BackendCapabilities::new(LIMITED_BACKEND, [LogicalFeature::Expression]);
    let result = restricted_backend.require_plan(&plan);

    match result {
        Err(LogicalPlanError::UnsupportedBackendCapability { backend, feature }) => {
            assert_eq!(backend, LIMITED_BACKEND);
            assert_eq!(feature, LogicalFeature::Filter);
            Ok(())
        }
        Ok(()) => Err("limited backend should reject filter before execution".to_string()),
    }
}

#[test]
fn backend_selection_is_pure_and_repeatable() -> Result<(), String> {
    let pipeline = semantic_pipeline();
    let first = selected_backend(&pipeline)?;
    let second = selected_backend(&pipeline)?;

    assert_eq!(first, second);
    assert_eq!(first.backend, second.backend);
    assert_eq!(first.logical_plan, second.logical_plan);
    assert_eq!(
        first.logical_plan.required_features(),
        second.logical_plan.required_features()
    );

    Ok(())
}
