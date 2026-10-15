/// Analysis of a single pipeline node.
struct NodeAnalysis {
    node_match: NodeMatch,
    transform_calls: Vec<Option<TransformCall>>,
}

/// Analysis of what stdlib helpers a pipeline can use.
struct PipelineAnalysis {
    needs_transforms_import: bool,
    needs_patterns_import: bool,
    can_use_pipeline_wrapper: bool,
    can_use_csv_io: bool,
    nodes: Vec<NodeAnalysis>,
}

#[derive(Debug)]
enum NodeMatch {
    Simple {
        id: String,
        name: String,
    },
    FromNode {
        id: String,
        name: String,
        source: String,
    },
    None,
}

/// Analyze what stdlib patterns a pipeline can use.
fn analyze_pipeline(val: &serde_json::Value) -> PipelineAnalysis {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    let mut analysis = PipelineAnalysis {
        needs_transforms_import: false,
        needs_patterns_import: false,
        can_use_pipeline_wrapper: can_use_pipeline_wrapper(val),
        can_use_csv_io: can_use_csv_io(val),
        nodes: Vec::new(),
    };

    if let Some(pipeline_nodes) = val.get("pipeline").and_then(|p| p.as_array()) {
        for node in pipeline_nodes {
            let node_match = analyze_node(node);
            if matches!(
                node_match,
                NodeMatch::Simple { .. } | NodeMatch::FromNode { .. }
            ) {
                analysis.needs_patterns_import = true;
            }

            let transform_calls =
                analyze_transform_calls(node, &mut analysis.needs_transforms_import);

            analysis.nodes.push(NodeAnalysis {
                node_match,
                transform_calls,
            });
        }
    }

    if analysis.can_use_pipeline_wrapper || analysis.can_use_csv_io || !analysis.nodes.is_empty() {
        analysis.needs_patterns_import = true;
    }

    analysis
}

fn analyze_transform_calls(
    node: &serde_json::Value,
    needs_transforms_import: &mut bool,
) -> Vec<Option<TransformCall>> {
    let Some(transforms) = node.get("transformations").and_then(|value| value.as_array()) else {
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

/// Check if pipeline metadata is simple enough for P.pipeline wrapper.
fn can_use_pipeline_wrapper(val: &serde_json::Value) -> bool {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    let Some(metadata) = val.get("metadata") else {
        return false;
    };

    let has_description = metadata
        .get("description")
        .and_then(|d| d.as_str())
        .is_some();
    if !has_description {
        return false;
    }

    let has_author = metadata.get("author").and_then(|a| a.as_str()).is_some();
    let has_tags = metadata
        .get("tags")
        .and_then(|t| t.as_array())
        .is_some_and(|arr| !arr.is_empty());
    let has_created_at = metadata
        .get("created_at")
        .and_then(|c| c.as_str())
        .is_some_and(|s| !s.is_empty());

    if has_author {
        return false;
    }
    if has_tags {
        return false;
    }
    !has_created_at
}

/// Check if io config matches P.csv_io pattern.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn can_use_csv_io(val: &serde_json::Value) -> bool {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    let Some(io) = val.get("io") else {
        return false;
    };

    let is_input_format_csv = io.get("input_format").and_then(|f| f.as_str()) == Some("csv");
    let is_output_format_csv = io.get("output_format").and_then(|f| f.as_str()) == Some("csv");
    let has_header = io
        .get("has_header")
        .and_then(|h| h.as_bool())
        .unwrap_or(false);
    let is_single_input = io
        .get("input_files")
        .and_then(|f| f.as_array())
        .is_some_and(|arr| arr.len() == 1);
    let has_output = io.get("output_file").and_then(|f| f.as_str()).is_some();

    if !is_input_format_csv {
        return false;
    }
    if !is_output_format_csv {
        return false;
    }
    if !has_header {
        return false;
    }
    if !is_single_input {
        return false;
    }
    has_output
}

/// Analyze a node to see if it matches stdlib patterns.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn analyze_node(node: &serde_json::Value) -> NodeMatch {
    debug_assert!(node.is_object(), "node should be a JSON object");
    let Some(id) = node.get("id").and_then(|i| i.as_str()) else {
        return NodeMatch::None;
    };
    let Some(name) = node.get("name").and_then(|n| n.as_str()) else {
        return NodeMatch::None;
    };

    if node
        .get("validations")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| !arr.is_empty())
    {
        return NodeMatch::None;
    }

    if node.get("position").is_some() {
        return NodeMatch::None;
    }

    match node.get("input_source").and_then(|s| s.as_str()) {
        Some("original") | None => NodeMatch::Simple {
            id: id.to_string(),
            name: name.to_string(),
        },
        Some(source) => NodeMatch::FromNode {
            id: id.to_string(),
            name: name.to_string(),
            source: source.to_string(),
        },
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Pipeline emission
// ═══════════════════════════════════════════════════════════════════════════
