//! Node-level validation functions.

use super::condition::validate_condition;
use super::error::PipelineValidationError;
use crate::schema::{Node, Transformation};
use crate::transformation_semantics::{BuiltinTransformationSemantics, TransformationSemantics};
use crate::InputSource;
use regex::Regex;
use seaglass_registry_model::metadata::{errors::RegistryError, transform::TransformationMetadata};
use std::collections::HashSet;

/// Validates pipeline nodes
pub fn validate_nodes(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    validate_nodes_with_extra_sources(nodes, &[])
}

/// Validates pipeline nodes, allowing references to named external source aliases.
pub fn validate_nodes_with_extra_sources(
    nodes: &[Node],
    extra_source_ids: &[String],
) -> Result<(), PipelineValidationError> {
    let is_known_source = |id: &str| {
        nodes.iter().any(|n| n.id.as_str() == id)
            || extra_source_ids.iter().any(|alias| alias == id)
    };
    ensure_node_metadata(nodes)?;
    debug_assert!(nodes.iter().all(|node| !node.name.trim().is_empty()));
    // Check for duplicate node IDs
    let mut node_ids = HashSet::new();
    for node in nodes {
        if !node_ids.insert(&node.id) {
            return Err(PipelineValidationError::DuplicateNodeId(
                node.id.to_string(),
            ));
        }

        // Two rules with one name merge into a single summary line, so the node cannot say
        // which rule failed; the Nickel contract refuses the duplicate name for the same reason.
        let mut validation_names = HashSet::new();
        for validation in &node.validations {
            if validation.name.trim().is_empty() {
                return Err(PipelineValidationError::EmptyValidationName {
                    node: node.id.to_string(),
                    index: validation.index,
                });
            }
            if !validation_names.insert(validation.name.trim()) {
                return Err(PipelineValidationError::DuplicateValidationName {
                    node: node.id.to_string(),
                    name: validation.name.clone(),
                    index: validation.index,
                });
            }
        }

        // Validate node input sources
        match &node.input_source {
            InputSource::Original | InputSource::File => {
                // These are always valid
            }
            InputSource::Node(referenced_id) | InputSource::NodeUnmatched(referenced_id) => {
                // A node that reads itself never becomes ready: the graph keeps a self edge that
                // topological sorting drops, and the run failed with `logical plan has 1 nodes but
                // execution plan has 0 nodes`.
                if referenced_id == &node.id {
                    return Err(PipelineValidationError::CyclicDependency);
                }
                // Check if the referenced node or named source endpoint exists in the pipeline
                if !is_known_source(referenced_id.as_str()) {
                    return Err(PipelineValidationError::InputNodeNotFound(
                        referenced_id.to_string(),
                    ));
                }
            }
        }
        // An unmatched output exists only when the referenced node runs a ConditionalSplit;
        // without this check `validate` answered OK and the executor failed with
        // `Node 'n0' has no split unmatched output for node 'N1'`.
        if let InputSource::NodeUnmatched(referenced_id) = &node.input_source {
            if let Some(source) = nodes.iter().find(|source| &source.id == referenced_id) {
                if !source.has_enabled_conditional_split() {
                    return Err(PipelineValidationError::UnmatchedInputWithoutSplit {
                        node: node.id.to_string(),
                        upstream: referenced_id.to_string(),
                    });
                }
            }
        }
        if let Some(InputSource::Node(referenced_id) | InputSource::NodeUnmatched(referenced_id)) =
            &node.join_source
        {
            if referenced_id == &node.id && node.has_enabled_join() {
                return Err(PipelineValidationError::CyclicDependency);
            }
            // A join source is resolved by id like an input source; without this check a Join
            // whose `join_source` names a missing node failed later in role preflight with
            // `missing role facts for source node 'zz'` instead of naming the bad reference. A
            // disabled Join never resolves its source, so only an enabled one is checked here.
            if node.has_enabled_join() && !is_known_source(referenced_id.as_str()) {
                return Err(PipelineValidationError::InputNodeNotFound(
                    referenced_id.to_string(),
                ));
            }
        }
        for transformation in node
            .transformations
            .iter()
            .filter(|transformation| transformation.enabled)
        {
            let Some(tables) = seaglass_types::pipeline::transformation::additional_table_mappings(
                transformation,
                "additional_tables",
            ) else {
                continue;
            };
            for (table, source) in &tables {
                // The executor looked the node up only when it ran
                // (`Node 'missing' not found in execution context for table 'extra'`).
                if !is_known_source(source.as_str()) {
                    return Err(PipelineValidationError::AdditionalTableNodeNotFound {
                        table: table.clone(),
                        node: source.clone(),
                    });
                }
                if source == node.id.as_str() {
                    return Err(PipelineValidationError::CyclicDependency);
                }
            }
        }

        validate_node_graph_shape(node)?;

        // Validate node validations if present. An enabled rule with no expression, or a blank
        // one, fails at execution (`Validation 'r' is enabled but missing an expression`), so
        // `validate` reported `[OK]` for a pipeline that could not run.
        for validation in &node.validations {
            if !validation.enabled {
                continue;
            }
            // Name the rule: a node can hold many, and the expression alone may repeat.
            let in_rule = |error: PipelineValidationError| match error {
                PipelineValidationError::InvalidExpression(text) => {
                    PipelineValidationError::InvalidExpression(format!(
                        "validation '{}' in node '{}': {text}",
                        validation.name, node.id
                    ))
                }
                other => other,
            };
            match validation.expression.as_deref() {
                None => {
                    return Err(PipelineValidationError::MissingValidationExpression {
                        name: validation.name.clone(),
                    });
                }
                Some(expression) if expression.trim().is_empty() => {
                    return Err(PipelineValidationError::EmptyValidationExpression {
                        name: validation.name.clone(),
                    });
                }
                Some(expression) => {
                    // Aggregate rules use their own grammar; a malformed `GROUP BY` clause is
                    // recorded as an execution error at run time, so `validate` must refuse it
                    // instead of answering `[OK]`.
                    let is_aggregate =
                        crate::executor::aggregate_parser::contains_aggregate_expression(
                            expression,
                        );
                    if is_aggregate {
                        crate::executor::aggregate_parser::parse_aggregate_validation(expression)
                            .map_err(|error| {
                            in_rule(PipelineValidationError::InvalidExpression(
                                error.to_string(),
                            ))
                        })?;
                    } else {
                        validate_condition(expression).map_err(in_rule)?;
                    }
                    // The scope is static too: the executor refuses a `where_clause` on a
                    // GROUP BY rule, and a clause that does not parse checks nothing.
                    if let Some(scope) = validation
                        .where_clause
                        .as_deref()
                        .filter(|text| !text.trim().is_empty())
                    {
                        if is_aggregate {
                            return Err(in_rule(PipelineValidationError::InvalidExpression(
                                "where_clause is not supported on GROUP BY rules; filter the rows in an earlier node instead"
                                    .to_string(),
                            )));
                        }
                        validate_condition(scope).map_err(in_rule)?;
                    }
                }
            }
        }
    }

    Ok(())
}

/// Refuse the node shapes the executor cannot run, before any data is read.
///
/// The strict Nickel policy refuses these when a pipeline is authored; the JSON and `.sg`
/// loaders accept them, and the executor then failed at run time with exit 4
/// (`Node 'a' has a Join transformation mixed with 1 other transform(s)`), after `validate`
/// had answered `[OK]`. These are static properties of the pipeline, so they belong here.
fn validate_node_graph_shape(node: &Node) -> Result<(), PipelineValidationError> {
    use seaglass_types::parsed::TransformationType;

    // The planner orders transformations by their explicit `index`; the vector order is
    // insertion order and can differ after a JSON or `.sg` edit.
    let enabled: Vec<&Transformation> = node
        .get_sorted_transformations()
        .into_iter()
        .filter(|transformation| transformation.enabled)
        .collect();
    if enabled
        .iter()
        .any(|transformation| transformation.type_name == TransformationType::Join)
    {
        if node.join_source.is_none() {
            return Err(PipelineValidationError::MissingJoinSource {
                node: node.id.to_string(),
            });
        }
        if enabled.len() > 1 {
            return Err(PipelineValidationError::MixedJoinTransformation {
                node: node.id.to_string(),
                others: enabled.len().saturating_sub(1),
            });
        }
    }
    if let Some(position) = enabled
        .iter()
        .position(|transformation| transformation.type_name == TransformationType::ConditionalSplit)
    {
        if position + 1 != enabled.len() {
            return Err(PipelineValidationError::ConditionalSplitNotLast {
                node: node.id.to_string(),
                position,
            });
        }
    }
    // A Filter keeps the rows its predicate selects; with no predicate the executor refuses
    // the node (`logical filter in node 'a' has no predicate`), so `validate` must not pass it.
    for (position, transformation) in enabled.iter().enumerate() {
        if transformation.type_name != TransformationType::Filter {
            continue;
        }
        // The executor reads the predicate from the top-level field, `params.condition`, or
        // `params.where_clause` (the last two for backward compatibility).
        let top_level = transformation
            .where_clause
            .as_deref()
            .filter(|text| !text.trim().is_empty());
        let condition = transformation
            .params
            .as_ref()
            .and_then(|params| params.get("condition").map(String::as_str))
            .filter(|text| !text.trim().is_empty());
        let alias = transformation
            .params
            .as_ref()
            .and_then(|params| params.get("where_clause").map(String::as_str))
            .filter(|text| !text.trim().is_empty());
        if condition.is_some() && alias.is_some() {
            return Err(PipelineValidationError::InvalidTransformationParameter {
                transformation: "Filter".to_string(),
                parameter: "where_clause".to_string(),
                reason: "cannot be combined with 'condition'; set only one of them".to_string(),
            });
        }
        if top_level.is_some() && (condition.is_some() || alias.is_some()) {
            return Err(PipelineValidationError::InvalidTransformationParameter {
                transformation: "Filter".to_string(),
                parameter: "where_clause".to_string(),
                reason: "cannot be combined with params.condition or params.where_clause; set one predicate".to_string(),
            });
        }
        let from_params = condition.or(alias);
        if top_level.is_none() && from_params.is_none() {
            return Err(PipelineValidationError::FilterHasNoPredicate {
                node: node.id.to_string(),
                position,
            });
        }
        // The predicate must parse: `validate` accepted `/foo/` and the run then failed at
        // execution with `Failed to parse where_clause`.
        let predicate = top_level.or(from_params).unwrap_or_default();
        seaglass_sql::WhereClauseAdapter::new()
            .validate(predicate)
            .map_err(|error| {
                PipelineValidationError::InvalidExpression(format!(
                    "{error}; expression: {predicate}"
                ))
            })?;
    }
    Ok(())
}

