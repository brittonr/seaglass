#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::logical::{
    BackendCapabilities, LogicalFeature, LogicalOperation, LogicalPlan, LogicalPlanError,
};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{Node, Pipeline, Transformation, Validation};

fn pipeline_with_operations() -> Pipeline {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new(
        ("node_1").try_into().expect("valid fixture ID"),
        "Logical node",
    );
    node.transformations.push(
        Transformation::new(TransformationType::Filter.as_str(), "", "")
            .with_where_clause("amount > 10".to_string()),
    );
    node.transformations.push(Transformation::new(
        TransformationType::Aggregate.as_str(),
        "",
        "",
    ));
    node.transformations.push(Transformation::new(
        TransformationType::Sort.as_str(),
        "",
        "",
    ));
    node.transformations.push(Transformation::new(
        TransformationType::UpperCase.as_str(),
        "amount",
        "uppercase amount",
    ));
    node.validations.push(Validation::new(
        "amount_present",
        "amount IS NOT NULL",
        "Amount is required",
    ));
    debug_assert_ne!(
        node.transformations.len(),
        0,
        "logical node needs transforms"
    );
    debug_assert_ne!(node.validations.len(), 0, "logical node needs validations");
    pipeline.pipeline.push(node);
    pipeline
}

fn pipeline_with_join() -> Pipeline {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new(
        ("node_join").try_into().expect("valid fixture ID"),
        "Join node",
    );
    node.transformations.push(Transformation::new(
        TransformationType::Join.as_str(),
        "",
        "",
    ));
    pipeline.pipeline.push(node);
    pipeline
}

#[test]
fn logical_ir_represents_supported_operation_families() {
    let pipeline = pipeline_with_operations();
    let plan = LogicalPlan::from_pipeline(&pipeline);
    let features = plan.required_features();
    let operations = &plan.nodes[0].operations;

    assert!(features.contains(&LogicalFeature::Filter));
    assert!(features.contains(&LogicalFeature::Aggregate));
    assert!(features.contains(&LogicalFeature::Sort));
    assert!(features.contains(&LogicalFeature::Expression));
    assert!(features.contains(&LogicalFeature::Validation));
    assert!(matches!(operations[0], LogicalOperation::Filter(_)));
    assert!(matches!(operations[1], LogicalOperation::Aggregate(_)));
    assert!(matches!(operations[2], LogicalOperation::Sort(_)));
    assert!(matches!(operations[3], LogicalOperation::Expression(_)));
}

#[test]
fn unsupported_backend_capability_fails_before_execution() {
    let pipeline = pipeline_with_join();
    let plan = LogicalPlan::from_pipeline(&pipeline);
    let backend = BackendCapabilities::new(
        "limited",
        [
            LogicalFeature::Expression,
            LogicalFeature::Filter,
            LogicalFeature::Aggregate,
            LogicalFeature::Sort,
            LogicalFeature::Validation,
        ],
    );

    debug_assert_ne!(plan.nodes.len(), 0, "join plan should contain nodes");
    let error = match backend.require_plan(&plan) {
        Err(error) => error,
        Ok(()) => {
            assert!(false, "join should require unsupported capability");
            return;
        }
    };

    assert!(matches!(
        error,
        LogicalPlanError::UnsupportedBackendCapability {
            backend: "limited",
            feature: LogicalFeature::Join,
        }
    ));
}
