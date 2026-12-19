//! Pure node template catalog and expansion.
//!
//! Shells provide generated IDs, positions, registry facts, and external inputs.
//! This module only validates explicit request facts and returns deterministic
//! node configuration data.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use thiserror::Error;

const TEMPLATE_BLANK_ID: &str = "blank";
const TEMPLATE_SOURCE_ID: &str = "source";
const TEMPLATE_CLEANUP_ID: &str = "cleanup";
const TEMPLATE_VALIDATION_ID: &str = "validation";
const TEMPLATE_JOIN_ID: &str = "join";
const TEMPLATE_SQL_ID: &str = "sql";
const TEMPLATE_EXPORT_ID: &str = "export";
const SHELL_INPUT_FILE_PATH: &str = "file_path";
const SHELL_INPUT_EXPORT_PATH: &str = "export_path";
const DEFAULT_TEMPLATE_POSITION_X: f32 = 0.0;
const DEFAULT_TEMPLATE_POSITION_Y: f32 = 0.0;
const PARAM_QUERY: &str = "query";
const PARAM_PATH: &str = "path";
const PARAM_JOIN_TYPE: &str = "join_type";
const PARAM_KEEP: &str = "keep";
const PARAM_TRUE: &str = "true";
const PARAM_INNER: &str = "inner";
const PARAM_ALL: &str = "all";
const DEFAULT_COLUMN_NAME: &str = "name";
const DEFAULT_VALIDATION_EXPRESSION: &str = "name IS NOT NULL";
const DEFAULT_VALIDATION_ERROR: &str = "name is required";
const DEFAULT_SQL_QUERY: &str = "SELECT * FROM input";
const UNKNOWN_TEMPLATE_LABEL: &str = "unknown";
const MAX_ORDER_INDEX: u32 = u32::MAX;
const DEFAULT_TRANSFORM_CAPACITY: usize = 1;
const DEFAULT_VALIDATION_CAPACITY: usize = 1;

/// Template category used by chooser UIs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeTemplateCategory {
    Blank,
    Source,
    Transform,
    Validation,
    Join,
    Query,
    Sink,
}

/// A default transformation attached to a template.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateTransformDefault {
    pub type_name: &'static str,
    pub column: &'static str,
    pub description: &'static str,
    pub params: Vec<TemplateParamDefault>,
}

/// A default parameter for a template transformation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateParamDefault {
    pub key: &'static str,
    pub value: &'static str,
}

/// A default validation attached to a template.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateValidationDefault {
    pub name: &'static str,
    pub expression: &'static str,
    pub error_message: &'static str,
}

/// Pure catalog record for one node template.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeTemplateRecord {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: NodeTemplateCategory,
    pub required_shell_inputs: Vec<&'static str>,
    pub transforms: Vec<TemplateTransformDefault>,
    pub validations: Vec<TemplateValidationDefault>,
    pub default_input_source: TemplateInputSource,
}

/// Deterministic input-source choice owned by a template.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemplateInputSource {
    Original,
    File,
}

/// Explicit position supplied by the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeTemplatePosition {
    pub x: f32,
    pub y: f32,
}

impl Default for NodeTemplatePosition {
    fn default() -> Self {
        Self {
            x: DEFAULT_TEMPLATE_POSITION_X,
            y: DEFAULT_TEMPLATE_POSITION_Y,
        }
    }
}

/// Explicit expansion request facts.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeTemplateExpansionRequest {
    pub template_id: String,
    pub generated_node_id: String,
    pub position: Option<NodeTemplatePosition>,
    pub connection_source_node_id: Option<String>,
    pub shell_inputs: BTreeMap<String, String>,
    pub registered_transformations: BTreeSet<String>,
}

/// Deterministic expansion result.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeTemplateExpansion {
    pub template_id: String,
    pub node: seaglass_types::pipeline::Node,
}

