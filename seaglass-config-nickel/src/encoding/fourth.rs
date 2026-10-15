/// Emit a pipeline JSON value as Nickel using stdlib helpers where applicable.
fn emit_pipeline_with_stdlib(val: &serde_json::Value) -> String {
    let mut output = String::new();
    let analysis = analyze_pipeline(val);

    if analysis.needs_transforms_import {
        output.push_str("let T = import \"transforms.ncl\" in\n");
    }
    if analysis.needs_patterns_import {
        output.push_str("let P = import \"patterns.ncl\" in\n");
    }
    if analysis.needs_transforms_import || analysis.needs_patterns_import {
        output.push('\n');
    }

    emit_pipeline_content(val, &mut output, &analysis);
    output.push('\n');
    output
}

/// Emit the main pipeline content using stdlib helpers where possible.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_pipeline_content(val: &serde_json::Value, out: &mut String, analysis: &PipelineAnalysis) {
    if analysis.can_use_pipeline_wrapper {
        emit_with_pipeline_wrapper(val, out, analysis);
    } else {
        out.push_str(&seaglass_nickel_eval::serialize::render_value(val, 0));
    }
}

/// Emit pipeline using P.pipeline wrapper.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_with_pipeline_wrapper(val: &serde_json::Value, out: &mut String, analysis: &PipelineAnalysis) {
    debug_assert!(val.is_object(), "pipeline value should be a JSON object");
    debug_assert!(
        analysis.can_use_pipeline_wrapper,
        "pipeline wrapper emitter requires wrapper-compatible analysis"
    );
    let version = val
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("0.1.0");
    let description = val
        .get("metadata")
        .and_then(|m| m.get("description"))
        .and_then(|d| d.as_str())
        .unwrap_or("Pipeline");

    out.push_str("P.pipeline ");
    out.push_str(&format!("\"{}\" ", seaglass_nickel_eval::nickel_utils::escape_nickel_string(version)));
    out.push_str(&format!("\"{}\" ", seaglass_nickel_eval::nickel_utils::escape_nickel_string(description)));

    // Emit nodes array
    if let Some(pipeline_nodes) = val.get("pipeline").and_then(|p| p.as_array()) {
        out.push('[');
        if !pipeline_nodes.is_empty() {
            out.push('\n');
            for (node_index, (node, node_analysis)) in
                pipeline_nodes.iter().zip(&analysis.nodes).enumerate()
            {
                out.push_str("  ");
                emit_node_with_stdlib(node, node_analysis, out);
                if has_following_item(SequencePosition {
                    item_index: node_index,
                    item_count: pipeline_nodes.len(),
                }) {
                    out.push(',');
                }
                out.push('\n');
            }
        }
        out.push(']');
    } else {
        out.push_str("[]");
    }

    // Add csv_io if applicable
    if analysis.can_use_csv_io {
        if let Some(io) = val.get("io") {
            let input = io
                .get("input_files")
                .and_then(|f| f.as_array())
                .and_then(|arr| arr.first())
                .and_then(|f| f.as_str())
                .unwrap_or("");
            let output_file = io.get("output_file").and_then(|f| f.as_str()).unwrap_or("");

            out.push('\n');
            out.push_str("& P.csv_io ");
            out.push_str(&format!("\"{}\" ", seaglass_nickel_eval::nickel_utils::escape_nickel_string(input)));
            out.push_str(&format!("\"{}\"", seaglass_nickel_eval::nickel_utils::escape_nickel_string(output_file)));
        }
    }
}

/// Emit a node using stdlib helpers.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn emit_node_with_stdlib(node: &serde_json::Value, node_analysis: &NodeAnalysis, out: &mut String) {
    match &node_analysis.node_match {
        NodeMatch::Simple { id, name } => {
            out.push_str(&format!(
                "P.node \"{}\" \"{}\" ",
                seaglass_nickel_eval::nickel_utils::escape_nickel_string(id),
                seaglass_nickel_eval::nickel_utils::escape_nickel_string(name),
            ));
            emit_transformations_array(node, &node_analysis.transform_calls, out);
        }
        NodeMatch::FromNode { id, name, source } => {
            out.push_str(&format!(
                "P.node_from \"{}\" \"{}\" \"{}\" ",
                seaglass_nickel_eval::nickel_utils::escape_nickel_string(id),
                seaglass_nickel_eval::nickel_utils::escape_nickel_string(name),
                seaglass_nickel_eval::nickel_utils::escape_nickel_string(source),
            ));
            emit_transformations_array(node, &node_analysis.transform_calls, out);
        }
        NodeMatch::None => {
            out.push_str(&seaglass_nickel_eval::serialize::render_value(node, 1));
        }
    }
}

/// Emit transformations array using stdlib helpers where possible.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_transformations_array(
    node: &serde_json::Value,
    transform_calls: &[Option<TransformCall>],
    out: &mut String,
) {
    debug_assert!(node.is_object(), "node should be a JSON object");
    let Some(transforms) = node.get("transformations").and_then(|t| t.as_array()) else {
        out.push_str("[]");
        return;
    };

    if transforms.is_empty() {
        out.push_str("[]");
        return;
    }

    debug_assert!(
        transform_calls.len() <= transforms.len(),
        "classification results should not outnumber transforms"
    );

    out.push('[');
    out.push('\n');

    for (transform_index, transform) in transforms.iter().enumerate() {
        out.push_str("    ");
        if let Some(Some(tc)) = transform_calls.get(transform_index) {
            emit_stdlib_call(out, "T", &tc.call, &[&tc.column]);
        } else {
            out.push_str(&seaglass_nickel_eval::serialize::render_value(transform, 2));
        }
        if has_following_item(SequencePosition {
            item_index: transform_index,
            item_count: transforms.len(),
        }) {
            out.push(',');
        }
        out.push('\n');
    }

    out.push_str("  ]");
}

// ═══════════════════════════════════════════════════════════════════════════
// Mapping emission
// ═══════════════════════════════════════════════════════════════════════════
