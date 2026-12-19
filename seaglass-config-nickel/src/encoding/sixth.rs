/// Classify a mapping transformation function for stdlib emission.
///
/// Mapping transforms are more lenient than pipeline: no-param transforms
/// don't require params to be absent. RenameColumn skips param extraction
/// because the mapping helper derives new_name from the target field.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn classify_mapping_call<'a>(
    type_str: &str,
    params: Option<&'a serde_json::Value>,
) -> Result<StdlibCall<'a>, MappingFallbackReason> {
    let Some((_, mapping_fn, param_spec)) = find_spec(type_str) else {
        return Err(MappingFallbackReason::UnknownTransformation);
    };
    if mapping_fn.is_empty() {
        return Err(MappingFallbackReason::UnsupportedMappingFunction);
    }

    if type_str == "ValueMap" {
        let params = params
            .and_then(serde_json::Value::as_object)
            .ok_or(MappingFallbackReason::MissingOrInvalidArgument)?;
        if params.len() != 2 {
            return Err(MappingFallbackReason::MissingOrInvalidArgument);
        }
        let json = params
            .get("mappings")
            .and_then(serde_json::Value::as_str)
            .ok_or(MappingFallbackReason::MissingOrInvalidArgument)?;
        let mappings = serde_json::from_str::<std::collections::BTreeMap<String, String>>(json)
            .map_err(|_| MappingFallbackReason::MissingOrInvalidArgument)?;
        let default = params
            .get("default")
            .and_then(serde_json::Value::as_str)
            .ok_or(MappingFallbackReason::MissingOrInvalidArgument)?;
        return Ok(StdlibCall {
            fn_name: mapping_fn,
            args: vec![StdlibArg::Record(mappings), StdlibArg::Str(default)],
        });
    }

    let args = if param_spec.is_empty() || type_str == RENAME_COLUMN_TRANSFORM {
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

struct MappingRecordCheck<'a> {
    type_name: &'a str,
    target_field: &'a str,
    params: Option<&'a serde_json::Value>,
    call: &'a StdlibCall<'a>,
}

/// M helpers only preserve their exact record and parameter shapes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn mapping_call_preserves_record(check: MappingRecordCheck<'_>) -> bool {
    debug_assert!(
        !check.call.fn_name.is_empty(),
        "classified mapping call must have a function name"
    );
    debug_assert!(
        find_spec(check.type_name).is_some(),
        "classified mapping call must match a known transform"
    );
    let MappingRecordCheck {
        type_name,
        target_field,
        params,
        call,
    } = check;
    if type_name == RENAME_COLUMN_TRANSFORM {
        return params
            .and_then(serde_json::Value::as_object)
            .is_some_and(|fields| {
                fields.len() == 1
                    && fields.get("new_name").and_then(serde_json::Value::as_str)
                        == Some(target_field)
            });
    }
    if type_name == "ValueMap" {
        let Some(fields) = params.and_then(serde_json::Value::as_object) else {
            return false;
        };
        let Some(StdlibArg::Record(mappings)) = call.args.first() else {
            return false;
        };
        let Some(authored) = fields.get("mappings").and_then(serde_json::Value::as_str) else {
            return false;
        };
        return fields.len() == 2
            && serde_json::to_string(mappings).is_ok_and(|canonical| canonical == authored);
    }
    if type_name == "Round" && !matches!(call.args.as_slice(), [StdlibArg::Int(0..=10)]) {
        return false;
    }
    let Some((_, _, specs)) = find_spec(type_name) else {
        return false;
    };
    if specs.is_empty() {
        return params.is_none();
    }
    let Some(fields) = params.and_then(serde_json::Value::as_object) else {
        return false;
    };
    fields.len() == specs.len()
        && specs
            .iter()
            .zip(&call.args)
            .all(|(spec, arg)| match (spec, arg) {
                (ParamExtract::Str(key), StdlibArg::Str(value)) => {
                    fields.get(*key).and_then(serde_json::Value::as_str) == Some(*value)
                }
                (ParamExtract::Int(key), StdlibArg::Int(value))
                    if matches!(type_name, "Round" | "Split") =>
                {
                    fields.get(*key).and_then(serde_json::Value::as_i64) == Some(*value)
                }
                (ParamExtract::Int(key), StdlibArg::Int(value)) => {
                    fields.get(*key).and_then(serde_json::Value::as_str)
                        == Some(value.to_string().as_str())
                }
                _ => false,
            })
}

/// Classify a mapping record before any Nickel text emission.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn classify_mapping_record(mapping: &serde_json::Value) -> MappingClassification<'_> {
    let Some(src) = mapping.get("source_field").and_then(|s| s.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingSourceField);
    };
    let Some(tgt) = mapping.get("target_field").and_then(|t| t.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingTargetField);
    };
    let Some(typ) = mapping.get("transformation_type").and_then(|t| t.as_str()) else {
        return MappingClassification::Fallback(MappingFallbackReason::MissingTransformationType);
    };
    if !mapping.as_object().is_some_and(|fields| {
        fields.keys().all(|key| {
            matches!(
                key.as_str(),
                "source_field" | "target_field" | "transformation_type" | "params"
            )
        })
    }) {
        return MappingClassification::Fallback(MappingFallbackReason::MissingOrInvalidArgument);
    }

    if mapping.get("where_clause").is_some() {
        return MappingClassification::Fallback(MappingFallbackReason::ConditionalField);
    }
    if mapping.get("output_mode").is_some() {
        return MappingClassification::Fallback(MappingFallbackReason::OutputMode);
    }

    match classify_mapping_call(typ, mapping.get("params")) {
        Ok(call)
            if mapping_call_preserves_record(MappingRecordCheck {
                type_name: typ,
                target_field: tgt,
                params: mapping.get("params"),
                call: &call,
            }) =>
        {
            MappingClassification::Stdlib(MappingCall {
                source_field: src,
                target_field: tgt,
                call,
            })
        }
        Ok(_) => MappingClassification::Fallback(MappingFallbackReason::MissingOrInvalidArgument),
        Err(reason) => MappingClassification::Fallback(reason),
    }
}

/// Emit a stdlib call: `{prefix}.{fn_name} "fixed1" "fixed2" arg1 arg2 ...`
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn emit_stdlib_call(out: &mut String, prefix: &str, call: &StdlibCall<'_>, fixed_args: &[&str]) {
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
        emit_nickel_literal(arg, out);
        out.push('"');
    }
    for arg in &call.args {
        match arg {
            StdlibArg::Str(s) => {
                out.push_str(" \"");
                emit_nickel_literal(s, out);
                out.push('"');
            }
            StdlibArg::Int(n) => {
                out.push(' ');
                out.push_str(&n.to_string());
            }
            StdlibArg::Record(mappings) => {
                out.push_str(" {");
                for (key, value) in mappings {
                    out.push_str(" \"");
                    emit_nickel_literal(key, out);
                    out.push_str("\" = \"");
                    emit_nickel_literal(value, out);
                    out.push_str("\",");
                }
                out.push_str(" }");
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Pipeline analysis
// ═══════════════════════════════════════════════════════════════════════════
