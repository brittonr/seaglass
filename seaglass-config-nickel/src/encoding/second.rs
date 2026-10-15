/// Look up a transformation type in the spec table.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn find_spec(type_name: &str) -> Option<(&'static str, &'static str, &'static [ParamExtract])> {
    TRANSFORM_TABLE
        .iter()
        .find(|(name, _, _, _)| *name == type_name)
        .map(|(_, pf, mf, params)| (*pf, *mf, *params))
}

/// Extract parameter values from a JSON params object according to a spec.
fn extract_params(params: &serde_json::Value, spec: &[ParamExtract]) -> Option<Vec<StdlibArg>> {
    let mut args = Vec::with_capacity(spec.len());
    for extract in spec {
        match extract {
            ParamExtract::Str(key) => {
                let val = params.get(*key).and_then(|v| v.as_str())?;
                args.push(StdlibArg::Str(val.to_string()));
            }
            ParamExtract::Int(key) => {
                let val = params.get(*key)?;
                let n = val
                    .as_i64()
                    .or_else(|| val.as_str().and_then(|s| s.parse().ok()))?;
                args.push(StdlibArg::Int(n));
            }
        }
    }
    Some(args)
}

/// Classify a pipeline transformation for stdlib emission.
///
/// Returns `None` if the type is unknown, params don't match, or the
/// transform has fields that prevent stdlib usage (where_clause, validate,
/// output_mode, enabled=false).
fn classify_pipeline(transform: &serde_json::Value) -> Option<TransformCall> {
    debug_assert!(transform.is_object(), "transform should be a JSON object");
    let typ = transform.get("type").and_then(|t| t.as_str())?;
    let column = transform.get("column").and_then(|c| c.as_str())?;

    // Transforms with extra fields can't use stdlib.
    let has_where_clause = transform.get("where_clause").is_some();
    let has_validation = transform.get("validate").is_some();
    let has_output_mode = transform.get("output_mode").is_some();
    let is_disabled = transform.get("enabled").and_then(|e| e.as_bool()) == Some(false);
    if has_where_clause {
        return None;
    }
    if has_validation {
        return None;
    }
    if has_output_mode {
        return None;
    }
    if is_disabled {
        return None;
    }

    let (pipeline_fn, _, param_spec) = find_spec(typ)?;
    if pipeline_fn.is_empty() {
        return None;
    }

    let params = transform.get("params");
    let args = if param_spec.is_empty() {
        // No-param pipeline transforms require params to be absent
        if params.is_some() {
            return None;
        }
        vec![]
    } else {
        extract_params(params?, param_spec)?
    };

    Some(TransformCall {
        column: column.to_string(),
        call: StdlibCall {
            fn_name: pipeline_fn,
            args,
        },
    })
}

/// Classify a mapping transformation function for stdlib emission.
///
/// Mapping transforms are more lenient than pipeline: no-param transforms
/// don't require params to be absent. RenameColumn/Rename skip param
/// extraction because the mapping helper derives new_name from the target field.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn classify_mapping_call(
    type_str: &str,
    params: Option<&serde_json::Value>,
) -> Result<StdlibCall, MappingFallbackReason> {
    let Some((_, mapping_fn, param_spec)) = find_spec(type_str) else {
        return Err(MappingFallbackReason::UnknownTransformation);
    };
    if mapping_fn.is_empty() {
        return Err(MappingFallbackReason::UnsupportedMappingFunction);
    }

    let args = if param_spec.is_empty() || is_mapping_rename_alias(type_str) {
        vec![]
    } else {
        let Some(params) = params else {
            return Err(MappingFallbackReason::MissingOrInvalidArgument);
        };
        let Some(args) = extract_params(params, param_spec) else {
            return Err(MappingFallbackReason::MissingOrInvalidArgument);
        };
        args
    };

    Ok(StdlibCall {
        fn_name: mapping_fn,
        args,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn is_mapping_rename_alias(type_str: &str) -> bool {
    type_str == RENAME_COLUMN_TRANSFORM || type_str == RENAME_MAPPING_ALIAS
}

/// Classify a mapping record before any Nickel text emission.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn classify_mapping_record(mapping: &serde_json::Value) -> MappingClassification {
    let Some(src) = mapping.get("source_field").and_then(|s| s.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingSourceField);
    };
    let Some(tgt) = mapping.get("target_field").and_then(|t| t.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingTargetField);
    };
    let Some(typ) = mapping.get("transformation_type").and_then(|t| t.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingTransformationType);
    };

    if mapping.get("where_clause").is_some() {
        return MappingClassification::Fallback(MappingFallbackReason::ConditionalField);
    }
    if mapping.get("output_mode").is_some() {
        return MappingClassification::Fallback(MappingFallbackReason::OutputMode);
    }

    match classify_mapping_call(typ, mapping.get("params")) {
        Ok(call) => MappingClassification::Stdlib(MappingCall {
            source_field: src.to_string(),
            target_field: tgt.to_string(),
            call,
        }),
        Err(reason) => MappingClassification::Fallback(reason),
    }
}

/// Emit a stdlib call: `{prefix}.{fn_name} "fixed1" "fixed2" arg1 arg2 ...`
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn emit_stdlib_call(out: &mut String, prefix: &str, call: &StdlibCall, fixed_args: &[&str]) {
    debug_assert!(!prefix.is_empty(), "stdlib prefix should not be empty");
    debug_assert!(
        !call.fn_name.is_empty(),
        "stdlib function should not be empty"
    );
    out.push_str(prefix);
    out.push('.');
    out.push_str(call.fn_name);
    for arg in fixed_args {
        out.push_str(" \"");
        out.push_str(&seaglass_nickel_eval::nickel_utils::escape_nickel_string(arg));
        out.push('"');
    }
    for arg in &call.args {
        match arg {
            StdlibArg::Str(s) => {
                out.push_str(" \"");
                out.push_str(&seaglass_nickel_eval::nickel_utils::escape_nickel_string(s));
                out.push('"');
            }
            StdlibArg::Int(n) => {
                out.push(' ');
                out.push_str(&n.to_string());
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Pipeline analysis
// ═══════════════════════════════════════════════════════════════════════════
