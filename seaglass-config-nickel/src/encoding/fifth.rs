struct MappingAnalysis {
    item_classifications: Vec<MappingClassification>,
    needs_mappings_import: bool,
}

fn analyze_mapping(val: &serde_json::Value) -> MappingAnalysis {
    let item_classifications = val
        .get("mappings")
        .and_then(|mapping_value| mapping_value.as_array())
        .map(|items| {
            items
                .iter()
                .map(classify_mapping_record)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let needs_mappings_import = item_classifications
        .iter()
        .any(MappingClassification::is_stdlib);

    MappingAnalysis {
        item_classifications,
        needs_mappings_import,
    }
}

fn emit_mapping_with_stdlib(val: &serde_json::Value) -> String {
    debug_assert!(val.is_object(), "mapping value should be a JSON object");
    let mut output = String::new();
    let analysis = analyze_mapping(val);

    if analysis.needs_mappings_import {
        output.push_str(MAPPING_STDLIB_IMPORT);
    }
    output.push_str("{\n");
    emit_mapping_record_fields(val, &mut output);
    if let Some(items) = val
        .get("mappings")
        .and_then(|mapping_value| mapping_value.as_array())
    {
        emit_mapping_items(items, &analysis, &mut output);
    }
    emit_mapping_validation(val, &mut output);
    output.push_str("}\n");
    output
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_mapping_record_fields(val: &serde_json::Value, output: &mut String) {
    for field_name in ["metadata", "source", "target"] {
        if let Some(value) = val.get(field_name) {
            output.push_str("  ");
            output.push_str(field_name);
            output.push_str(" = ");
            output.push_str(&seaglass_nickel_eval::serialize::render_value(
                value,
                RECORD_FIELD_INDENT,
            ));
            output.push_str(",\n");
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_mapping_items(
    items: &[serde_json::Value],
    analysis: &MappingAnalysis,
    output: &mut String,
) {
    debug_assert_eq!(
        analysis.item_classifications.len(),
        items.len(),
        "mapping classifier facts should cover each mapping item"
    );
    output.push_str("  mappings = [\n");
    for (mapping_index, mapping) in items.iter().enumerate() {
        output.push_str("    ");
        if let Some(classification) = analysis.item_classifications.get(mapping_index) {
            emit_mapping_item(output, mapping, classification);
        } else {
            emit_mapping_fallback(
                output,
                mapping,
                MappingFallbackReason::MissingTransformationType,
            );
        }
        if has_following_item(SequencePosition {
            item_index: mapping_index,
            item_count: items.len(),
        }) {
            output.push(',');
        }
        output.push('\n');
    }
    output.push_str("  ],\n");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_mapping_validation(val: &serde_json::Value, output: &mut String) {
    let Some(validation) = val.get("validation") else {
        return;
    };
    if !validation.is_null() {
        output.push_str("  validation = ");
        output.push_str(&seaglass_nickel_eval::serialize::render_value(
            validation,
            RECORD_FIELD_INDENT,
        ));
        output.push_str(",\n");
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn emit_mapping_item(out: &mut String, mapping: &serde_json::Value, classification: &MappingClassification) {
    match classification {
        MappingClassification::Stdlib(call) => emit_mapping_stdlib_call(out, call),
        MappingClassification::Fallback(reason) => emit_mapping_fallback(out, mapping, *reason),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_mapping_stdlib_call(out: &mut String, call: &MappingCall) {
    emit_stdlib_call(
        out,
        MAPPING_STDLIB_PREFIX,
        &call.call,
        &[&call.source_field, &call.target_field],
    );
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_mapping_fallback(out: &mut String, mapping: &serde_json::Value, reason: MappingFallbackReason) {
    debug_assert!(
        is_documented_mapping_fallback(reason),
        "mapping fallback reason should be documented"
    );
    out.push_str(&seaglass_nickel_eval::serialize::render_value(
        mapping,
        MAPPING_ITEM_INDENT,
    ));
}
