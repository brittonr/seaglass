#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_join_key_lists(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    validate_join_key_list(
        node,
        transformation,
        FIELD_LEFT_ON,
        transformation.join_params.left_on.as_ref(),
        violations,
    );
    validate_join_key_list(
        node,
        transformation,
        FIELD_RIGHT_ON,
        transformation.join_params.right_on.as_ref(),
        violations,
    );
    validate_join_key_list_pair(node, transformation, violations);
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_join_key_list(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    field: &str,
    list: Option<&ColumnListFact>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match list {
        Some(ColumnListFact::Columns(columns)) if !join_columns_have_valid_shape(columns) => {
            violations.push(violation(
                PipelineGraphViolationKind::InvalidJoinParameters,
                &node.id,
                FIELD_TRANSFORMATIONS,
                format!(
                    "node '{}' Join transformations[{}].params.{field} must be a non-empty JSON string array with at most {MAX_JOIN_KEYS} non-empty columns; got {} column(s)",
                    node.id,
                    transformation.position,
                    columns.len()
                ),
            ));
        }
        Some(ColumnListFact::Columns(columns)) if !join_columns_are_unique(columns) => {
            let duplicate = first_duplicate_join_column(columns).unwrap_or("<unknown>");
            violations.push(violation(
                PipelineGraphViolationKind::InvalidJoinParameters,
                &node.id,
                FIELD_TRANSFORMATIONS,
                format!(
                    "node '{}' Join transformations[{}].params.{field} must not repeat column '{duplicate}'",
                    node.id, transformation.position
                ),
            ));
        }
        Some(ColumnListFact::Columns(_)) => {}
        Some(ColumnListFact::InvalidJson(error)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.{field} must be a JSON string array: {error}",
                node.id, transformation.position
            ),
        )),
        Some(ColumnListFact::WrongType(kind)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.{field} must be a string, got {kind}",
                node.id, transformation.position
            ),
        )),
        None => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.{field} is required unless join_type is cross",
                node.id, transformation.position
            ),
        )),
    }
}

fn join_columns_are_valid(columns: &[String]) -> bool {
    join_columns_have_valid_shape(columns) && join_columns_are_unique(columns)
}

fn join_columns_have_valid_shape(columns: &[String]) -> bool {
    !columns.is_empty()
        && columns.len() <= MAX_JOIN_KEYS
        && columns.iter().all(|column| !column.trim().is_empty())
}

fn join_columns_are_unique(columns: &[String]) -> bool {
    first_duplicate_join_column(columns).is_none()
}

fn first_duplicate_join_column(columns: &[String]) -> Option<&str> {
    let mut seen = std::collections::BTreeSet::new();
    for column in columns {
        if seen.insert(column.as_str()) {
            continue;
        }
        return Some(column.as_str());
    }
    None
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_join_key_list_pair(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(ColumnListFact::Columns(left_on)) = &transformation.join_params.left_on else {
        return;
    };
    let Some(ColumnListFact::Columns(right_on)) = &transformation.join_params.right_on else {
        return;
    };
    if !join_columns_are_valid(left_on) || !join_columns_are_valid(right_on) {
        return;
    }
    if left_on.len() == right_on.len() {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::InvalidJoinParameters,
        &node.id,
        FIELD_TRANSFORMATIONS,
        format!(
            "node '{}' Join transformations[{}] left_on has {} keys but right_on has {} keys",
            node.id,
            transformation.position,
            left_on.len(),
            right_on.len()
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_join_has_source(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    if node.join_source.is_some() {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::MissingJoinSource,
        &node.id,
        FIELD_JOIN_SOURCE,
        format!(
            "node '{}' has an enabled Join transformation but no join_source",
            node.id
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_join_is_only_enabled_transform(
    node: &NodeGraphFact,
    enabled_count: usize,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if enabled_count <= 1 {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::MixedJoinTransformation,
        &node.id,
        FIELD_TRANSFORMATIONS,
        format!(
            "node '{}' has an enabled Join transformation mixed with other enabled transforms",
            node.id
        ),
    ));
}

fn enabled_transformation_count(node: &NodeGraphFact) -> usize {
    node.transformations
        .iter()
        .filter(|transformation| transformation.enabled)
        .count()
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn transformation_is_enabled_type(
    transformation: &TransformationSemanticFact,
    type_name: &str,
) -> bool {
    transformation.enabled && transformation.type_name.as_deref() == Some(type_name)
}
