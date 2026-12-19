/// Look up a transformation type in the spec table.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn find_spec(type_name: &str) -> Option<(&'static str, &'static str, &'static [ParamExtract])> {
    TRANSFORM_TABLE
        .iter()
        .find(|(name, _, _, _)| *name == type_name)
        .map(|(_, pf, mf, params)| (*pf, *mf, *params))
}

/// Extract parameter values from a JSON params object according to a spec.
fn extract_params<'a>(
    params: &'a serde_json::Value,
    spec: &[ParamExtract],
) -> Option<Vec<StdlibArg<'a>>> {
    let mut args = Vec::with_capacity(spec.len());
    for extract in spec {
        match extract {
            ParamExtract::Str(key) => {
                let val = params.get(*key).and_then(|v| v.as_str())?;
                args.push(StdlibArg::Str(val));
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

/// Compare helper defaults without formatting a new String for every transform.
fn description_matches_segments(mut description: &str, segments: &[&str]) -> bool {
    for &segment in segments {
        let Some(rest) = description.strip_prefix(segment) else {
            return false;
        };
        description = rest;
    }
    description.is_empty()
}

struct PipelineDescriptionCheck<'a> {
    type_name: &'a str,
    column: &'a str,
    args: &'a [StdlibArg<'a>],
    description: &'a str,
}

/// Check the full value emitted by a T call, not just the extracted arguments.
/// Node constructors supply the explicit array-order index separately.
fn pipeline_description_matches(check: PipelineDescriptionCheck<'_>) -> bool {
    debug_assert!(
        !check.type_name.is_empty(),
        "transform type should not be empty"
    );
    debug_assert!(
        find_spec(check.type_name).is_some(),
        "only known transforms should be checked"
    );
    let column = check.column;
    let description = check.description;
    let matches = |segments: &[&str]| description_matches_segments(description, segments);
    match (check.type_name, check.args) {
        ("UpperCase", []) => matches(&["Convert ", column, " to uppercase"]),
        ("LowerCase", []) => matches(&["Convert ", column, " to lowercase"]),
        ("Trim", []) => matches(&["Trim whitespace from ", column]),
        ("Length", []) => matches(&["Length of ", column]),
        ("Capitalize", []) => matches(&["Capitalize ", column]),
        ("NormalizeWhitespace", []) => matches(&["Normalize whitespace in ", column]),
        ("RemoveNonAlphanumeric", []) => matches(&["Remove non-alphanumeric from ", column]),
        ("Substring", [StdlibArg::Int(_), StdlibArg::Int(_)]) => {
            matches(&["Substring of ", column])
        }
        ("RegexReplace", [StdlibArg::Str(pattern), StdlibArg::Str(_)]) => {
            matches(&["Replace ", pattern, " in ", column])
        }
        ("Split", [StdlibArg::Str(_), StdlibArg::Int(_)]) => matches(&["Split ", column]),
        ("Round", [StdlibArg::Int(places)]) => {
            (0..=10).contains(places) && description == format!("Round {column} to {places} places")
        }
        ("Ceil", []) => matches(&["Ceil ", column]),
        ("Floor", []) => matches(&["Floor ", column]),
        ("Abs", []) => matches(&["Absolute value of ", column]),
        ("ParseDate", [StdlibArg::Str(_)]) => matches(&["Parse date in ", column]),
        ("FormatDate", [StdlibArg::Str(_)]) => matches(&["Format date in ", column]),
        ("AddDays", [StdlibArg::Int(days)]) => {
            description == format!("Add {days} days to {column}")
        }
        ("ExtractYear", []) => matches(&["Extract year from ", column]),
        ("ExtractMonth", []) => matches(&["Extract month from ", column]),
        ("ExtractDay", []) => matches(&["Extract day from ", column]),
        ("RenameColumn", [StdlibArg::Str(target)]) => matches(&["Rename ", column, " to ", target]),
        ("FillNull", [StdlibArg::Str(_)]) => matches(&["Fill nulls in ", column]),
        ("ToString", []) => matches(&["Convert ", column, " to string"]),
        ("ToInt", []) => matches(&["Convert ", column, " to integer"]),
        ("ToFloat", []) => matches(&["Convert ", column, " to float"]),
        ("ComputedColumn", [StdlibArg::Str(expr), StdlibArg::Str(output)]) => {
            column == *output && matches(&["Computed: ", expr])
        }
        ("ConditionalSplit", [StdlibArg::Str(predicate)]) => {
            column == "*" && matches(&["Split on ", predicate])
        }
        _ => false,
    }
}

/// Classify only records identical to the chosen helper's output.
/// Other records must be rendered whole to preserve authored fields.
fn classify_pipeline(transform: &serde_json::Value) -> Option<TransformCall<'_>> {
    let fields = transform.as_object()?;
    let typ = transform.get("type")?.as_str()?;
    let column = transform.get("column")?.as_str()?;
    let description = transform.get("description")?.as_str()?;
    if transform.get("enabled")?.as_bool() != Some(true)
        || !transform.get("index")?.is_number()
        || !fields.keys().all(|key| {
            matches!(
                key.as_str(),
                "type" | "column" | "description" | "enabled" | "index" | "params"
            )
        })
    {
        return None;
    }
    let (pipeline_fn, _, param_spec) = find_spec(typ)?;
    if pipeline_fn.is_empty() {
        return None;
    }
    debug_assert!(!typ.is_empty(), "matched transform type must be non-empty");
    debug_assert!(
        !pipeline_fn.is_empty(),
        "matched pipeline helper must be non-empty"
    );
    let params = transform.get("params");
    let pipeline_param_spec = match typ {
        "FillNull" => &[ParamExtract::Str("value")][..],
        _ => param_spec,
    };
    let args = extract_pipeline_args(params, pipeline_param_spec)?;
    if !pipeline_description_matches(PipelineDescriptionCheck {
        type_name: typ,
        column,
        args: &args,
        description,
    }) {
        return None;
    }
    Some(TransformCall {
        column,
        call: StdlibCall {
            fn_name: pipeline_fn,
            args,
        },
    })
}

fn extract_pipeline_args<'a>(
    params: Option<&'a serde_json::Value>,
    pipeline_param_spec: &[ParamExtract],
) -> Option<Vec<StdlibArg<'a>>> {
    if pipeline_param_spec.is_empty() {
        return params.is_none().then(Vec::new);
    }
    let params_value = params?;
    let params = params_value.as_object()?;
    if params.len() != pipeline_param_spec.len() {
        return None;
    }
    let args = extract_params(params_value, pipeline_param_spec)?;
    debug_assert_eq!(
        args.len(),
        pipeline_param_spec.len(),
        "extracted args must match param spec length"
    );
    debug_assert!(
        !pipeline_param_spec.is_empty(),
        "non-empty pipeline param spec expected"
    );
    for (spec, arg) in pipeline_param_spec.iter().zip(&args) {
        match (spec, arg) {
            (ParamExtract::Int(key), StdlibArg::Int(value))
                if params.get(*key).and_then(serde_json::Value::as_str)
                    != Some(value.to_string().as_str()) =>
            {
                return None;
            }
            (ParamExtract::Str(_), StdlibArg::Str(_))
            | (ParamExtract::Int(_), StdlibArg::Int(_)) => {}
            _ => return None,
        }
    }
    Some(args)
}
