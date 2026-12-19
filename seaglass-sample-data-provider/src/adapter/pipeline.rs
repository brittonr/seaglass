//! Pipeline assembly from validated sample facts.

const SAMPLE_NODE_NAME: &str = "Sample Data";
const SAMPLE_NODE_KIND: &str = "original";
const TRUE_E2E_DEMO_NORMALIZE_NODE_ID: &str = "normalize_customer_records";
const TRUE_E2E_DEMO_NORMALIZE_NODE_NAME: &str = "Normalize customer records";
const TRUE_E2E_DEMO_VALIDATE_NODE_ID: &str = "validate_demo_export_readiness";
const TRUE_E2E_DEMO_VALIDATE_NODE_NAME: &str = "Validate demo export readiness";
const TRUE_E2E_DEMO_NODE_X_SPACING: f32 = 280.0;
const TRUE_E2E_DEMO_NODE_Y: f32 = 80.0;
const TRUE_E2E_DEMO_NODE_START_X: f32 = 80.0;
const TRUE_E2E_DEMO_TRIM_NAME_INDEX: u32 = 0;
const TRUE_E2E_DEMO_UPPER_NAME_INDEX: u32 = 1;
const TRUE_E2E_DEMO_TRIM_EMAIL_INDEX: u32 = 2;
const TRUE_E2E_DEMO_LOWER_EMAIL_INDEX: u32 = 3;
const TRUE_E2E_DEMO_TRIM_STATUS_INDEX: u32 = 4;
const TRUE_E2E_DEMO_LOWER_STATUS_INDEX: u32 = 5;
const TRUE_E2E_DEMO_TRIM_REGION_INDEX: u32 = 6;
const TRUE_E2E_DEMO_TRIM_NOTES_INDEX: u32 = 7;