/// Structured template expansion errors.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum NodeTemplateError {
    #[error("unknown node template: {template_id}")]
    UnknownTemplate { template_id: String },
    #[error("generated node id is required for template {template_id}")]
    MissingGeneratedId { template_id: String },
    #[error("connection source node id is required for template {template_id}")]
    MissingConnectionSourceId { template_id: String },
    #[error("template {template_id} requires shell input {input}")]
    MissingShellInput { template_id: String, input: String },
    #[error("template {template_id} has invalid default parameter {parameter}")]
    InvalidDefaultParameter {
        template_id: String,
        parameter: String,
    },
    #[error("template {template_id} requires missing transform metadata {type_name}")]
    MissingTransformMetadata {
        template_id: String,
        type_name: String,
    },
}

/// Return the built-in deterministic node template catalog.
pub fn node_template_catalog() -> Vec<NodeTemplateRecord> {
    vec![
        blank_template(),
        source_template(),
        cleanup_template(),
        validation_template(),
        join_template(),
        sql_template(),
        export_template(),
    ]
}

/// Registry facts sufficient for built-in template expansion tests and shells.
pub fn built_in_template_transform_metadata() -> BTreeSet<String> {
    node_template_catalog()
        .iter()
        .flat_map(|template| {
            template
                .transforms
                .iter()
                .map(|transform| transform.type_name)
        })
        .map(str::to_string)
        .collect()
}

/// Case-insensitive template search for chooser UIs.
pub fn search_node_templates(
    query: &str,
    templates: &[NodeTemplateRecord],
) -> Vec<NodeTemplateRecord> {
    let normalized = query.trim().to_lowercase();
    let mut results = templates
        .iter()
        .filter(|template| template_matches(template, &normalized))
        .cloned()
        .collect::<Vec<_>>();
    results.sort_by(|left, right| left.label.cmp(right.label).then(left.id.cmp(right.id)));
    results
}

/// Expand a known template from the built-in catalog.
pub fn expand_node_template(
    request: NodeTemplateExpansionRequest,
) -> Result<NodeTemplateExpansion, NodeTemplateError> {
    expand_node_template_from_catalog(&node_template_catalog(), request)
}

/// Expand a template from an explicit catalog, useful for validation tests.
pub fn expand_node_template_from_catalog(
    catalog: &[NodeTemplateRecord],
    mut request: NodeTemplateExpansionRequest,
) -> Result<NodeTemplateExpansion, NodeTemplateError> {
    let template = catalog
        .iter()
        .find(|template| template.id == request.template_id)
        .ok_or_else(|| NodeTemplateError::UnknownTemplate {
            template_id: request.template_id.clone(),
        })?;
    let node_id =
        seaglass_types::pipeline::NodeId::try_from(std::mem::take(&mut request.generated_node_id))
            .map_err(|_| NodeTemplateError::MissingGeneratedId {
                template_id: request.template_id.clone(),
            })?;
    validate_shell_inputs(template, &request)?;
    validate_template_defaults(template)?;
    validate_transform_metadata(template, &request)?;
    let mut node =
        seaglass_types::pipeline::Node::new(node_id, template_display_name(template, &request));
    node.input_source = template_input_source(template, &mut request)?;
    node.position = Some(expansion_position(&request));
    node.transformations = template
        .transforms
        .iter()
        .enumerate()
        .map(|(index, default)| template_transformation(default, &request, order_index(index)))
        .collect();
    node.validations = template
        .validations
        .iter()
        .enumerate()
        .map(|(index, default)| template_validation(default, order_index(index)))
        .collect();

    Ok(NodeTemplateExpansion {
        template_id: template.id.to_string(),
        node,
    })
}

fn validate_shell_inputs(
    template: &NodeTemplateRecord,
    request: &NodeTemplateExpansionRequest,
) -> Result<(), NodeTemplateError> {
    for input in &template.required_shell_inputs {
        let has_input = request
            .shell_inputs
            .get(*input)
            .is_some_and(|value| !value.trim().is_empty());
        if !has_input {
            return Err(NodeTemplateError::MissingShellInput {
                template_id: template.id.to_string(),
                input: (*input).to_string(),
            });
        }
    }
    Ok(())
}

