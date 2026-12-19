/// Analysis of a single pipeline node.
struct NodeAnalysis<'a> {
    node_match: NodeMatch<'a>,
    transform_calls: Vec<Option<TransformCall<'a>>>,
}

/// Analysis of what stdlib helpers a pipeline can use.
struct PipelineAnalysis<'a> {
    needs_transforms_import: bool,
    needs_patterns_import: bool,
    can_use_pipeline_wrapper: bool,
    can_use_csv_io: bool,
    nodes: Vec<NodeAnalysis<'a>>,
}

#[derive(Debug)]
enum NodeMatch<'a> {
    Simple {
        id: &'a str,
        name: &'a str,
    },
    FromNode {
        id: &'a str,
        name: &'a str,
        source: &'a str,
    },
    None,
}

impl NodeMatch<'_> {
    const fn is_matched(&self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Analyze what stdlib patterns a pipeline can use.
fn analyze_pipeline(val: &serde_json::Value) -> PipelineAnalysis<'_> {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    let can_use_csv_io = can_use_csv_io(val);
    let can_use_pipeline_wrapper = can_use_pipeline_wrapper(val, can_use_csv_io);
    let mut analysis = PipelineAnalysis {
        needs_transforms_import: false,
        needs_patterns_import: can_use_pipeline_wrapper,
        can_use_pipeline_wrapper,
        can_use_csv_io,
        nodes: Vec::new(),
    };
    if !can_use_pipeline_wrapper {
        return analysis;
    }

    if let Some(pipeline_nodes) = val.get("pipeline").and_then(serde_json::Value::as_array) {
        for node in pipeline_nodes {
            analysis.nodes.push(analyze_pipeline_node(
                node,
                &mut analysis.needs_transforms_import,
            ));
        }
    }

    analysis
}

fn analyze_pipeline_node<'a>(
    node: &'a serde_json::Value,
    needs_transforms_import: &mut bool,
) -> NodeAnalysis<'a> {
    let node_match = analyze_node(node);
    let transform_calls = if node_match.is_matched() {
        analyze_transform_calls(node, needs_transforms_import)
    } else {
        Vec::new()
    };
    NodeAnalysis {
        node_match,
        transform_calls,
    }
}

fn analyze_transform_calls<'a>(
    node: &'a serde_json::Value,
    needs_transforms_import: &mut bool,
) -> Vec<Option<TransformCall<'a>>> {
    let Some(transforms) = node
        .get("transformations")
        .and_then(|value| value.as_array())
    else {
        return Vec::new();
    };
    let mut transform_calls = Vec::with_capacity(transforms.len());
    for transform in transforms {
        let call = classify_pipeline(transform);
        if call.is_some() {
            *needs_transforms_import = true;
        }
        transform_calls.push(call);
    }
    transform_calls
}

/// The wrapper creates exactly `version`, `metadata.description`, `pipeline`,
/// and optionally `io`. Any other authored field must remain in a raw record.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn can_use_pipeline_wrapper(val: &serde_json::Value, can_use_csv_io: bool) -> bool {
    let Some(fields) = val.as_object() else {
        return false;
    };
    let Some(metadata) = val.get("metadata").and_then(serde_json::Value::as_object) else {
        return false;
    };
    !contains_null(val)
        && fields
            .keys()
            .all(|key| matches!(key.as_str(), "version" | "metadata" | "pipeline" | "io"))
        && val.get("version").is_some_and(serde_json::Value::is_string)
        && val.get("pipeline").is_some_and(serde_json::Value::is_array)
        && metadata.len() == 1
        && metadata
            .get("description")
            .is_some_and(serde_json::Value::is_string)
        && (val.get("io").is_none() || can_use_csv_io)
}

const CSV_IO_FIELD_COUNT: usize = 6;

/// P.csv_io always emits all six fields, including comma delimiter and header.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn can_use_csv_io(val: &serde_json::Value) -> bool {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    let Some(io) = val.get("io").and_then(serde_json::Value::as_object) else {
        return false;
    };
    debug_assert!(
        val.get("io").is_some(),
        "extracted io object must exist on pipeline"
    );
    io.len() == CSV_IO_FIELD_COUNT
        && io.keys().all(|key| {
            matches!(
                key.as_str(),
                "input_files"
                    | "output_file"
                    | "input_format"
                    | "output_format"
                    | "delimiter"
                    | "has_header"
            )
        })
        && io
            .get("input_files")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|files| files.len() == 1 && files[0].is_string())
        && io
            .get("output_file")
            .is_some_and(serde_json::Value::is_string)
        && io.get("input_format").and_then(serde_json::Value::as_str) == Some("csv")
        && io.get("output_format").and_then(serde_json::Value::as_str) == Some("csv")
        && io.get("delimiter").and_then(serde_json::Value::as_str) == Some(",")
        && io.get("has_header").and_then(serde_json::Value::as_bool) == Some(true)
}

/// P.node and P.node_from reindex every transformation, so even raw
/// transformations may use them only when their indices already match.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn analyze_node(node: &serde_json::Value) -> NodeMatch<'_> {
    let Some(fields) = node.as_object() else {
        return NodeMatch::None;
    };
    if !fields.keys().all(|key| {
        matches!(
            key.as_str(),
            "id" | "name" | "input_source" | "transformations"
        )
    }) {
        return NodeMatch::None;
    }
    let Some(id) = node.get("id").and_then(serde_json::Value::as_str) else {
        return NodeMatch::None;
    };
    let Some(name) = node.get("name").and_then(serde_json::Value::as_str) else {
        return NodeMatch::None;
    };
    let Some(transforms) = node
        .get("transformations")
        .and_then(serde_json::Value::as_array)
    else {
        return NodeMatch::None;
    };
    debug_assert!(
        fields.contains_key("id"),
        "extracted node id must exist in node object"
    );
    debug_assert!(
        fields.contains_key("transformations"),
        "extracted transformations must exist in node object"
    );
    if !transforms.iter().enumerate().all(|(position, transform)| {
        transform.get("index").and_then(serde_json::Value::as_u64) == u64::try_from(position).ok()
    }) {
        return NodeMatch::None;
    }
    match node.get("input_source") {
        None => NodeMatch::Simple { id, name },
        Some(serde_json::Value::String(source)) => NodeMatch::FromNode { id, name, source },
        Some(_) => NodeMatch::None,
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Pipeline emission
// ═══════════════════════════════════════════════════════════════════════════