pub(super) fn try_create_sample_with_columns(
    columns: crate::facts::CustomerSampleColumns,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> super::SampleDataProviderResult<seaglass_types::pipeline::Pipeline> {
    let sample_df = super::customer_sample_dataframe_from_columns(columns)?;
    Ok(from_sample_dataframe(sample_df, validations))
}

pub(super) fn try_create_true_e2e_demo_with_columns(
    columns: crate::facts::TrueE2eDemoColumns,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> super::SampleDataProviderResult<seaglass_types::pipeline::Pipeline> {
    super::validation::validate_demo_count(validations.len())?;
    let demo_df = super::true_e2e_demo_dataframe_from_columns(columns)?;
    Ok(from_true_e2e_demo_dataframe(demo_df, validations))
}

fn from_sample_dataframe(
    sample_df: seaglass_dataframe_model::shared_df::SharedDataFrame,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> seaglass_types::pipeline::Pipeline {
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.original_df = sample_df.clone();
    pipeline.file_loaded = true;
    pipeline
        .add_node(
            Some(SAMPLE_NODE_NAME.to_string()),
            Some(SAMPLE_NODE_KIND.to_string()),
        )
        .expect("generated first node and original input are valid");
    apply_sample_node_data(&mut pipeline, sample_df, validations);
    pipeline
}

fn from_true_e2e_demo_dataframe(
    demo_df: seaglass_dataframe_model::shared_df::SharedDataFrame,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> seaglass_types::pipeline::Pipeline {
    debug_assert_eq!(
        validations.len(),
        crate::facts::TRUE_E2E_DEMO_VALIDATION_COUNT
    );
    debug_assert_eq!(
        crate::facts::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES,
        crate::facts::TRUE_E2E_DEMO_VALIDATION_COUNT
    );

    let mut pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![
        true_e2e_demo_normalize_node(demo_df.clone()),
        true_e2e_demo_validation_node(validations),
    ]);
    pipeline.original_df = demo_df;
    pipeline.file_loaded = true;
    pipeline.metadata.description = format!(
        "{}: {}",
        crate::facts::TRUE_E2E_DEMO_TITLE,
        crate::facts::TRUE_E2E_DEMO_DESCRIPTION
    );
    pipeline.metadata.author = "Seaglass Team".to_string();
    pipeline.metadata.tags = vec![
        "true-e2e-demo".to_string(),
        "local-fixture".to_string(),
        format!(
            "expected-validation-issues-{}",
            crate::facts::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES
        ),
    ];
    pipeline.io.input = seaglass_types::pipeline::InputEndpoint::Files(vec!["examples/true-e2e-demo/input.csv".to_string()]);
    pipeline.io.output = seaglass_types::pipeline::OutputEndpoint::File(".seaglass-test-tmp/true-e2e-demo/output.csv".to_string());
    pipeline.selected_node_id = Some(TRUE_E2E_DEMO_NORMALIZE_NODE_ID.to_string());
    pipeline
}

fn true_e2e_demo_normalize_node(
    demo_df: seaglass_dataframe_model::shared_df::SharedDataFrame,
) -> seaglass_types::pipeline::Node {
    let mut node = seaglass_types::pipeline::Node::new(
        (TRUE_E2E_DEMO_NORMALIZE_NODE_ID)
            .try_into()
            .expect("valid fixture ID"),
        TRUE_E2E_DEMO_NORMALIZE_NODE_NAME,
    );
    node.position = Some(seaglass_types::pipeline::Position::new(
        TRUE_E2E_DEMO_NODE_START_X,
        TRUE_E2E_DEMO_NODE_Y,
    ));
    node.input_df = Some(demo_df.clone());
    node.output_df = Some(demo_df);
    node.transformations = true_e2e_demo_transformations();
    node
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "node construction uses allocation-backed compatibility constructors that are not const on the pinned compiler"
    )
)]
fn true_e2e_demo_validation_node(
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> seaglass_types::pipeline::Node {
    let mut node = seaglass_types::pipeline::Node::new(
        (TRUE_E2E_DEMO_VALIDATE_NODE_ID)
            .try_into()
            .expect("valid fixture ID"),
        TRUE_E2E_DEMO_VALIDATE_NODE_NAME,
    );
    node.input_source = seaglass_types::pipeline::InputSource::Node(
        TRUE_E2E_DEMO_NORMALIZE_NODE_ID
            .try_into()
            .expect("valid fixture ID"),
    );
    node.position = Some(seaglass_types::pipeline::Position::new(
        TRUE_E2E_DEMO_NODE_START_X + TRUE_E2E_DEMO_NODE_X_SPACING,
        TRUE_E2E_DEMO_NODE_Y,
    ));
    node.validations = validations;
    node
}

struct DemoTransformationSpec {
    type_name: &'static str,
    column: &'static str,
    description: &'static str,
    index: u32,
}

fn true_e2e_demo_transformations() -> Vec<seaglass_types::pipeline::Transformation> {
    vec![
        demo_transformation(DemoTransformationSpec {
            type_name: "Trim",
            column: crate::facts::NAME_COLUMN,
            description: "Remove surrounding whitespace from customer names",
            index: TRUE_E2E_DEMO_TRIM_NAME_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "UpperCase",
            column: crate::facts::NAME_COLUMN,
            description: "Make customer names scan-friendly in the live demo",
            index: TRUE_E2E_DEMO_UPPER_NAME_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "Trim",
            column: crate::facts::EMAIL_COLUMN,
            description: "Remove surrounding whitespace from email addresses",
            index: TRUE_E2E_DEMO_TRIM_EMAIL_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "LowerCase",
            column: crate::facts::EMAIL_COLUMN,
            description: "Normalize email addresses before export",
            index: TRUE_E2E_DEMO_LOWER_EMAIL_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "Trim",
            column: crate::facts::STATUS_COLUMN,
            description: "Remove surrounding whitespace from lifecycle status",
            index: TRUE_E2E_DEMO_TRIM_STATUS_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "LowerCase",
            column: crate::facts::STATUS_COLUMN,
            description: "Normalize lifecycle status values",
            index: TRUE_E2E_DEMO_LOWER_STATUS_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "Trim",
            column: crate::facts::REGION_COLUMN,
            description: "Remove surrounding whitespace from region labels",
            index: TRUE_E2E_DEMO_TRIM_REGION_INDEX,
        }),
        demo_transformation(DemoTransformationSpec {
            type_name: "Trim",
            column: crate::facts::NOTES_COLUMN,
            description: "Remove surrounding whitespace from operator notes",
            index: TRUE_E2E_DEMO_TRIM_NOTES_INDEX,
        }),
    ]
}

fn demo_transformation(spec: DemoTransformationSpec) -> seaglass_types::pipeline::Transformation {
    seaglass_types::pipeline::Transformation::new(spec.type_name, spec.column, spec.description)
        .with_index(spec.index)
}

fn apply_sample_node_data(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    sample_df: seaglass_dataframe_model::shared_df::SharedDataFrame,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) {
    if let Some(node) = pipeline.pipeline.first_mut() {
        node.input_df = Some(sample_df.clone());
        node.output_df = Some(sample_df);
        node.validations = validations;
    }

    if let Some(node) = pipeline.pipeline.first() {
        pipeline.selected_node_id = Some(node.id.to_string());
    }
}
