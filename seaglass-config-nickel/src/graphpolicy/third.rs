pub fn pipeline_graph_facts_from_value(value: &serde_json::Value) -> PipelineGraphFacts {
    let nodes = match value.get("pipeline").and_then(serde_json::Value::as_array) {
        Some(nodes) => nodes.iter().map(node_fact_from_value).collect(),
        None => Vec::new(),
    };
    let sinks = sink_intents_from_value(value);
    let state_machine = pipeline_state_machine_fact_from_value(value);

    PipelineGraphFacts {
        nodes,
        sinks,
        state_machine,
    }
}

pub fn validate_pipeline_graph_facts(facts: &PipelineGraphFacts) -> PipelineGraphValidation {
    let policy = TransformNamePolicy::strict_builtin();
    validate_pipeline_graph_facts_with_policy(facts, &policy)
}

pub fn validate_pipeline_graph_facts_with_policy(
    facts: &PipelineGraphFacts,
    name_policy: &TransformNamePolicy,
) -> PipelineGraphValidation {
    let mut violations = Vec::new();
    validate_node_ids(facts, &mut violations);
    validate_references(facts, &mut violations);
    validate_sink_intents(facts, &mut violations);
    validate_ordering_indices(facts, &mut violations);
    validate_semantic_facts(facts, name_policy, &mut violations);
    validate_state_machine(facts, &mut violations);

    PipelineGraphValidation { violations }
}

pub fn validate_pipeline_graph_value(value: &serde_json::Value) -> PipelineGraphValidation {
    let policy = TransformNamePolicy::strict_builtin();
    validate_pipeline_graph_value_with_policy(value, &policy)
}

pub fn validate_pipeline_graph_value_with_policy(
    value: &serde_json::Value,
    name_policy: &TransformNamePolicy,
) -> PipelineGraphValidation {
    let facts = pipeline_graph_facts_from_value(value);
    validate_pipeline_graph_facts_with_policy(&facts, name_policy)
}

pub fn format_pipeline_graph_violations(violations: &[PipelineGraphViolation]) -> String {
    violations
        .iter()
        .map(|violation| violation.message.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

fn node_fact_from_value(node: &serde_json::Value) -> NodeGraphFact {
    NodeGraphFact {
        id: string_field(node, FIELD_ID)
            .unwrap_or(NODE_ID_UNKNOWN)
            .to_string(),
        input_source: source_fact_from_value(node.get(FIELD_INPUT_SOURCE)),
        join_source: source_fact_from_value(node.get(FIELD_JOIN_SOURCE)),
        transformation_indices: ordering_indices_from_records(node, FIELD_TRANSFORMATIONS),
        validation_indices: ordering_indices_from_records(node, FIELD_VALIDATIONS),
        transformations: transformation_semantics_from_records(node),
        validations: validation_semantics_from_records(node),
    }
}
fn source_fact_from_value(value: Option<&serde_json::Value>) -> Option<SourceGraphFact> {
    match value? {
        serde_json::Value::String(source) => Some(match source.as_str() {
            BUILTIN_INPUT_ORIGINAL | "Original" => SourceGraphFact::Original,
            BUILTIN_INPUT_FILE | "File" => SourceGraphFact::File,
            other => match other.strip_suffix(UNMATCHED_SUFFIX) {
                Some(id) => SourceGraphFact::NodeUnmatched(id.to_string()),
                None => SourceGraphFact::Node(other.to_string()),
            },
        }),
        serde_json::Value::Object(record) if record.len() == 1 => match record.iter().next()? {
            (key, serde_json::Value::String(id)) if key == "Node" => Some(SourceGraphFact::Node(id.clone())),
            (key, serde_json::Value::String(id)) if key == "NodeUnmatched" => Some(SourceGraphFact::NodeUnmatched(id.clone())),
            (key, _) if key == "Original" => Some(SourceGraphFact::Original),
            (key, _) if key == "File" => Some(SourceGraphFact::File),
            _ => None,
        },
        _ => None,
    }
}


fn string_field<'a>(value: &'a serde_json::Value, field: &str) -> Option<&'a str> {
    value.get(field).and_then(serde_json::Value::as_str)
}

fn sink_intents_from_value(value: &serde_json::Value) -> Vec<SinkIntentFact> {
    match value.get(FIELD_SINKS).and_then(serde_json::Value::as_array) {
        Some(records) => records
            .iter()
            .enumerate()
            .map(|(position, record)| sink_intent_fact_from_record(position, record))
            .collect(),
        None => Vec::new(),
    }
}

