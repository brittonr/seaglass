use std::collections::BTreeMap;

use seaglass_display_model::node_templates::{
    built_in_template_transform_metadata, expand_node_template, node_template_catalog,
    NodeTemplateExpansionRequest, NodeTemplatePosition,
};
use seaglass_types::pipeline::Pipeline;

const GENERATED_NODE_ID: &str = "node_template_fixture";
const SOURCE_NODE_ID: &str = "node_upstream";
const FILE_PATH: &str = "/tmp/template-input.csv";
const EXPORT_PATH: &str = "/tmp/template-output.csv";
const TEMPLATE_POSITION_X: f32 = 120.0;
const TEMPLATE_POSITION_Y: f32 = 80.0;
const SHELL_INPUT_FILE_PATH: &str = "file_path";
const SHELL_INPUT_EXPORT_PATH: &str = "export_path";
const TEMPLATE_SOURCE_ID: &str = "source";
const TEMPLATE_EXPORT_ID: &str = "export";
const TEMPLATE_COUNT: usize = 7;

#[test]
fn every_template_expands_to_pipeline_fixture_node() {
    let catalog = node_template_catalog();
    let mut pipeline = Pipeline::new();

    assert_eq!(catalog.len(), TEMPLATE_COUNT);
    for template in catalog {
        let expansion = expand_node_template(request(template.id))
            .expect("built-in template should expand into a pipeline fixture node");

        assert_eq!(expansion.template_id, template.id);
        assert_eq!(expansion.node.id, GENERATED_NODE_ID);
        assert_eq!(
            expansion.node.position,
            Some(seaglass_types::pipeline::Position::new(
                TEMPLATE_POSITION_X,
                TEMPLATE_POSITION_Y,
            ))
        );
        pipeline.pipeline.push(expansion.node);
    }

    assert_eq!(pipeline.pipeline.len(), TEMPLATE_COUNT);
    assert!(pipeline.pipeline.iter().any(|node| node
        .transformations
        .iter()
        .any(|transform| transform.type_name.as_str() == "SqlQuery")));
    assert!(pipeline
        .pipeline
        .iter()
        .any(|node| node.input_source == seaglass_types::pipeline::InputSource::File));
    assert!(pipeline.pipeline.iter().any(|node| node
        .transformations
        .iter()
        .any(|transform| transform.type_name.as_str() == "Export")));
}

#[test]
fn fixture_contract_rejects_missing_shell_inputs() {
    let error = expand_node_template(NodeTemplateExpansionRequest {
        template_id: TEMPLATE_EXPORT_ID.to_string(),
        generated_node_id: GENERATED_NODE_ID.to_string(),
        position: Some(NodeTemplatePosition {
            x: TEMPLATE_POSITION_X,
            y: TEMPLATE_POSITION_Y,
        }),
        connection_source_node_id: Some(SOURCE_NODE_ID.to_string()),
        shell_inputs: BTreeMap::new(),
        registered_transformations: built_in_template_transform_metadata(),
    })
    .expect_err("export template without a shell path should fail closed");

    assert!(error.to_string().contains(SHELL_INPUT_EXPORT_PATH));
}

fn request(template_id: &str) -> NodeTemplateExpansionRequest {
    let mut shell_inputs = BTreeMap::new();
    shell_inputs.insert(SHELL_INPUT_FILE_PATH.to_string(), FILE_PATH.to_string());
    shell_inputs.insert(SHELL_INPUT_EXPORT_PATH.to_string(), EXPORT_PATH.to_string());

    NodeTemplateExpansionRequest {
        template_id: template_id.to_string(),
        generated_node_id: GENERATED_NODE_ID.to_string(),
        position: Some(NodeTemplatePosition {
            x: TEMPLATE_POSITION_X,
            y: TEMPLATE_POSITION_Y,
        }),
        connection_source_node_id: connection_source_for(template_id),
        shell_inputs,
        registered_transformations: built_in_template_transform_metadata(),
    }
}

fn connection_source_for(template_id: &str) -> Option<String> {
    match template_id {
        TEMPLATE_SOURCE_ID => None,
        _ => Some(SOURCE_NODE_ID.to_string()),
    }
}