fn validate_template_defaults(template: &NodeTemplateRecord) -> Result<(), NodeTemplateError> {
    for transform in &template.transforms {
        for param in &transform.params {
            if param.key.trim().is_empty() {
                return Err(NodeTemplateError::InvalidDefaultParameter {
                    template_id: template.id.to_string(),
                    parameter: UNKNOWN_TEMPLATE_LABEL.to_string(),
                });
            }
        }
    }
    Ok(())
}

fn validate_transform_metadata(
    template: &NodeTemplateRecord,
    request: &NodeTemplateExpansionRequest,
) -> Result<(), NodeTemplateError> {
    for transform in &template.transforms {
        if !request
            .registered_transformations
            .contains(transform.type_name)
        {
            return Err(NodeTemplateError::MissingTransformMetadata {
                template_id: template.id.to_string(),
                type_name: transform.type_name.to_string(),
            });
        }
    }
    Ok(())
}

fn template_input_source(
    template: &NodeTemplateRecord,
    request: &mut NodeTemplateExpansionRequest,
) -> Result<seaglass_types::pipeline::InputSource, NodeTemplateError> {
    if let Some(source_node_id) = request.connection_source_node_id.take() {
        let id = seaglass_types::pipeline::NodeId::try_from(source_node_id).map_err(|_| {
            NodeTemplateError::MissingConnectionSourceId {
                template_id: request.template_id.clone(),
            }
        })?;
        return Ok(seaglass_types::pipeline::InputSource::Node(id));
    }

    Ok(match template.default_input_source {
        TemplateInputSource::Original => seaglass_types::pipeline::InputSource::Original,
        TemplateInputSource::File => seaglass_types::pipeline::InputSource::File,
    })
}

fn template_display_name(
    template: &NodeTemplateRecord,
    request: &NodeTemplateExpansionRequest,
) -> String {
    match template.id {
        TEMPLATE_SOURCE_ID => request
            .shell_inputs
            .get(SHELL_INPUT_FILE_PATH)
            .map(|path| format!("{}: {path}", template.label))
            .unwrap_or_else(|| template.label.to_string()),
        _ => template.label.to_string(),
    }
}

fn expansion_position(
    request: &NodeTemplateExpansionRequest,
) -> seaglass_types::pipeline::Position {
    let position = request.position.unwrap_or_default();
    seaglass_types::pipeline::Position::new(position.x, position.y)
}

fn template_transformation(
    default: &TemplateTransformDefault,
    request: &NodeTemplateExpansionRequest,
    index: u32,
) -> seaglass_types::pipeline::Transformation {
    let params = template_params(default, request);
    let transform = seaglass_types::pipeline::Transformation::new(
        default.type_name,
        default.column,
        default.description,
    )
    .with_index(index);
    if params.is_empty() {
        return transform;
    }
    transform.with_params(params)
}

fn template_params(
    default: &TemplateTransformDefault,
    request: &NodeTemplateExpansionRequest,
) -> HashMap<String, String> {
    let mut params = HashMap::with_capacity(default.params.len());
    for param in &default.params {
        let value = shell_param_override(param.key, request).unwrap_or(param.value);
        params.insert(param.key.to_string(), value.to_string());
    }
    params
}

fn shell_param_override<'a>(
    param_key: &str,
    request: &'a NodeTemplateExpansionRequest,
) -> Option<&'a str> {
    match param_key {
        PARAM_PATH => request
            .shell_inputs
            .get(SHELL_INPUT_EXPORT_PATH)
            .map(String::as_str),
        _ => None,
    }
}

fn template_validation(
    default: &TemplateValidationDefault,
    index: u32,
) -> seaglass_types::pipeline::Validation {
    seaglass_types::pipeline::Validation::new(
        default.name,
        default.expression,
        default.error_message,
    )
    .with_index(index)
}

fn order_index(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(MAX_ORDER_INDEX)
}

fn template_matches(template: &NodeTemplateRecord, normalized_query: &str) -> bool {
    normalized_query.is_empty()
        || template.id.to_lowercase().contains(normalized_query)
        || template.label.to_lowercase().contains(normalized_query)
        || template
            .description
            .to_lowercase()
            .contains(normalized_query)
}

