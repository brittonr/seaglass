/// Functional core: generate a Nickel mapping collection for selected transformations.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "selection indexes refer to caller-owned transformation slices"
    )
)]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"))]
pub fn generate_mapping_collection_nickel_at(
    node_name: String,
    transformations: &[(usize, seaglass_types::pipeline::Transformation)],
    selected: &std::collections::HashSet<usize>,
    timestamp: String,
) -> String {
    let mut collection =
        MappingCollection::new_at(format!("{node_name} Mappings"), timestamp.clone());
    collection.metadata.description = Some(format!(
        "Mapping transformations exported from node '{node_name}'"
    ));

    for (idx, transformation) in transformations {
        if !selected.is_empty() && !selected.contains(idx) {
            continue;
        }
        if let Some(rule) = transformation_to_mapping_rule(transformation) {
            collection.add_mapping_at(rule, timestamp.clone());
        }
    }

    match collection.to_nickel() {
        Ok(nickel) => nickel,
        Err(error) => format!("Error generating Nickel: {error}"),
    }
}

/// Deterministic compatibility wrapper for callers that do not inject export time yet.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "selection indexes refer to caller-owned transformation slices"
    )
)]
pub fn generate_mapping_collection_nickel(
    node_name: String,
    transformations: &[(usize, seaglass_types::pipeline::Transformation)],
    selected: &std::collections::HashSet<usize>,
) -> String {
    generate_mapping_collection_nickel_at(
        node_name,
        transformations,
        selected,
        DEFAULT_MAPPING_TIMESTAMP.to_string(),
    )
}

/// Functional core: convert a transformation to a mapping rule for export.
pub fn transformation_to_mapping_rule(
    transformation: &seaglass_types::pipeline::Transformation,
) -> Option<MappingRule> {
    match transformation.type_name.as_str() {
        "ValueMap" => transformation
            .params
            .as_ref()
            .and_then(|params| params.get("mappings"))
            .and_then(|mappings_json| {
                valuemap_to_mapping_rule(
                    transformation.column.clone(),
                    mappings_json,
                    Some(transformation.description.clone()),
                )
                .ok()
            }),
        "ValueMapExpr" => transformation
            .params
            .as_ref()
            .and_then(|params| params.get("expression"))
            .and_then(|expression| {
                valuemap_expr_to_mapping_rule(
                    transformation.column.clone(),
                    expression.clone(),
                    Some(transformation.description.clone()),
                )
                .ok()
            }),
        _ => None,
    }
}

/// Functional core: build pipeline transformations from mapping rules.
pub fn build_transformations_from_mappings(
    collection: &MappingCollection,
    starting_index: u32,
) -> (Vec<seaglass_types::pipeline::Transformation>, Vec<String>) {
    debug_assert!(!collection.version.is_empty());
    debug_assert!(!collection.metadata.name.is_empty());

    let cap = collection.mappings.len();
    let mut transformations = Vec::with_capacity(cap);
    let mut errors = Vec::with_capacity(cap);
    let mut index = starting_index;

    for mapping in &collection.mappings {
        match mapping_rule_to_params(mapping) {
            Ok(params) => {
                let transformation = seaglass_types::pipeline::Transformation {
                    type_name: mapping
                        .mapping_type
                        .parse()
                        .unwrap_or_else(|never| match never {}),
                    column: mapping.column.clone(),
                    params: Some(params),
                    where_clause: None,
                    description: mapping
                        .description
                        .clone()
                        .unwrap_or_else(|| mapping.name.clone()),
                    enabled: true,
                    output_mode: seaglass_types::pipeline::OutputMode::Replace,
                    index,
                    validate: None,
                };
                transformations.push(transformation);
                index = index.saturating_add(1);
            }
            Err(error) => errors.push(format!("{}: {}", mapping.name, error)),
        }
    }

    (transformations, errors)
}

/// Functional core: format the import result message.
pub fn format_import_result(count: u32, errors: Vec<String>, collection_name: &str) -> String {
    if errors.is_empty() {
        format!("Successfully imported {count} mappings from '{collection_name}'")
    } else {
        format!(
            "Imported {} mappings with {} errors: {}",
            count,
            errors.len(),
            errors.join(", ")
        )
    }
}