fn ensure_node_metadata(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    for node in nodes {
        if node.name.trim().is_empty() {
            return Err(PipelineValidationError::MissingField(format!(
                "Node '{}' name must not be empty",
                node.id
            )));
        }
    }

    Ok(())
}

fn ensure_validation_registry_initialized() -> Result<(), PipelineValidationError> {
    seaglass_transformations::init::try_init_builtin_transformations()
        .map(|_| ())
        .map_err(|error| {
            PipelineValidationError::ValidationPrerequisite(format!(
                "failed to register transformations for validation: {error}"
            ))
        })
}

fn collect_valid_transformation_names(
    listed: Result<Vec<TransformationMetadata>, RegistryError>,
) -> Result<HashSet<String>, PipelineValidationError> {
    listed
        .map(|transformations| {
            transformations
                .into_iter()
                .map(|transformation| transformation.name)
                .collect::<HashSet<String>>()
        })
        .map_err(|error| {
            PipelineValidationError::ValidationPrerequisite(format!(
                "failed to list registered transformations: {error}"
            ))
        })
}

/// Validates transformations in all nodes using built-in semantics.
pub fn validate_transformations(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    validate_transformations_with_semantics(nodes, &BuiltinTransformationSemantics::new())
}

/// Validates transformations in all nodes using an explicit semantics provider.
pub fn validate_transformations_with_semantics<S>(
    nodes: &[Node],
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    ensure_node_metadata(nodes)?;
    debug_assert!(nodes.iter().all(|node| !node.name.trim().is_empty()));
    ensure_validation_registry_initialized()?;
    let valid_transformation_names = collect_valid_transformation_names(
        seaglass_transformations::registry::list_transformations(),
    )?;

    for node in nodes {
        for transformation in &node.transformations {
            // Check transformation type unless executor-managed special-case code
            // owns the transform outside the shared registry.
            if !transformation.type_name.is_executor_managed()
                && transformation.type_name.as_str()
                    != seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME
                && !valid_transformation_names.contains(transformation.type_name.as_str())
            {
                // Create helpful error message with available transformations. This validator
                // accepts the executor-managed types too (`RemoveColumn`, `Export`, ...), which
                // the registry does not list because the executor owns them; `list-transformations`
                // names them, so the message must not omit them.
                let mut available_names: Vec<String> =
                    valid_transformation_names.iter().cloned().collect();
                available_names.extend(
                    seaglass_types::parsed::TransformationType::BUILTINS
                        .iter()
                        .filter(|known| known.is_executor_managed())
                        .map(|known| known.as_str().to_string()),
                );
                available_names.sort();
                available_names.dedup();

                let mut message =
                    format!("Unknown transformation type '{}'", transformation.type_name);
                if let Some(known) = seaglass_registry_model::suggest::closest_name(
                    transformation.type_name.as_str(),
                    available_names.iter().map(String::as_str),
                ) {
                    message.push_str(&format!("; did you mean '{known}'?"));
                }
                if transformation.type_name.is_external() {
                    message.push_str(
                        "; the Mapping and ValueMap transformations exist but are registered only \
                         by an embedding binary that calls \
                         seaglass_mapping::bridge::register_mapping_transformations()",
                    );
                }
                message.push_str(&format!(
                    "\nAvailable transformations: {}\nUse 'seaglass-cli list-transformations' to see all available transformations with descriptions.",
                    available_names.join(", ")
                ));
                return Err(PipelineValidationError::InvalidTransformationType(message));
            }

            // A column-scoped transformation needs a real column; `*` is the whole-row
            // placeholder only for the steps listed above.
            if transformation.column.trim() == "*"
                && !WHOLE_ROW_TRANSFORMATIONS.contains(&transformation.type_name.as_str())
            {
                return Err(PipelineValidationError::InvalidTransformationParameter {
                    transformation: transformation.type_name.to_string(),
                    parameter: "column".to_string(),
                    reason:
                        "'*' is the whole-row placeholder of Filter, Sort, Deduplicate, Aggregate, \
                         GroupBy, Join, SqlQuery, ComputedColumn, ValueMapExpr, Export, \
                         ConditionalSplit, RemoveColumn, and ReorderColumns; name the column this \
                         step reads"
                            .to_string(),
                });
            }
            // Validate required parameters based on type
            validate_transformation_params_with_semantics(transformation, semantics)?;
            // A custom output column needs a name: an empty one reached the sink as
            // `execution sink schema contains an empty column name` (exit 4) after `validate` said OK.
            if let seaglass_types::pipeline::transformation::OutputMode::CustomColumn(name) =
                &transformation.output_mode
            {
                if name.trim().is_empty() {
                    return Err(PipelineValidationError::InvalidTransformationParameter {
                        transformation: transformation.type_name.to_string(),
                        parameter: "output_mode".to_string(),
                        reason: "a custom column name must not be empty".to_string(),
                    });
                }
                if name.trim() == "*" {
                    return Err(PipelineValidationError::InvalidTransformationParameter {
                        transformation: transformation.type_name.to_string(),
                        parameter: "output_mode".to_string(),
                        reason: "'*' is the whole-row placeholder, not an output column name"
                            .to_string(),
                    });
                }
            }

            // Validate transformation output validation if present
            if let Some(validation) = &transformation.validate {
                if let Some(pattern) = &validation.pattern {
                    if let Err(e) = Regex::new(pattern) {
                        return Err(PipelineValidationError::InvalidPattern(format!(
                            "Invalid regex pattern for transformation validation: {e}"
                        )));
                    }
                }
            }
        }
    }

    Ok(())
}

/// Transformations that read a whole row, so `column = "*"` is meaningful for them.
///
/// Every other transformation reads one column: `*` made `UpperCase` fail inside Polars
/// (`the name '*' passed to LazyFrame.with_columns is duplicate`) and made `ToInt` publish a
/// column literally named `*`.
const WHOLE_ROW_TRANSFORMATIONS: &[&str] = &[
    "Filter",
    "Sort",
    "Deduplicate",
    "Aggregate",
    "GroupBy",
    "Join",
    "SqlQuery",
    "ComputedColumn",
    "ValueMapExpr",
    "Export",
    "ConditionalSplit",
    "RemoveColumn",
    "ReorderColumns",
    "ProviderTransform",
];

fn transformation_column_shape_is_valid(transformation: &Transformation) -> bool {
    // `Sum`, `Count`, `Average`, `Min`, and `Max` reshape the frame but still read a source
    // column, so `requires_source_column` (not `is_data_operation`) decides.
    !transformation.type_name.requires_source_column()
        || transformation.column == "*"
        || !transformation.column.trim().is_empty()
}

fn require_transformation_semantics<S>(
    transformation: &Transformation,
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    semantics
        .require_entry(&transformation.type_name)
        .map_err(|error| PipelineValidationError::ValidationPrerequisite(error.to_string()))
}

/// Validates transformation-specific parameters using built-in semantics.
#[cfg(test)]
fn validate_transformation_params(
    transformation: &Transformation,
) -> Result<(), PipelineValidationError> {
    validate_transformation_params_with_semantics(
        transformation,
        &BuiltinTransformationSemantics::new(),
    )
}

/// Validates transformation-specific parameters using an explicit semantics provider.
fn validate_transformation_params_with_semantics<S>(
    transformation: &Transformation,
    semantics: &S,
) -> Result<(), PipelineValidationError>
where
    S: TransformationSemantics,
{
    debug_assert_ne!(transformation.type_name.as_str().len(), 0);
    if !transformation_column_shape_is_valid(transformation) {
        return Err(PipelineValidationError::ColumnValidation(format!(
            "Transformation '{}' requires a non-empty column",
            transformation.type_name
        )));
    }

    require_transformation_semantics(transformation, semantics)?;
    validate_transformation_parameter_shapes(transformation)?;

    let required_params = semantics.required_params(&transformation.type_name);
    if required_params.is_empty() {
        return Ok(());
    }

    let params = transformation.params.as_ref().ok_or_else(|| {
        PipelineValidationError::MissingField(format!(
            "Missing parameters for {} transformation on column {}",
            transformation.type_name, transformation.column
        ))
    })?;

    for required_param in required_params {
        if !params.contains_key(*required_param) {
            return Err(PipelineValidationError::MissingField(format!(
                "{} transformation on column {} requires '{}' parameter",
                transformation.type_name, transformation.column, required_param
            )));
        }
    }

    Ok(())
}