fn blank_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_BLANK_ID,
        label: "Blank node",
        description: "Start from an empty node and configure it manually.",
        category: NodeTemplateCategory::Blank,
        required_shell_inputs: Vec::new(),
        transforms: Vec::new(),
        validations: Vec::new(),
        default_input_source: TemplateInputSource::Original,
    }
}

fn source_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_SOURCE_ID,
        label: "Source file",
        description: "Create a file-backed source node from a selected file.",
        category: NodeTemplateCategory::Source,
        required_shell_inputs: vec![SHELL_INPUT_FILE_PATH],
        transforms: Vec::new(),
        validations: Vec::new(),
        default_input_source: TemplateInputSource::File,
    }
}

fn cleanup_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_CLEANUP_ID,
        label: "Clean text",
        description: "Trim whitespace in a common text column.",
        category: NodeTemplateCategory::Transform,
        required_shell_inputs: Vec::new(),
        transforms: vec![TemplateTransformDefault {
            type_name: "Trim",
            column: DEFAULT_COLUMN_NAME,
            description: "Trim leading and trailing whitespace",
            params: Vec::with_capacity(DEFAULT_TRANSFORM_CAPACITY),
        }],
        validations: Vec::new(),
        default_input_source: TemplateInputSource::Original,
    }
}

fn validation_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_VALIDATION_ID,
        label: "Required field check",
        description: "Add a starter validation rule for a required column.",
        category: NodeTemplateCategory::Validation,
        required_shell_inputs: Vec::new(),
        transforms: Vec::new(),
        validations: vec![TemplateValidationDefault {
            name: "Name required",
            expression: DEFAULT_VALIDATION_EXPRESSION,
            error_message: DEFAULT_VALIDATION_ERROR,
        }],
        default_input_source: TemplateInputSource::Original,
    }
}

fn join_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_JOIN_ID,
        label: "Join data",
        description: "Start a join transformation that can combine two node outputs.",
        category: NodeTemplateCategory::Join,
        required_shell_inputs: Vec::new(),
        transforms: vec![TemplateTransformDefault {
            type_name: "Join",
            column: "",
            description: "Join another table into this flow",
            params: vec![TemplateParamDefault {
                key: PARAM_JOIN_TYPE,
                value: PARAM_INNER,
            }],
        }],
        validations: Vec::new(),
        default_input_source: TemplateInputSource::Original,
    }
}

fn sql_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_SQL_ID,
        label: "SQL query",
        description: "Run a starter SQL query against the upstream data.",
        category: NodeTemplateCategory::Query,
        required_shell_inputs: Vec::new(),
        transforms: vec![TemplateTransformDefault {
            type_name: "SqlQuery",
            column: "",
            description: "Query the input table",
            params: vec![TemplateParamDefault {
                key: PARAM_QUERY,
                value: DEFAULT_SQL_QUERY,
            }],
        }],
        validations: Vec::new(),
        default_input_source: TemplateInputSource::Original,
    }
}