fn sink_intent_fact_from_record(position: usize, record: &serde_json::Value) -> SinkIntentFact {
    SinkIntentFact {
        id: string_field(record, FIELD_ID)
            .map(str::to_string)
            .unwrap_or_else(|| format!("sink[{position}]")),
        node_id: string_field(record, FIELD_NODE_ID).map(str::to_string),
        role_metadata: sink_role_metadata_from_record(record),
    }
}

fn sink_role_metadata_from_record(record: &serde_json::Value) -> Option<SinkRoleMetadataFact> {
    let metadata = record.get(FIELD_ROLE_METADATA)?;
    Some(SinkRoleMetadataFact {
        role: string_field(metadata, FIELD_ROLE).map(str::to_string),
        provider: string_field(metadata, FIELD_PROVIDER).map(str::to_string),
        authority: string_field(metadata, FIELD_AUTHORITY).map(str::to_string),
        accepted_schema_columns: accepted_schema_columns_from_metadata(metadata),
        compatibility_node_id: string_field(metadata, FIELD_COMPATIBILITY_NODE_ID)
            .map(str::to_string),
        output_policy: string_field(metadata, FIELD_OUTPUT_POLICY).map(str::to_string),
    })
}

fn accepted_schema_columns_from_metadata(metadata: &serde_json::Value) -> Vec<String> {
    metadata
        .get(FIELD_ACCEPTED_SCHEMA)
        .and_then(|schema| schema.get(FIELD_COLUMNS))
        .and_then(serde_json::Value::as_array)
        .map(|columns| {
            columns
                .iter()
                .filter_map(|column| string_field(column, FIELD_NAME).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn ordering_indices_from_records(node: &serde_json::Value, field: &str) -> Vec<OrderingIndexFact> {
    match node.get(field).and_then(serde_json::Value::as_array) {
        Some(records) => records
            .iter()
            .enumerate()
            .filter_map(|(position, record)| ordering_index_from_record(position, record))
            .collect(),
        None => Vec::new(),
    }
}

fn ordering_index_from_record(position: usize, record: &serde_json::Value) -> Option<OrderingIndexFact> {
    let value = record.get(FIELD_INDEX)?;
    Some(OrderingIndexFact {
        position,
        value: index_value_from_json(value),
    })
}

fn transformation_semantics_from_records(node: &serde_json::Value) -> Vec<TransformationSemanticFact> {
    match node.get(FIELD_TRANSFORMATIONS).and_then(serde_json::Value::as_array) {
        Some(records) => records
            .iter()
            .enumerate()
            .map(|(position, record)| transformation_semantic_fact_from_record(position, record))
            .collect(),
        None => Vec::new(),
    }
}

fn transformation_semantic_fact_from_record(
    position: usize,
    record: &serde_json::Value,
) -> TransformationSemanticFact {
    TransformationSemanticFact {
        position,
        type_name: string_field(record, FIELD_TYPE).map(str::to_string),
        output_mode: output_mode_fact_from_record(record),
        enabled: bool_field(record, FIELD_ENABLED).unwrap_or(true),
        split_condition: split_condition_fact_from_record(record),
        split_condition_fields: split_condition_fields_from_record(record),
        filter_predicate: filter_predicate_fact_from_record(record),
        filter_predicate_fields: filter_predicate_fields_from_record(record),
        top_level_where_clause: record.get(FIELD_WHERE_CLAUSE).map(text_fact_from_value),
        join_params: join_params_fact_from_record(record),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn output_mode_fact_from_record(record: &serde_json::Value) -> Option<OutputModeFact> {
    let output_mode = record.get(FIELD_OUTPUT_MODE)?;
    if let Some(text) = output_mode.as_str() {
        return Some(OutputModeFact::String(text.to_string()));
    }
    let Some(object) = output_mode.as_object() else {
        return Some(OutputModeFact::WrongType(
            value_type_name(output_mode).to_string(),
        ));
    };
    match object.get(FIELD_CUSTOM_COLUMN) {
        Some(value) => value
            .as_str()
            .map(|text| OutputModeFact::CustomColumn(text.to_string()))
            .or_else(|| {
                Some(OutputModeFact::WrongType(
                    value_type_name(value).to_string(),
                ))
            }),
        None => Some(OutputModeFact::MissingCustomColumn),
    }
}