/// Parse the parameters whose *value* is structured text, with the parsers the executor
/// uses.
///
/// The parameter contracts check a value's type and range but not its contents, so
/// `aggregations = "not json"`, a bare `left_on = "id"`, an unknown `Export` format, a
/// blank `RenameColumn.new_name`, or a malformed `ConditionalSplit` condition passed
/// `validate` and failed the run. Disabled transformations are skipped, as at execution.
fn validate_transformation_parameter_shapes(
    transformation: &Transformation,
) -> Result<(), PipelineValidationError> {
    use seaglass_types::parsed::TransformationType;

    if !transformation.enabled {
        return Ok(());
    }
    let params = transformation.params.as_ref();
    let parameter = |name: &str| {
        params
            .and_then(|params| params.get(name))
            .map(String::as_str)
    };
    let invalid =
        |parameter: &str, reason: String| PipelineValidationError::InvalidTransformationParameter {
            transformation: transformation.type_name.to_string(),
            parameter: parameter.to_string(),
            reason,
        };

    // The data-parameter parsers already name the parameter they refused, so their reason is
    // used as is instead of being wrapped a second time.
    let data_param_reason =
        |error: seaglass_transform_polars::contracts::DataParamContractError| match error {
            seaglass_transform_polars::contracts::DataParamContractError::MissingParameter {
                parameter,
            } => invalid(&parameter, "is required".to_string()),
            seaglass_transform_polars::contracts::DataParamContractError::InvalidParameter {
                parameter,
                reason,
            } => invalid(&parameter, reason),
        };

    if transformation.type_name.as_str() == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME
    {
        let Some(params) = params else {
            return Err(invalid(
                "params",
                "ProviderTransform requires params with provider and endpoint".to_string(),
            ));
        };
        seaglass_kernel::pipeline::ProviderTransformSpec::from_param_pairs(
            params.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        )
        .map_err(|reason| invalid("params", reason.to_string()))?;
        return Ok(());
    }

    match transformation.type_name {
        TransformationType::Aggregate => {
            let Some(params) = params else {
                return Ok(());
            };
            seaglass_transform_polars::contracts::parse_aggregate_params(params)
                .map_err(data_param_reason)?;
        }
        TransformationType::GroupBy => {
            let Some(params) = params else {
                return Ok(());
            };
            seaglass_transform_polars::contracts::parse_group_by_params(params)
                .map_err(data_param_reason)?;
        }
        TransformationType::Join => {
            // Join keys are JSON arrays only; the executor refuses `left_on = "id"`, unlike
            // `Sort`/`Deduplicate`/`Aggregate`, which also take comma-separated lists.
            let mut keys = [None, None];
            for (index, name) in ["left_on", "right_on"].into_iter().enumerate() {
                let Some(text) = parameter(name) else {
                    continue;
                };
                keys[index] = Some(serde_json::from_str::<Vec<String>>(text).map_err(|error| {
                    invalid(
                        name,
                        format!("expected a JSON array of column names: {error}"),
                    )
                })?);
            }
            for (name, keys) in ["left_on", "right_on"].into_iter().zip(keys.iter()) {
                if let Some(keys) = keys {
                    if keys.iter().any(|column| column.trim() == "*") {
                        return Err(invalid(
                            name,
                            "'*' is the whole-row placeholder for a transformation's column field, not a join key; name the columns"
                                .to_string(),
                        ));
                    }
                    if keys.iter().any(|column| column.trim().is_empty()) {
                        return Err(invalid(name, "join keys must not be blank".to_string()));
                    }
                    // Polars refused a repeated key only when the join ran
                    // (`joining with repeated key names; already joined on id and id`).
                    let mut seen = std::collections::HashSet::with_capacity(keys.len());
                    for column in keys {
                        if !seen.insert(column.as_str()) {
                            return Err(invalid(
                                name,
                                format!(
                                    "join key '{column}' is listed more than once; name it once"
                                ),
                            ));
                        }
                    }
                }
            }
            // A cross join ignores its key lists; every other join needs one key per side and
            // the same number on both. The executor refused these only when the join ran.
            let cross =
                parameter("join_type").is_some_and(|kind| kind.eq_ignore_ascii_case("cross"));
            if !cross {
                if let [Some(left), Some(right)] = &keys {
                    if left.len() != right.len() {
                        return Err(invalid(
                            "right_on",
                            format!(
                                "left_on has {} keys but right_on has {} keys — they must match",
                                left.len(),
                                right.len()
                            ),
                        ));
                    }
                    if left.is_empty() {
                        return Err(invalid(
                            "left_on",
                            "at least one join key column is required (use join_type = \"cross\" for a cartesian product)"
                                .to_string(),
                        ));
                    }
                }
            }
            if parameter("suffix").is_some_and(str::is_empty) {
                return Err(invalid(
                    "suffix",
                    "must not be empty; it is appended to a join-source column whose name the node input already has"
                        .to_string(),
                ));
            }
        }
        TransformationType::SqlQuery => {
            if let Some(query) = parameter("query") {
                // A syntactically invalid query used to pass `validate` and fail the run.
                seaglass_sql::engine::statement_translator::validate_query(query)
                    .map_err(|error| invalid("query", error.to_string()))?;
            }
            if let Some(text) = parameter("additional_tables") {
                let parsed = serde_json::from_str::<serde_json::Value>(text)
                    .map_err(|error| invalid("additional_tables", error.to_string()))?;
                if !parsed.is_object() {
                    return Err(invalid(
                        "additional_tables",
                        "must be a JSON object mapping SQL table names to node IDs".to_string(),
                    ));
                }
                if let (Some(name), serde_json::Value::Object(mapping)) =
                    (parameter("table_name"), parsed)
                {
                    // The engine lowercases registered names, so a case variant collides too;
                    // the mapping would silently replace the node input table.
                    if mapping.keys().any(|key| key.eq_ignore_ascii_case(name)) {
                        return Err(invalid(
                            "table_name",
                            format!(
                                "'{name}' is also mapped in additional_tables; the mapping replaces the node input table"
                            ),
                        ));
                    }
                }
            }
            if let Some(name) = parameter("table_name") {
                if name.trim().is_empty() {
                    return Err(invalid("table_name", "must not be empty".to_string()));
                }
            }
        }
        TransformationType::Export => {
            // The executor parses these limits with `parse_optional_usize_param`; a value it
            // cannot read used to pass `validate` and fail the run.
            for name in [
                "max_rows",
                "max_columns",
                "max_schema_fields",
                "max_estimated_bytes",
            ] {
                if let Some(text) = parameter(name) {
                    text.parse::<usize>().map_err(|_| {
                        invalid(
                            name,
                            format!("must be a non-negative integer, got '{text}'"),
                        )
                    })?;
                }
            }
            // The executor reads `overwrite` with `parse_optional_bool_param`; a non-boolean
            // reached it and failed only when the export ran.
            if let Some(text) = parameter("overwrite") {
                text.parse::<bool>().map_err(|_| {
                    invalid(
                        "overwrite",
                        format!("must be 'true' or 'false', got '{text}'"),
                    )
                })?;
            }
            if let Some(format) = parameter("format") {
                let parsed = format
                    .parse::<seaglass_kernel::pipeline::ParsedFileFormat>()
                    .map_err(|error| invalid("format", error.to_string()))?;
                // `Export` writes CSV, JSON, Parquet, Arrow IPC, and `.xlsx`; XML parses as
                // a pipeline format but the executor refuses it, so refuse it here.
                match parsed {
                    seaglass_kernel::pipeline::ParsedFileFormat::Xml => {
                        return Err(invalid(
                            "format",
                            "Export does not write XML; set the pipeline's io.output_format instead"
                                .to_string(),
                        ));
                    }
                    seaglass_kernel::pipeline::ParsedFileFormat::Csv
                    | seaglass_kernel::pipeline::ParsedFileFormat::Excel
                    | seaglass_kernel::pipeline::ParsedFileFormat::Json
                    | seaglass_kernel::pipeline::ParsedFileFormat::Parquet
                    | seaglass_kernel::pipeline::ParsedFileFormat::Arrow => {}
                }
            }
        }
        TransformationType::RemoveColumn | TransformationType::ReorderColumns => {
            let parameter_name = if transformation.type_name == TransformationType::RemoveColumn {
                "columns"
            } else {
                "column_order"
            };
            if let Some(text) = parameter(parameter_name) {
                let names =
                    seaglass_transform_polars::contracts::parse_column_list(text, parameter_name)
                        .map_err(data_param_reason)?;
                if names.is_empty() {
                    return Err(invalid(
                        parameter_name,
                        "must list at least one column".to_string(),
                    ));
                }
            }
        }
        TransformationType::RenameColumn => {
            if let Some(name) = parameter("new_name") {
                if name.trim().is_empty() {
                    return Err(invalid("new_name", "must not be empty".to_string()));
                }
                if name.trim() == "*" {
                    return Err(invalid(
                        "new_name",
                        "'*' is the whole-row placeholder, not an output column name".to_string(),
                    ));
                }
            }
        }
        TransformationType::DateDiff | TransformationType::Concatenate => {
            // Both read `other_column` as a column name; an empty name failed at collection
            // (`unable to find column ""`) and `*` expanded as a wildcard.
            if let Some(other) = parameter("other_column") {
                let other = other.trim();
                if other.is_empty() {
                    return Err(invalid("other_column", "must name a column".to_string()));
                }
                if other == "*" {
                    return Err(invalid(
                        "other_column",
                        "'*' is the whole-row placeholder for a transformation's column field, not a column name"
                            .to_string(),
                    ));
                }
            }
        }
        TransformationType::ConditionalSplit => {
            let condition = parameter("condition").filter(|text| !text.trim().is_empty());
            let alias = parameter("where_clause").filter(|text| !text.trim().is_empty());
            if condition.is_none() && alias.is_none() {
                return Err(invalid(
                    "condition",
                    "is required (params.condition, or params.where_clause from \
                     T.conditional_split)"
                        .to_string(),
                ));
            }
            if condition.is_some() && alias.is_some() {
                return Err(invalid(
                    "where_clause",
                    "cannot be combined with 'condition'; set only one of them".to_string(),
                ));
            }
            if let Some(condition) = condition.or(alias) {
                seaglass_sql::WhereClauseAdapter::new()
                    .validate(condition)
                    .map_err(|error| invalid("condition", error.to_string()))?;
            }
        }
        TransformationType::Round => {
            // The executor caps the scale at 10: past that the factor adds float noise and
            // then overflows to NaN.
            const MAX_DECIMALS: u32 = 10;
            if let Some(decimals) = parameter("decimals") {
                let value = decimals.parse::<u32>().map_err(|_| {
                    invalid(
                        "decimals",
                        format!(
                            "must be an integer from 0 through {MAX_DECIMALS}, got '{decimals}'"
                        ),
                    )
                })?;
                if value > MAX_DECIMALS {
                    return Err(invalid(
                        "decimals",
                        format!("must be an integer from 0 through {MAX_DECIMALS}, got {value}"),
                    ));
                }
            }
        }
        TransformationType::ComputedColumn => {
            // The executor parses and translates this expression, so validate both: translation
            // compiles literal regexes and runs the planner's unsupported-construct guards. A
            // syntax-only check let `g MATCHES '('` reach the executor.
            if let Some(expression) = parameter("expression") {
                seaglass_sql::WhereClauseAdapter::new()
                    .validate(expression)
                    .map_err(|error| invalid("expression", error.to_string()))?;
            }
            // An empty name aliases nothing, so the step added no column and the run exited 0.
            if parameter("output_column").is_some_and(|name| name.trim().is_empty()) {
                return Err(invalid("output_column", "must not be empty".to_string()));
            }
            if parameter("output_column").is_some_and(|name| name.trim() == "*") {
                return Err(invalid(
                    "output_column",
                    "'*' is the whole-row placeholder, not an output column name".to_string(),
                ));
            }
        }
        TransformationType::ConditionalReplace
        | TransformationType::ConditionalNull
        | TransformationType::ConditionalCast => {
            if let Some(condition) = parameter("condition") {
                seaglass_sql::WhereClauseAdapter::new()
                    .validate(condition)
                    .map_err(|error| invalid("condition", error.to_string()))?;
            }
        }
        TransformationType::RegexValidate | TransformationType::RegexReplace => {
            if let Some(pattern) = parameter("pattern") {
                seaglass_transform_polars::contracts::resolve_capture_group_count(pattern)
                    .map_err(|reason| invalid("pattern", reason))?;
            }
        }
        TransformationType::RegexExtract => {
            // The pattern and group are static, so validate both here; otherwise `validate`
            // reports OK for a pattern the executor cannot compile.
            if let Some(pattern) = parameter("pattern") {
                let capture_groups =
                    seaglass_transform_polars::contracts::resolve_capture_group_count(pattern)
                        .map_err(|reason| invalid("pattern", reason))?;
                if let Some(group) = parameter("group") {
                    seaglass_transform_polars::contracts::select_capture_group(
                        Some(group),
                        capture_groups,
                    )
                    .map_err(|reason| invalid("group", reason))?;
                }
            }
        }
        TransformationType::ValueMapExpr => {
            // The executor parses and translates this expression with the shared engine; a
            // parse-only check let an invalid regex reach the executor.
            if let Some(expression) = parameter("expression") {
                seaglass_sql::WhereClauseAdapter::new()
                    .validate(expression)
                    .map_err(|error| invalid("expression", error.to_string()))?;
            }
        }
        TransformationType::ConditionalTransform => {
            if let Some(condition) = parameter("condition") {
                seaglass_sql::WhereClauseAdapter::new()
                    .validate(condition)
                    .map_err(|error| invalid("condition", error.to_string()))?;
            }
            let transform_params = match parameter("transform_params") {
                Some(params_json) => Some(
                    serde_json::from_str::<std::collections::HashMap<String, String>>(params_json)
                        .map_err(|error| {
                            invalid(
                                "transform_params",
                                format!("must be a JSON object of string values: {error}"),
                            )
                        })?,
                ),
                None => None,
            };
            if let Some(name) = parameter("transformation") {
                let kind = name
                    .parse::<TransformationType>()
                    .unwrap_or_else(|never| match never {});
                if kind.is_frame_shaping() {
                    return Err(invalid(
                        "transformation",
                        format!(
                            "'{name}' reshapes rows or the frame and cannot run inside \
                             ConditionalTransform; choose a column transformation"
                        ),
                    ));
                }
                let names = collect_valid_transformation_names(
                    seaglass_transformations::registry::list_transformations(),
                )?;
                if !names.contains(name) {
                    return Err(invalid(
                        "transformation",
                        format!("unknown transformation '{name}'"),
                    ));
                }
                let transformation =
                    seaglass_transformations::registry::get_transformation(name)
                        .map_err(|error| invalid("transformation", error.to_string()))?;
                if let Some(transformation) = transformation {
                    let inner_params = transform_params.clone().unwrap_or_default();
                    transformation
                        .validate_params(&inner_params)
                        .map_err(|error| invalid("transform_params", error.to_string()))?;
                }
            }
        }
        TransformationType::Divide | TransformationType::Mod => {
            // The executor refuses a zero divisor before reading rows; the value is static.
            let parameter_name = if transformation.type_name == TransformationType::Divide {
                "value"
            } else {
                "divisor"
            };
            if parameter(parameter_name)
                .and_then(|value| value.trim().parse::<f64>().ok())
                .is_some_and(|value| value == 0.0)
            {
                return Err(invalid(parameter_name, "must not be zero".to_string()));
            }
        }
        TransformationType::Split => {
            // Polars returns each input unchanged for an empty literal split, so the step
            // would look successful while splitting nothing.
            if parameter("delimiter").is_some_and(str::is_empty) {
                return Err(invalid("delimiter", "must not be empty".to_string()));
            }
        }
        TransformationType::FormatDate
        | TransformationType::ParseDate
        | TransformationType::ToDate
        | TransformationType::ToDateTime => {
            // chrono reads the format, so an empty or mistyped one is static.
            if let Some(format) = parameter("format") {
                seaglass_transform_polars::implementations::temporal::common::validate_strftime_format(
                    transformation.type_name.as_str(),
                    format,
                )
                .map_err(|error| invalid("format", error.to_string()))?;
            }
        }
        TransformationType::Log => {
            // The executor refuses these while building the expression; the value is static.
            if let Some(base) = parameter("base") {
                if base
                    .trim()
                    .parse::<f64>()
                    .is_ok_and(|value| value <= 0.0 || value == 1.0)
                {
                    return Err(invalid(
                        "base",
                        "must be positive and not equal to 1".to_string(),
                    ));
                }
            }
        }
        TransformationType::Replace => {
            // An empty search text matches between every pair of characters, so the step can
            // never mean what it says; the executor refuses it while building the expression.
            if parameter("from").is_some_and(str::is_empty) {
                return Err(invalid(
                    "from",
                    "must not be empty; an empty search text would insert the replacement \
                     between every character"
                        .to_string(),
                ));
            }
        }
        TransformationType::Sum
        | TransformationType::Count
        | TransformationType::Average
        | TransformationType::Min
        | TransformationType::Max => {
            // These window aggregates read `group_by` with the shared column-list parser and
            // `Count` reads `count_nulls` as a boolean; both are static.
            let mut group_columns = Vec::new();
            if let Some(group_by) = parameter("group_by") {
                group_columns =
                    seaglass_transform_polars::contracts::parse_column_list(group_by, "group_by")
                        .map_err(data_param_reason)?;
                let mut seen = std::collections::BTreeSet::new();
                if let Some(duplicate) = group_columns
                    .iter()
                    .find(|column| !seen.insert(column.as_str()))
                {
                    return Err(invalid(
                        "group_by",
                        format!(
                            "grouping column '{duplicate}' is listed more than once; name it once"
                        ),
                    ));
                }
            }
            if transformation.type_name == TransformationType::Count {
                if let Some(count_nulls) = parameter("count_nulls") {
                    if count_nulls.parse::<bool>().is_err() {
                        return Err(invalid("count_nulls", "must be true or false".to_string()));
                    }
                }
            }
            // The alias becomes a result column; an empty or placeholder name used to reach
            // the sink as an empty-header/configuration error after `validate` said OK.
            if let Some(alias) = parameter("alias") {
                if alias.trim().is_empty() {
                    return Err(invalid("alias", "must not be empty".to_string()));
                }
                if alias.trim() == "*" {
                    return Err(invalid(
                        "alias",
                        "'*' is the whole-row placeholder, not an output column name".to_string(),
                    ));
                }
            }
            let effective_alias = match parameter("alias") {
                Some(alias) => Some(alias.trim().to_string()),
                None => {
                    let column = transformation.column.trim();
                    if column.is_empty() {
                        None
                    } else {
                        Some(match transformation.type_name {
                            TransformationType::Sum => format!("{column}_sum"),
                            TransformationType::Count => "count".to_string(),
                            TransformationType::Average => format!("{column}_avg"),
                            TransformationType::Min => format!("{column}_min"),
                            TransformationType::Max => format!("{column}_max"),
                            _ => column.to_string(),
                        })
                    }
                }
            };
            if let Some(alias) = effective_alias {
                if transformation.column.trim() == alias {
                    return Err(invalid(
                        "alias",
                        format!("repeats the source column '{alias}'; choose a different alias"),
                    ));
                }
                if group_columns.iter().any(|column| column == &alias) {
                    return Err(invalid(
                        "alias",
                        format!("repeats grouping column '{alias}'; choose a different alias"),
                    ));
                }
            }
        }
        TransformationType::PadLeft | TransformationType::PadRight => {
            let Some(params) = params else {
                return Ok(());
            };
            seaglass_transform_polars::contracts::parse_pad_params(params)
                .map_err(data_param_reason)?;
        }
        TransformationType::Sort => {
            let Some(params) = params else {
                return Ok(());
            };
            seaglass_transform_polars::contracts::parse_sort_params(params, &transformation.column)
                .map_err(data_param_reason)?;
        }
        TransformationType::Deduplicate => {
            let Some(params) = params else {
                return Ok(());
            };
            seaglass_transform_polars::contracts::parse_deduplicate_params(params)
                .map_err(data_param_reason)?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_node_name_fails_closed_in_release_validation() {
        let node = Node::new(("node_1").try_into().expect("valid fixture ID"), " ");

        let error = validate_nodes(&[node]).expect_err("empty node name should fail validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("name must not be empty"));
    }

    #[test]
    fn unknown_transformation_type_suggests_the_closest_name() {
        // The Nickel loader suggests the closest name; JSON pipelines reached this message,
        // which listed every registered name and suggested none.
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
        node.transformations
            .push(Transformation::new("Uppercase", "g", ""));

        let error = validate_transformations(&[node.clone()])
            .expect_err("unknown type should fail validation");

        let message = error.to_string();
        assert!(
            message.contains("Unknown transformation type 'Uppercase'; did you mean 'UpperCase'?"),
            "{message}"
        );
        let available = message
            .split_once("Available transformations: ")
            .map(|(_, names)| names)
            .unwrap_or_default();
        assert!(
            available.contains("RemoveColumn"),
            "the list must name every accepted type, like list-transformations: {message}"
        );
        assert!(message.contains("Available transformations:"), "{message}");
        // The hint itself ends the sentence; no stray period after the question mark.
        assert!(!message.contains("?."), "{message}");

        // Executor-managed names are accepted by this validator even though the registry does
        // not list them, so they are valid suggestions too.
        node.transformations.clear();
        node.transformations
            .push(Transformation::new("RemoveColum", "g", ""));
        let error = validate_transformations(&[node])
            .expect_err("a mistyped executor-managed type should fail validation");
        assert!(
            error.to_string().contains("did you mean 'RemoveColumn'?"),
            "{error}"
        );
    }

    #[test]
    fn external_transformation_types_explain_their_registration() {
        // `docs/MAPPING_USAGE_GUIDE.md`: the names exist, but no shipped binary registers them,
        // so the generic "unknown type" message sent readers looking for a spelling fix.
        for type_name in ["Mapping", "ValueMap"] {
            let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
            node.transformations
                .push(Transformation::new(type_name, "g", ""));

            let error = validate_transformations(&[node])
                .expect_err("an unregistered external type should fail validation");

            let message = error.to_string();
            assert!(message.contains("Unknown transformation type"), "{message}");
            assert!(
                message.contains("register_mapping_transformations()"),
                "{type_name}: {message}"
            );
        }
    }

    #[test]
    fn unknown_transformation_type_without_a_close_name_has_no_hint() {
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
        node.transformations
            .push(Transformation::new("NoSuchType", "g", ""));

        let error =
            validate_transformations(&[node]).expect_err("unknown type should fail validation");

        let message = error.to_string();
        assert!(!message.contains("did you mean"), "{message}");
        assert!(
            message.contains("Unknown transformation type 'NoSuchType'"),
            "{message}"
        );
    }

    #[test]
    fn registry_list_failure_fails_closed() {
        let error = collect_valid_transformation_names(Err(RegistryError::LockPoisoned))
            .expect_err("registry list failure should abort validation");

        assert!(matches!(
            error,
            PipelineValidationError::ValidationPrerequisite(_)
        ));
        assert!(error
            .to_string()
            .contains("failed to list registered transformations"));
    }

    #[test]
    fn an_empty_validation_name_is_refused() {
        // A blank name produced "Validation '' did not run" and merged summary lines; the JSON
        // and `.sg` loaders accepted what the authored Nickel examples always name.
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
        let mut rule = seaglass_types::pipeline::Validation::new("  ", "id > 0", "positive");
        rule.index = 2;
        node.validations = vec![rule];

        let error = validate_nodes(&[node]).expect_err("a blank validation name is refused");

        assert!(matches!(
            error,
            PipelineValidationError::EmptyValidationName { index: 2, .. }
        ));
        assert_eq!(
            error.to_string(),
            "validations[2].name must not be empty on node 'n0'"
        );
    }

    #[test]
    fn validation_names_that_differ_only_by_whitespace_are_duplicates() {
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
        let mut earlier =
            seaglass_types::pipeline::Validation::new("positive", "id > 0", "positive");
        earlier.index = 0;
        let mut later =
            seaglass_types::pipeline::Validation::new(" positive ", "id > 1", "positive");
        later.index = 1;
        node.validations = vec![earlier, later];

        let error = validate_nodes(&[node])
            .expect_err("lookalike validation names must not merge in summaries");

        assert!(matches!(
            error,
            PipelineValidationError::DuplicateValidationName { index: 1, .. }
        ));
    }

    #[test]
    fn duplicate_validation_names_on_one_node_are_refused() {
        // The Nickel contract refuses two rules with one name, but the JSON and `.sg` loaders
        // accepted them; the summary then merged both rules into one line keyed by that name.
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N");
        let mut earlier =
            seaglass_types::pipeline::Validation::new("positive", "id > 0", "positive");
        earlier.index = 0;
        let mut later = seaglass_types::pipeline::Validation::new("positive", "id > 1", "positive");
        later.index = 1;
        node.validations = vec![earlier, later];

        let error = validate_nodes(&[node]).expect_err("duplicate validation names are refused");

        assert!(matches!(
            error,
            PipelineValidationError::DuplicateValidationName { index: 1, .. }
        ));
        assert_eq!(
            error.to_string(),
            "validations[1].name duplicates validation name 'positive' on node 'n0'"
        );
    }

    #[test]
    fn a_sql_additional_table_must_name_an_existing_node() {
        // The executor failed only when the query ran:
        // `Node 'missing' not found in execution context for table 'extra'`.
        let mut node = Node::new("n0".try_into().expect("valid fixture ID"), "N0");
        let mut sql = Transformation::new("SqlQuery", "*", "query");
        sql.params = Some(std::collections::HashMap::from([(
            "additional_tables".to_string(),
            r#"{"extra":"missing"}"#.to_string(),
        )]));
        node.transformations.push(sql);

        let error = validate_nodes(&[node.clone()]).expect_err("a mapping needs a real node");
        assert!(matches!(
            error,
            PipelineValidationError::AdditionalTableNodeNotFound { .. }
        ));
        assert_eq!(
            error.to_string(),
            "SqlQuery additional_tables table 'extra' maps to missing node 'missing'"
        );

        let mut source = Node::new("missing".try_into().expect("valid fixture ID"), "S");
        source
            .transformations
            .push(Transformation::new("Trim", "g", "trim"));
        validate_nodes(&[source, node]).expect("a mapping to an existing node is valid");
    }

    #[test]
    fn an_unmatched_input_requires_an_enabled_split_upstream() {
        // `validate` answered OK and the executor failed with
        // `Node 'n0' has no split unmatched output for node 'N1'`.
        let mut source = Node::new("n0".try_into().expect("valid fixture ID"), "N0");
        let mut consumer = Node::new("n1".try_into().expect("valid fixture ID"), "N1");
        consumer.input_source =
            InputSource::NodeUnmatched("n0".try_into().expect("valid fixture ID"));
        let error = validate_nodes(&[source.clone(), consumer.clone()])
            .expect_err("an unmatched input needs an upstream split");
        assert!(matches!(
            error,
            PipelineValidationError::UnmatchedInputWithoutSplit { .. }
        ));
        assert_eq!(
            error.to_string(),
            "Node 'n1' reads the unmatched output of node 'n0', which has no enabled ConditionalSplit"
        );

        let split = Transformation::new("ConditionalSplit", "*", "");
        source.transformations.push(split);
        validate_nodes(&[source.clone(), consumer.clone()])
            .expect("a split provides the unmatched output");

        source.transformations[0].enabled = false;
        let error = validate_nodes(&[source, consumer])
            .expect_err("a disabled split provides no unmatched output");
        assert!(matches!(
            error,
            PipelineValidationError::UnmatchedInputWithoutSplit { .. }
        ));
    }

    fn join_node(id: &str, extra: Option<Transformation>) -> Node {
        let mut node = Node::new(id.try_into().expect("valid fixture ID"), id);
        let mut join = Transformation::new("Join", "*", "join");
        join.params = Some(std::collections::HashMap::from([
            ("join_type".to_string(), "inner".to_string()),
            ("left_on".to_string(), r#"["id"]"#.to_string()),
            ("right_on".to_string(), r#"["id"]"#.to_string()),
        ]));
        node.transformations.push(join);
        if let Some(extra) = extra {
            node.transformations.push(extra);
        }
        node
    }

    #[test]
    fn a_join_mixed_with_another_enabled_transformation_is_refused() {
        // The JSON and `.sg` loaders accept this shape, so the executor refused it after
        // `validate` had answered `[OK]`.
        let mut join = join_node(
            "joined",
            Some(Transformation::new("UpperCase", "name", "upper")),
        );
        join.join_source = Some(InputSource::Original);
        let error = validate_nodes(&[join]).expect_err("Join must be the only transformation");

        assert!(matches!(
            error,
            PipelineValidationError::MixedJoinTransformation { others: 1, .. }
        ));
        assert!(error
            .to_string()
            .contains("Join must be the only transformation"));
    }

    #[test]
    fn a_join_without_join_source_is_refused() {
        let error =
            validate_nodes(&[join_node("joined", None)]).expect_err("a Join needs a join_source");

        assert!(matches!(
            error,
            PipelineValidationError::MissingJoinSource { .. }
        ));
        assert!(error.to_string().contains("no join_source"));
    }

    #[test]
    fn a_star_column_is_refused_on_column_scoped_steps() {
        // `UpperCase` with `column = "*"` failed inside Polars, and `ToInt` published a column
        // literally named `*`, after `validate` had answered OK.
        let node_with = |type_name: &str, column: &str| {
            let mut node = Node::new("n1".try_into().expect("valid fixture ID"), "N");
            node.transformations
                .push(Transformation::new(type_name, column, "step"));
            node
        };

        for type_name in ["UpperCase", "ToInt", "Count", "RenameColumn"] {
            let error = validate_transformations(&[node_with(type_name, "*")])
                .expect_err("a column-scoped step needs a real column");
            assert!(
                error
                    .to_string()
                    .contains("'*' is the whole-row placeholder"),
                "{type_name}: {error}"
            );
        }

        for type_name in ["Filter", "ComputedColumn", "RemoveColumn"] {
            assert!(
                validate_transformations(&[node_with(type_name, "*")]).is_ok(),
                "{type_name} reads whole rows"
            );
        }
    }

    #[test]
    fn an_empty_custom_output_column_is_refused() {
        // The empty name reached the sink as `execution sink schema contains an empty column
        // name` (exit 4) after `validate` answered OK.
        let node_with_mode = |mode: seaglass_types::pipeline::transformation::OutputMode| {
            let mut node = Node::new("n1".try_into().expect("valid fixture ID"), "N");
            let mut transformation = Transformation::new("UpperCase", "name", "upper");
            transformation.output_mode = mode;
            node.transformations.push(transformation);
            node
        };

        for name in ["", "   "] {
            let error = validate_transformations(&[node_with_mode(
                seaglass_types::pipeline::transformation::OutputMode::CustomColumn(
                    name.to_string(),
                ),
            )])
            .expect_err("an empty custom column name cannot reach the sink");
            assert!(
                error
                    .to_string()
                    .contains("a custom column name must not be empty"),
                "{error}"
            );
        }

        assert!(validate_transformations(&[node_with_mode(
            seaglass_types::pipeline::transformation::OutputMode::CustomColumn(
                "upper_name".to_string()
            )
        )])
        .is_ok());
    }

    #[test]
    fn a_join_source_naming_a_missing_node_is_refused() {
        // The role preflight used to report `missing role facts for source node 'gone'` after
        // validation had passed.
        let mut node = join_node("joined", None);
        node.join_source = Some(InputSource::Node(
            "gone".try_into().expect("valid fixture ID"),
        ));

        let error = validate_nodes(&[node]).expect_err("a join source must name a node");

        assert!(matches!(
            error,
            PipelineValidationError::InputNodeNotFound(_)
        ));
        assert!(error.to_string().contains("gone"));
    }

    #[test]
    fn a_disabled_transformation_beside_a_join_is_allowed() {
        let mut disabled = Transformation::new("UpperCase", "name", "upper");
        disabled.enabled = false;
        let mut node = join_node("joined", Some(disabled));
        node.join_source = Some(InputSource::Original);

        assert!(validate_nodes(&[node]).is_ok());
    }

    #[test]
    fn conditional_split_is_checked_in_index_order() {
        let mut node = Node::new("split".try_into().expect("valid fixture ID"), "split");
        let mut upper = Transformation::new("UpperCase", "name", "upper");
        upper.index = 1;
        let mut split = Transformation::new("ConditionalSplit", "*", "split");
        split.index = 0;
        node.transformations.push(upper);
        node.transformations.push(split);

        let error = validate_nodes(&[node])
            .expect_err("the executor applies index 0 before index 1, so this split is not final");
        assert!(matches!(
            error,
            PipelineValidationError::ConditionalSplitNotLast { position: 0, .. }
        ));
    }

    #[test]
    fn conditional_split_must_be_the_final_enabled_transformation() {
        let mut node = Node::new("split".try_into().expect("valid fixture ID"), "split");
        node.transformations
            .push(Transformation::new("ConditionalSplit", "*", "split"));
        node.transformations
            .push(Transformation::new("UpperCase", "name", "upper"));
        let error = validate_nodes(&[node]).expect_err("a later step never runs after a split");
        assert!(matches!(
            error,
            PipelineValidationError::ConditionalSplitNotLast { position: 0, .. }
        ));

        let mut last = Node::new("split".try_into().expect("valid fixture ID"), "split");
        last.transformations
            .push(Transformation::new("UpperCase", "name", "upper"));
        last.transformations
            .push(Transformation::new("ConditionalSplit", "*", "split"));
        assert!(validate_nodes(&[last]).is_ok());

        // The rule names the final *enabled* transformation, so a disabled split ahead of a
        // later step is allowed: it never runs.
        let mut disabled = Node::new("split".try_into().expect("valid fixture ID"), "split");
        let mut split = Transformation::new("ConditionalSplit", "*", "split");
        split.enabled = false;
        disabled.transformations.push(split);
        disabled
            .transformations
            .push(Transformation::new("UpperCase", "name", "upper"));
        assert!(validate_nodes(&[disabled]).is_ok());
    }

    #[test]
    fn structured_parameter_values_are_parsed_before_execution() {
        // The parameter contracts check a value's type but not its contents, so these shapes
        // passed `validate` and failed the run.
        let shaped = |type_name: &str, params: &[(&str, &str)], enabled: bool| {
            let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
            let mut transformation = Transformation::new(type_name, "v", "");
            transformation.params = Some(
                params
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect(),
            );
            transformation.enabled = enabled;
            node.transformations.push(transformation);
            node
        };
        // The parameter shapes are checked by `validate_transformations`, which the CLI runs
        // after `validate_nodes`.
        let error_for = |type_name: &str, params: &[(&str, &str)]| {
            validate_transformations(&[shaped(type_name, params, true)])
                .expect_err("the malformed parameter must be refused")
                .to_string()
        };

        assert!(error_for(
            "ConditionalTransform",
            &[("condition", "x > 0"), ("transformation", "Sort"),]
        )
        .contains("cannot run inside ConditionalTransform"));
        assert!(error_for(
            "ConditionalTransform",
            &[
                ("condition", "x > 0"),
                ("transformation", "Round"),
                ("transform_params", r#"{"decimals":"bad"}"#),
            ]
        )
        .contains("decimals"));
        assert!(error_for("Aggregate", &[("aggregations", "not json")]).contains("aggregations"));
        assert!(
            error_for("GroupBy", &[("columns", "v"), ("aggregations", "[]")])
                .contains("aggregations")
        );
        assert!(error_for("Join", &[("left_on", "v")]).contains("JSON array"));
        // The executor refused these only when the join ran.
        assert!(error_for(
            "Join",
            &[("left_on", "[\"id\"]"), ("right_on", "[\"id\",\"k\"]")]
        )
        .contains("they must match"));
        // `*` is the placeholder of the transformation's `column` field, not a list entry.
        assert!(
            error_for("Join", &[("left_on", "[\"id\"]"), ("right_on", "[\"*\"]")])
                .contains("not a join key")
        );
        // Polars refused a repeated key only when the join ran.
        assert!(error_for(
            "Join",
            &[("left_on", "[\"id\"]"), ("right_on", "[\"id\",\"id\"]")]
        )
        .contains("listed more than once"));
        assert!(error_for("Join", &[("left_on", "[]"), ("right_on", "[]")])
            .contains("at least one join key column"));
        assert!(
            error_for("Join", &[("left_on", "[\" \"]"), ("right_on", "[\"id\"]")])
                .contains("must not be blank")
        );
        // A cross join ignores its key lists, so a mismatch is not an error there.
        assert!(validate_transformations(&[shaped(
            "Join",
            &[
                ("join_type", "cross"),
                ("left_on", "[\"id\"]"),
                ("right_on", "[\"id\",\"k\"]"),
            ],
            true,
        )])
        .is_ok());
        // The query itself must plan, so the assertion below reaches `additional_tables`.
        assert!(error_for(
            "SqlQuery",
            &[
                ("query", "SELECT v FROM input"),
                ("additional_tables", "nope")
            ]
        )
        .contains("additional_tables"));
        assert!(
            error_for("Export", &[("output_path", "x.csv"), ("format", "yaml")]).contains("format")
        );
        assert!(error_for(
            "Export",
            &[
                ("output_path", "x.csv"),
                ("format", "csv"),
                ("csv_delimiter", "comma"),
                ("overwrite", "maybe"),
            ]
        )
        .contains("overwrite"));
        // XML parses as a pipeline format but the executor cannot export it.
        assert!(
            error_for("Export", &[("output_path", "x.xml"), ("format", "xml")])
                .contains("does not write XML")
        );
        for supported in [
            "csv", "json", "parquet", "arrow", "ipc", "feather", "excel", "xlsx", "xls",
        ] {
            assert!(
                validate_transformations(&[shaped(
                    "Export",
                    &[("output_path", "x.xlsx"), ("format", supported)],
                    true
                )])
                .is_ok(),
                "{supported} should be accepted"
            );
        }
        assert!(error_for("RenameColumn", &[("new_name", " ")]).contains("new_name"));
        // Both read `other_column` as a column name; an empty one failed at collection and
        // `*` expanded as a wildcard.
        // A created column named `*` would be unusable: the placeholder rules refuse it in
        // every column field and list.
        assert!(error_for(
            "ComputedColumn",
            &[("expression", "id + 1"), ("output_column", "*")],
        )
        .contains("whole-row placeholder"));
        assert!(error_for("RenameColumn", &[("new_name", "*")]).contains("whole-row placeholder"));
        let mut custom = shaped("UpperCase", &[("value", "x")], false);
        custom.transformations[0].output_mode =
            seaglass_types::pipeline::transformation::OutputMode::CustomColumn("*".to_string());
        let error =
            validate_transformations(&[custom]).expect_err("a star custom column is refused");
        assert!(
            error.to_string().contains("whole-row placeholder"),
            "{error}"
        );
        for type_name in ["DateDiff", "Concatenate"] {
            assert!(error_for(type_name, &[("other_column", " ")]).contains("must name a column"));
            assert!(
                error_for(type_name, &[("other_column", "*")]).contains("whole-row placeholder")
            );
        }
        assert!(error_for("ConditionalSplit", &[("condition", "v >")]).contains("condition"));
        // A malformed predicate, SQL statement, or keep strategy used to pass `validate` and
        // fail the run.
        assert!(error_for(
            "ConditionalReplace",
            &[("condition", "v >"), ("if_true", "x"), ("if_false", "y"),]
        )
        .contains("condition"));
        assert!(error_for("SqlQuery", &[("query", "SELEC v")]).contains("query"));
        // Expressions are translated, so the executor's function, regex, and arithmetic guards
        // run at load instead of at expression build (exit 4).
        for type_name in ["ComputedColumn", "ValueMapExpr"] {
            assert!(error_for(
                type_name,
                &[("expression", "no_such_fn(id)"), ("output_column", "x")],
            )
            .contains("Unknown function"));
        }
        assert!(error_for(
            "ComputedColumn",
            &[("expression", "g MATCHES '('"), ("output_column", "x")],
        )
        .contains("Invalid regex pattern"));
        assert!(error_for(
            "ComputedColumn",
            &[("expression", "id / 0"), ("output_column", "x")],
        )
        .contains("Division by zero"));
        assert!(validate_transformations(&[shaped(
            "ComputedColumn",
            &[("expression", "id + 1"), ("output_column", "x")],
            true,
        )])
        .is_ok());
        assert!(error_for(
            "SqlQuery",
            &[("query", "SELECT v FROM input"), ("table_name", " ")]
        )
        .contains("table_name"));
        // The mapping registers after the node input, so a shared name silently replaced it.
        assert!(error_for(
            "SqlQuery",
            &[
                ("query", "SELECT v FROM input"),
                ("table_name", "src"),
                ("additional_tables", r#"{"src":"r"}"#),
            ]
        )
        .contains("also mapped in additional_tables"));
        assert!(error_for(
            "Join",
            &[
                ("left_on", "[\"id\"]"),
                ("right_on", "[\"id\"]"),
                ("suffix", ""),
            ]
        )
        .contains("suffix"));
        assert!(error_for(
            "ComputedColumn",
            &[("expression", "v +"), ("output_column", "o")]
        )
        .contains("expression"));
        assert!(error_for(
            "ComputedColumn",
            &[("expression", "v"), ("output_column", " ")]
        )
        .contains("output_column"));
        assert!(
            error_for("Sort", &[("columns", "v"), ("nulls_last", "maybe")]).contains("nulls_last")
        );
        assert!(error_for("Sort", &[("by", "v")]).contains("descending"));
        assert!(error_for("Deduplicate", &[("columns", "v"), ("keep", "middle")]).contains("keep"));
        // An empty list would remove or reorder nothing and read as a successful step.
        assert!(error_for("RemoveColumn", &[("columns", "")]).contains("at least one column"));
        assert!(
            error_for("ReorderColumns", &[("column_order", " ")]).contains("at least one column")
        );
        assert!(error_for("Round", &[("decimals", "11")]).contains("through 10"));
        assert!(error_for("Round", &[("decimals", "abc")]).contains("through 10"));
        assert!(
            error_for("Export", &[("output_path", "x.csv"), ("max_rows", "abc")])
                .contains("max_rows")
        );

        // A disabled transformation is skipped, as at execution.
        assert!(validate_transformations(&[shaped(
            "Aggregate",
            &[("aggregations", "not json")],
            false
        )])
        .is_ok());
    }

    #[test]
    fn a_rule_scope_is_checked_at_load_time() {
        let node_with = |expression: &str, scope: Option<&str>| {
            let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
            let mut validation =
                seaglass_types::pipeline::validation_item::Validation::new("r", expression, "bad");
            validation.mode = seaglass_types::validation::ValidationMode::Collect;
            validation.where_clause = scope.map(str::to_string);
            node.validations.push(validation);
            node
        };

        let error = validate_nodes(&[node_with(
            "SUM(amount) GROUP BY dept > 100",
            Some("dept = 'a'"),
        )])
        .expect_err("a GROUP BY rule cannot be scoped");
        assert!(
            error
                .to_string()
                .contains("not supported on GROUP BY rules"),
            "{error}"
        );

        let error = validate_nodes(&[node_with("amount > 0", Some("id >"))])
            .expect_err("a scope that does not parse is refused");
        assert!(
            matches!(error, PipelineValidationError::InvalidExpression(_)),
            "{error}"
        );

        assert!(validate_nodes(&[node_with("amount > 0", Some("dept = 'a'"))]).is_ok());
        assert!(validate_nodes(&[node_with("SUM(amount) GROUP BY dept > 100", None)]).is_ok());
        // A bare aggregate rule keeps its scope: only the GROUP BY form refuses one.
        assert!(validate_nodes(&[node_with("SUM(amount) > 100", Some("dept = 'a'"))]).is_ok());
    }

    #[test]
    fn a_malformed_aggregate_rule_is_refused_at_load_time() {
        let node_with = |expression: &str| {
            let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
            let mut validation =
                seaglass_types::pipeline::validation_item::Validation::new("r", expression, "bad");
            validation.mode = seaglass_types::validation::ValidationMode::Collect;
            node.validations.push(validation);
            node
        };

        let error = validate_nodes(&[node_with("SUM(amount) GROUP BY > 100")])
            .expect_err("a GROUP BY without a column is refused");
        assert!(matches!(
            error,
            PipelineValidationError::InvalidExpression(_)
        ));
        assert!(error.to_string().contains("GROUP BY requires"), "{error}");

        for expression in [
            "SUM(amount) GROUP BY dept > 100",
            "SUM(amount) GROUP BY dept",
            "SUM(amount) GROUP BY dept = SUM(amount) GROUP BY other",
            "SUM(amount) > 100",
            "amount > 0",
        ] {
            assert!(
                validate_nodes(&[node_with(expression)]).is_ok(),
                "{expression}"
            );
        }
    }

    #[test]
    fn a_filter_without_a_predicate_is_refused() {
        let filter_node = |params: Option<&str>, top_level: Option<&str>| {
            let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
            let mut filter = Transformation::new("Filter", "*", "keep rows");
            filter.params = params.map(|clause| {
                std::collections::HashMap::from([("where_clause".to_string(), clause.to_string())])
            });
            filter.where_clause = top_level.map(str::to_string);
            node.transformations.push(filter);
            node
        };

        // The predicate must parse, not just exist: `validate` accepted `/foo/` and the run
        // then failed at execution.
        for clause in ["/foo/", "id >"] {
            let error = validate_nodes(&[filter_node(None, Some(clause))])
                .expect_err("an unparsable predicate is refused at load time");
            assert!(
                matches!(error, PipelineValidationError::InvalidExpression(_)),
                "{clause}: {error}"
            );
            assert!(error.to_string().contains(clause), "{clause}: {error}");
        }

        let error = validate_nodes(&[filter_node(None, None)])
            .expect_err("a Filter with no predicate keeps or drops nothing");
        assert!(matches!(
            error,
            PipelineValidationError::FilterHasNoPredicate { position: 0, .. }
        ));
        assert!(error.to_string().contains("where_clause"));

        assert!(validate_nodes(&[filter_node(Some("id > 0"), None)]).is_ok());
        assert!(validate_nodes(&[filter_node(None, Some("id > 0"))]).is_ok());

        // The executor also reads `params.condition` (backward compatibility).
        let mut conditioned = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
        let mut filter = Transformation::new("Filter", "", "keep rows");
        filter.params = Some(std::collections::HashMap::from([(
            "condition".to_string(),
            "id > 0".to_string(),
        )]));
        conditioned.transformations.push(filter);
        assert!(validate_nodes(&[conditioned]).is_ok());

        let mut both_params = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
        let mut filter = Transformation::new("Filter", "", "keep rows");
        filter.params = Some(std::collections::HashMap::from([
            ("condition".to_string(), "id > 0".to_string()),
            ("where_clause".to_string(), "id > 1".to_string()),
        ]));
        both_params.transformations.push(filter);
        let error = validate_nodes(&[both_params]).expect_err("both param spellings conflict");
        assert!(matches!(
            error,
            PipelineValidationError::InvalidTransformationParameter { .. }
        ));
        assert!(error.to_string().contains("cannot be combined"), "{error}");

        let error = validate_nodes(&[filter_node(Some("id > 1"), Some("id > 0"))])
            .expect_err("a top-level and params predicate conflict");
        assert!(matches!(
            error,
            PipelineValidationError::InvalidTransformationParameter { .. }
        ));
        assert!(
            error
                .to_string()
                .contains("params.condition or params.where_clause"),
            "{error}"
        );

        assert!(
            validate_nodes(&[filter_node(Some("   "), None)]).is_err(),
            "a blank clause is no predicate"
        );
    }

    #[test]
    fn enabled_validations_need_an_expression() {
        // Both shapes failed at execution (`Validation 'r' is enabled but missing an
        // expression`), so `validate` answered `[OK]` for a pipeline that could not run.
        let with_rule = |expression: Option<&str>, enabled: bool| {
            let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
            let mut rule =
                seaglass_types::pipeline::validation_item::Validation::new("r", "id > 0", "x");
            rule.expression = expression.map(str::to_string);
            rule.enabled = enabled;
            node.validations.push(rule);
            node
        };

        let missing = validate_nodes(&[with_rule(None, true)])
            .expect_err("an enabled rule needs an expression");
        assert!(matches!(
            missing,
            PipelineValidationError::MissingValidationExpression { .. }
        ));
        assert!(missing.to_string().contains("missing an expression"));

        let blank = validate_nodes(&[with_rule(Some("  "), true)])
            .expect_err("an enabled rule needs a non-blank expression");
        assert!(matches!(
            blank,
            PipelineValidationError::EmptyValidationExpression { .. }
        ));
        assert!(blank.to_string().contains("has an empty expression"));

        assert!(
            validate_nodes(&[with_rule(None, false)]).is_ok(),
            "a disabled rule is skipped"
        );
        assert!(validate_nodes(&[with_rule(Some("id > 0"), true)]).is_ok());
    }

    #[test]
    fn data_operations_allow_empty_column_shape() {
        let transformation = Transformation::new("Filter", "", "filter rows by params");

        assert!(transformation_column_shape_is_valid(&transformation));
    }

    #[test]
    fn every_registered_column_scoped_transformation_refuses_a_blank_or_star_column() {
        // The column-shape and `*` checks must cover the whole registry, including steps added
        // later: a blank column failed the run, and `*` either failed inside Polars or published
        // a column named `*`.
        let registry = seaglass_transformations::registry::list_transformations()
            .expect("the registry lists its transformations");

        for metadata in registry {
            let name = metadata.name.as_str();
            if WHOLE_ROW_TRANSFORMATIONS.contains(&name) {
                continue;
            }
            for column in ["", "   "] {
                let node = {
                    let mut node = Node::new("n1".try_into().expect("valid fixture ID"), "N");
                    node.transformations
                        .push(Transformation::new(name, column, "step"));
                    node
                };
                let error = validate_transformations(&[node])
                    .expect_err("a column-scoped step needs a real column");
                assert!(
                    error.to_string().contains("requires a non-empty column"),
                    "{name} with {column:?}: {error}"
                );
            }

            let node = {
                let mut node = Node::new("n1".try_into().expect("valid fixture ID"), "N");
                node.transformations
                    .push(Transformation::new(name, "*", "step"));
                node
            };
            let error =
                validate_transformations(&[node]).expect_err("a column-scoped step rejects '*'");
            assert!(
                error
                    .to_string()
                    .contains("'*' is the whole-row placeholder"),
                "{name}: {error}"
            );
        }
    }

    #[test]
    fn aggregate_column_operations_reject_empty_column_shape() {
        // `Sum`, `Count`, `Average`, `Min`, and `Max` reshape the frame but read a column, so
        // an empty one failed the run with `unable to find column ""`.
        for type_name in ["Sum", "Count", "Average", "Min", "Max"] {
            let transformation = Transformation::new(type_name, "", "aggregate a column");
            assert!(
                !transformation_column_shape_is_valid(&transformation),
                "{type_name} needs a source column"
            );
        }
    }

    #[test]
    fn column_operations_reject_empty_column_shape() {
        let transformation = Transformation::new("Trim", "", "trim needs target column");

        assert!(!transformation_column_shape_is_valid(&transformation));
    }

    #[test]
    fn empty_column_operation_fails_closed_without_panic() {
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
        node.transformations
            .push(Transformation::new("Trim", "", "trim needs target column"));

        let error = validate_transformations(&[node])
            .expect_err("empty column operation should return validation error");

        assert!(matches!(
            error,
            PipelineValidationError::ColumnValidation(_)
        ));
        assert!(error.to_string().contains("requires a non-empty column"));
    }

    #[test]
    fn semantic_required_params_accept_complete_replace_transform() {
        let mut transformation = Transformation::new("Replace", "name", "replace text");
        transformation.set_param("from".to_string(), "old".to_string());
        transformation.set_param("to".to_string(), "new".to_string());

        validate_transformation_params(&transformation)
            .expect("complete semantic params should pass validation");
    }

    #[test]
    fn semantic_required_params_reject_missing_concatenate_param() {
        let transformation = Transformation::new("Concatenate", "name", "join columns");

        let error = validate_transformation_params(&transformation)
            .expect_err("missing semantic params should fail validation");

        assert!(matches!(error, PipelineValidationError::MissingField(_)));
        assert!(error.to_string().contains("Missing parameters"));
    }

    #[test]
    fn executor_managed_transforms_do_not_require_registry_membership() {
        let mut node = Node::new(("split").try_into().expect("valid fixture ID"), "Split");
        let mut split = Transformation::new("ConditionalSplit", "*", "executor-managed split");
        split.set_param("condition".to_string(), "v > 0".to_string());
        node.transformations.push(split);

        validate_transformations(&[node])
            .expect("executor-managed transformations should bypass registry membership checks");
    }

    #[test]
    fn injected_builtin_validation_matches_default_wrapper() {
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
        let mut transformation = Transformation::new("Replace", "name", "replace text");
        transformation.set_param("from".to_string(), "old".to_string());
        transformation.set_param("to".to_string(), "new".to_string());
        node.transformations.push(transformation);
        let semantics = BuiltinTransformationSemantics::new();

        validate_transformations(&[node.clone()])
            .expect("default validation should accept complete transform");
        validate_transformations_with_semantics(&[node], &semantics)
            .expect("injected built-in validation should accept complete transform");
    }

    #[test]
    fn rejecting_semantics_provider_fails_closed_in_validation() {
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
        node.transformations
            .push(Transformation::new("Trim", "name", "trim text"));
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                seaglass_types::parsed::TransformationType::Trim,
            );

        let error = validate_transformations_with_semantics(&[node], &semantics)
            .expect_err("missing injected semantics should fail validation");

        assert!(matches!(
            error,
            PipelineValidationError::ValidationPrerequisite(_)
        ));
        assert!(error
            .to_string()
            .contains("missing transformation semantics"));
    }
}