fn export_template() -> NodeTemplateRecord {
    NodeTemplateRecord {
        id: TEMPLATE_EXPORT_ID,
        label: "Export sink",
        description: "Write the upstream data to an explicit export path.",
        category: NodeTemplateCategory::Sink,
        required_shell_inputs: vec![SHELL_INPUT_EXPORT_PATH],
        transforms: vec![TemplateTransformDefault {
            type_name: "Export",
            column: "",
            description: "Export rows to a file",
            params: vec![
                TemplateParamDefault {
                    key: PARAM_PATH,
                    value: "",
                },
                TemplateParamDefault {
                    key: PARAM_KEEP,
                    value: PARAM_ALL,
                },
                TemplateParamDefault {
                    key: "overwrite",
                    value: PARAM_TRUE,
                },
            ],
        }],
        validations: Vec::with_capacity(DEFAULT_VALIDATION_CAPACITY),
        default_input_source: TemplateInputSource::Original,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENERATED_NODE_ID: &str = "node_generated";
    const POSITION_X: f32 = 42.0;
    const POSITION_Y: f32 = -8.0;
    const SOURCE_NODE_ID: &str = "node_source";
    const FILE_PATH: &str = "/tmp/input.csv";
    const EXPORT_PATH: &str = "/tmp/output.csv";
    const BUILT_IN_TEMPLATE_COUNT: usize = 7;

    #[test]
    fn catalog_contains_searchable_add_node_templates() {
        let catalog = node_template_catalog();
        let ids = catalog
            .iter()
            .map(|template| template.id)
            .collect::<Vec<_>>();

        assert_eq!(ids.len(), BUILT_IN_TEMPLATE_COUNT);
        assert!(ids.contains(&TEMPLATE_BLANK_ID));
        assert!(ids.contains(&TEMPLATE_SOURCE_ID));
        assert!(ids.contains(&TEMPLATE_CLEANUP_ID));
        assert!(ids.contains(&TEMPLATE_VALIDATION_ID));
        assert!(ids.contains(&TEMPLATE_JOIN_ID));
        assert!(ids.contains(&TEMPLATE_SQL_ID));
        assert!(ids.contains(&TEMPLATE_EXPORT_ID));

        let results = search_node_templates("query", &catalog);
        assert_eq!(
            results.first().map(|template| template.id),
            Some(TEMPLATE_SQL_ID)
        );
    }

    #[test]
    fn expands_every_builtin_template_deterministically() {
        for template in node_template_catalog() {
            let first = expand_node_template(request_with_shell_inputs(template.id))
                .expect("built-in template should expand");
            let second = expand_node_template(request_with_shell_inputs(template.id))
                .expect("built-in template should expand again");

            assert_eq!(first, second);
            assert_eq!(first.template_id, template.id);
            assert_eq!(first.node.id, GENERATED_NODE_ID);
            assert_eq!(
                first.node.position,
                Some(seaglass_types::pipeline::Position::new(
                    POSITION_X, POSITION_Y
                ))
            );
        }
    }

    #[test]
    fn expands_sql_template_with_explicit_id_position_and_source() {
        let expansion =
            expand_node_template(request(TEMPLATE_SQL_ID)).expect("sql template should expand");

        assert_eq!(expansion.template_id, TEMPLATE_SQL_ID);
        assert_eq!(expansion.node.id, GENERATED_NODE_ID);
        assert_eq!(expansion.node.name, "SQL query");
        assert_eq!(
            expansion.node.input_source,
            seaglass_types::pipeline::InputSource::Node(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID")
            )
        );
        assert_eq!(
            expansion.node.position,
            Some(seaglass_types::pipeline::Position::new(
                POSITION_X, POSITION_Y
            ))
        );
        assert_eq!(expansion.node.transformations.len(), 1);
        let transform = &expansion.node.transformations[0];
        assert_eq!(transform.type_name.as_str(), "SqlQuery");
        assert_eq!(
            transform.get_param(PARAM_QUERY),
            Some(&DEFAULT_SQL_QUERY.to_string())
        );
    }

    #[test]
    fn expands_source_template_from_shell_input() {
        let mut source_request = request(TEMPLATE_SOURCE_ID);
        source_request.connection_source_node_id = None;
        source_request
            .shell_inputs
            .insert(SHELL_INPUT_FILE_PATH.to_string(), FILE_PATH.to_string());

        let expansion =
            expand_node_template(source_request).expect("source template should expand");

        assert_eq!(expansion.node.name, format!("Source file: {FILE_PATH}"));
        assert_eq!(
            expansion.node.input_source,
            seaglass_types::pipeline::InputSource::File
        );
    }

    #[test]
    fn expands_export_template_with_explicit_shell_path() {
        let mut export_request = request(TEMPLATE_EXPORT_ID);
        export_request
            .shell_inputs
            .insert(SHELL_INPUT_EXPORT_PATH.to_string(), EXPORT_PATH.to_string());

        let expansion =
            expand_node_template(export_request).expect("export template should expand");

        let transform = &expansion.node.transformations[0];
        assert_eq!(transform.type_name.as_str(), "Export");
        assert_eq!(
            transform.get_param(PARAM_PATH),
            Some(&EXPORT_PATH.to_string())
        );
    }

    #[test]
    fn rejects_unknown_template_id() {
        let error = expand_node_template(request(UNKNOWN_TEMPLATE_LABEL)).expect_err("unknown id");

        assert_eq!(
            error,
            NodeTemplateError::UnknownTemplate {
                template_id: UNKNOWN_TEMPLATE_LABEL.to_string()
            }
        );
    }

    #[test]
    fn rejects_missing_generated_node_id() {
        let mut missing_id_request = request(TEMPLATE_BLANK_ID);
        missing_id_request.generated_node_id.clear();

        let error = expand_node_template(missing_id_request).expect_err("missing id");

        assert_eq!(
            error,
            NodeTemplateError::MissingGeneratedId {
                template_id: TEMPLATE_BLANK_ID.to_string()
            }
        );
    }

    #[test]
    fn rejects_empty_connection_source_without_creating_a_node() {
        let mut invalid_request = request(TEMPLATE_SQL_ID);
        invalid_request.connection_source_node_id = Some(" ".to_string());

        assert_eq!(
            expand_node_template(invalid_request),
            Err(NodeTemplateError::MissingConnectionSourceId {
                template_id: TEMPLATE_SQL_ID.to_string(),
            })
        );
    }

    #[test]
    fn rejects_missing_required_shell_input() {
        let error = expand_node_template(request(TEMPLATE_SOURCE_ID)).expect_err("missing input");

        assert_eq!(
            error,
            NodeTemplateError::MissingShellInput {
                template_id: TEMPLATE_SOURCE_ID.to_string(),
                input: SHELL_INPUT_FILE_PATH.to_string()
            }
        );
    }

    #[test]
    fn rejects_invalid_default_params() {
        let mut catalog = node_template_catalog();
        catalog.push(NodeTemplateRecord {
            id: "bad-param",
            label: "Bad param",
            description: "Has an invalid parameter key.",
            category: NodeTemplateCategory::Transform,
            required_shell_inputs: Vec::new(),
            transforms: vec![TemplateTransformDefault {
                type_name: "Trim",
                column: DEFAULT_COLUMN_NAME,
                description: "Bad parameter",
                params: vec![TemplateParamDefault {
                    key: "",
                    value: "x",
                }],
            }],
            validations: Vec::new(),
            default_input_source: TemplateInputSource::Original,
        });
        let mut bad_request = request("bad-param");
        bad_request
            .registered_transformations
            .insert("Trim".to_string());

        let error = expand_node_template_from_catalog(&catalog, bad_request)
            .expect_err("invalid param should fail");

        assert_eq!(
            error,
            NodeTemplateError::InvalidDefaultParameter {
                template_id: "bad-param".to_string(),
                parameter: UNKNOWN_TEMPLATE_LABEL.to_string()
            }
        );
    }

    #[test]
    fn rejects_missing_registry_metadata() {
        let mut missing_registry_request = request(TEMPLATE_SQL_ID);
        missing_registry_request.registered_transformations.clear();

        let error = expand_node_template(missing_registry_request).expect_err("missing metadata");

        assert_eq!(
            error,
            NodeTemplateError::MissingTransformMetadata {
                template_id: TEMPLATE_SQL_ID.to_string(),
                type_name: "SqlQuery".to_string()
            }
        );
    }

    fn request(template_id: &str) -> NodeTemplateExpansionRequest {
        NodeTemplateExpansionRequest {
            template_id: template_id.to_string(),
            generated_node_id: GENERATED_NODE_ID.to_string(),
            position: Some(NodeTemplatePosition {
                x: POSITION_X,
                y: POSITION_Y,
            }),
            connection_source_node_id: Some(SOURCE_NODE_ID.to_string()),
            shell_inputs: BTreeMap::new(),
            registered_transformations: built_in_template_transform_metadata(),
        }
    }

    fn request_with_shell_inputs(template_id: &str) -> NodeTemplateExpansionRequest {
        let mut request = request(template_id);
        request
            .shell_inputs
            .insert(SHELL_INPUT_FILE_PATH.to_string(), FILE_PATH.to_string());
        request
            .shell_inputs
            .insert(SHELL_INPUT_EXPORT_PATH.to_string(), EXPORT_PATH.to_string());
        request
    }
}
