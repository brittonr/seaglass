fn split_condition_fact_from_record(record: &serde_json::Value) -> Option<TextFact> {
    let params = record.get(FIELD_PARAMS)?.as_object()?;
    params
        .get(FIELD_WHERE_CLAUSE)
        .or_else(|| params.get(FIELD_CONDITION))
        .map(text_fact_from_value)
}

fn split_condition_fields_from_record(record: &serde_json::Value) -> SplitConditionFields {
    let Some(params) = record.get(FIELD_PARAMS).and_then(serde_json::Value::as_object) else {
        return SplitConditionFields::default();
    };
    SplitConditionFields {
        has_where_clause: params.contains_key(FIELD_WHERE_CLAUSE),
        has_condition: params.contains_key(FIELD_CONDITION),
    }
}

fn filter_predicate_fact_from_record(record: &serde_json::Value) -> Option<TextFact> {
    record
        .get(FIELD_WHERE_CLAUSE)
        .or_else(|| {
            record
                .get(FIELD_PARAMS)
                .and_then(serde_json::Value::as_object)
                .and_then(|params| params.get(FIELD_WHERE_CLAUSE))
        })
        .or_else(|| {
            record
                .get(FIELD_PARAMS)
                .and_then(serde_json::Value::as_object)
                .and_then(|params| params.get(FIELD_CONDITION))
        })
        .map(text_fact_from_value)
}

fn filter_predicate_fields_from_record(record: &serde_json::Value) -> FilterPredicateFields {
    let params = record.get(FIELD_PARAMS).and_then(serde_json::Value::as_object);
    FilterPredicateFields {
        has_top_level_where_clause: record.get(FIELD_WHERE_CLAUSE).is_some(),
        has_params_where_clause: params
            .is_some_and(|params| params.contains_key(FIELD_WHERE_CLAUSE)),
        has_params_condition: params.is_some_and(|params| params.contains_key(FIELD_CONDITION)),
    }
}

fn join_params_fact_from_record(record: &serde_json::Value) -> JoinParamsFact {
    let Some(params) = record.get(FIELD_PARAMS).and_then(serde_json::Value::as_object) else {
        return JoinParamsFact::default();
    };
    JoinParamsFact {
        join_type: params.get(FIELD_JOIN_TYPE).map(text_fact_from_value),
        left_on: params.get(FIELD_LEFT_ON).map(column_list_fact_from_value),
        right_on: params.get(FIELD_RIGHT_ON).map(column_list_fact_from_value),
        suffix: params.get(FIELD_SUFFIX).map(text_fact_from_value),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn column_list_fact_from_value(value: &serde_json::Value) -> ColumnListFact {
    let Some(text) = value.as_str() else {
        return ColumnListFact::WrongType(value_type_name(value).to_string());
    };
    if text.len() > MAX_JOIN_COLUMN_LIST_JSON_BYTES {
        return ColumnListFact::InvalidJson(format!(
            "JSON string exceeds {MAX_JOIN_COLUMN_LIST_JSON_BYTES} byte limit"
        ));
    }
    serde_json::from_str::<Vec<String>>(text)
        .map(ColumnListFact::Columns)
        .unwrap_or_else(|error| ColumnListFact::InvalidJson(error.to_string()))
}

fn validation_semantics_from_records(node: &serde_json::Value) -> Vec<ValidationSemanticFact> {
    match node.get(FIELD_VALIDATIONS).and_then(serde_json::Value::as_array) {
        Some(records) => records
            .iter()
            .enumerate()
            .map(|(position, record)| validation_semantic_fact_from_record(position, record))
            .collect(),
        None => Vec::new(),
    }
}

fn pipeline_state_machine_fact_from_value(value: &serde_json::Value) -> Option<PipelineStateMachineFact> {
    let state_machine = value.get(FIELD_STATE_MACHINE)?;
    let node_traces = match state_machine
        .get(FIELD_NODE_TRACES)
        .and_then(serde_json::Value::as_array)
    {
        Some(records) => records
            .iter()
            .map(node_state_trace_fact_from_value)
            .collect(),
        None => Vec::new(),
    };

    Some(PipelineStateMachineFact { node_traces })
}

fn node_state_trace_fact_from_value(record: &serde_json::Value) -> NodeStateTraceFact {
    NodeStateTraceFact {
        node_id: string_field(record, FIELD_NODE_ID)
            .unwrap_or(NODE_ID_UNKNOWN)
            .to_string(),
        initial: string_field(record, FIELD_INITIAL)
            .unwrap_or(STATE_IDLE)
            .to_string(),
        final_state: string_field(record, FIELD_FINAL_STATE).map(str::to_string),
        transitions: state_transition_facts_from_record(record),
    }
}

fn state_transition_facts_from_record(record: &serde_json::Value) -> Vec<StateTransitionFact> {
    match record.get(FIELD_TRANSITIONS).and_then(serde_json::Value::as_array) {
        Some(records) => records
            .iter()
            .enumerate()
            .map(|(position, transition)| state_transition_fact_from_value(position, transition))
            .collect(),
        None => Vec::new(),
    }
}

fn state_transition_fact_from_value(position: usize, record: &serde_json::Value) -> StateTransitionFact {
    StateTransitionFact {
        position,
        from: string_field(record, FIELD_FROM)
            .unwrap_or_default()
            .to_string(),
        to: string_field(record, FIELD_TO)
            .unwrap_or_default()
            .to_string(),
        event: string_field(record, FIELD_EVENT)
            .unwrap_or_default()
            .to_string(),
        message: optional_text_fact(record, FIELD_MESSAGE),
        dirty: bool_field(record, FIELD_DIRTY),
        has_input_hash: record.get(FIELD_INPUT_HASH).is_some(),
        has_output_hash: record.get(FIELD_OUTPUT_HASH).is_some(),
    }
}

fn validation_semantic_fact_from_record(position: usize, record: &serde_json::Value) -> ValidationSemanticFact {
    ValidationSemanticFact {
        position,
        name: optional_text_fact(record, FIELD_NAME),
        color: optional_text_fact(record, FIELD_COLOR),
        tags: tag_facts_from_record(record),
    }
}

fn optional_text_fact(record: &serde_json::Value, field: &str) -> Option<TextFact> {
    let value = record.get(field)?;
    Some(text_fact_from_value(value))
}

fn bool_field(value: &serde_json::Value, field: &str) -> Option<bool> {
    value.get(field).and_then(serde_json::Value::as_bool)
}

fn tag_facts_from_record(record: &serde_json::Value) -> Vec<TagFact> {
    match record.get(FIELD_TAGS).and_then(serde_json::Value::as_array) {
        Some(tags) => tags
            .iter()
            .enumerate()
            .map(|(position, value)| TagFact {
                position,
                value: text_fact_from_value(value),
            })
            .collect(),
        None => Vec::new(),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn text_fact_from_value(value: &serde_json::Value) -> TextFact {
    match value.as_str() {
        Some(text) => TextFact::String(text.to_string()),
        None => TextFact::WrongType(value_type_name(value).to_string()),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn index_value_from_json(value: &serde_json::Value) -> IndexValue {
    if let Some(integer) = value.as_i64() {
        return IndexValue::Integer(integer);
    }
    if let Some(unsigned) = value.as_u64() {
        return match i64::try_from(unsigned) {
            Ok(integer) => IndexValue::Integer(integer),
            Err(_) => IndexValue::WrongType(unsigned.to_string()),
        };
    }
    if let Some(number) = value.as_f64() {
        if number.fract() == INTEGER_FRACTION {
            return match serde_json::Number::from_f64(number)
                .and_then(|number| number.as_i64().map(IndexValue::Integer))
            {
                Some(value) => value,
                None => IndexValue::WrongType(number.to_string()),
            };
        }
        return IndexValue::NonInteger(number.to_string());
    }
    IndexValue::WrongType(value_type_name(value).to_string())
}

const fn value_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}
