//! Generate Nickel contracts from transformation and plugin metadata.
//!
//! Functional core: all functions are pure `Metadata → String` transforms.
//! No I/O, no registry access. Callers provide metadata.

use crate::nickel_utils::{escape_field_name, escape_nickel_string};

#[cfg(feature = "registry-contracts")]
use seaglass_registry_model::{ParameterDef, ParameterType, TransformationMetadata};
#[cfg(feature = "registry-contracts")]
use seaglass_types::plugin_limits::{
    MAX_CONTRACT_OUTPUT_ENTRIES, MAX_PARAMETERS_PER_TRANSFORMATION, MAX_TRANSFORMATION_NAME_BYTES,
};

#[cfg(feature = "registry-contracts")]
const PARAMS_CONTRACT_LITERAL_BYTES: usize = {
    let empty = "# Contract for \n{ params | { .. } | optional }".len();
    let non_empty = "# Contract for \n{\n  params | {\n    ,\n  },\n}".len();
    if non_empty > empty { non_empty } else { empty }
};

#[cfg(feature = "registry-contracts")]
const ALL_CONTRACTS_LITERAL_BYTES: usize = {
    let empty = "{}".len();
    let non_empty = "{\n,\n}".len();
    if non_empty > empty { non_empty } else { empty }
};

#[cfg(feature = "registry-contracts")]
const PLUGIN_CONTRACT_LITERAL_BYTES: usize = {
    let empty = "# Contract for plugin \n{ .. }".len();
    let non_empty = "# Contract for plugin \n{\n  ,\n}".len();
    if non_empty > empty { non_empty } else { empty }
};

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_VALIDATOR_LITERAL_BYTES: usize = {
    let empty = "fun label value => value".len();
    let non_empty = concat!(
        "fun label value =>\n",
        "  let t = value.\"type\" in\n",
        "  let has_params = std.record.has_field \"params\" value in\n",
        "  let p = if has_params then value.params else {} in\n",
        "  else\n",
        "    value"
    )
    .len();
    if non_empty > empty { non_empty } else { empty }
};

#[cfg(feature = "registry-contracts")]
const DYNAMIC_PIPELINE_CONTRACT_LITERAL_BYTES: usize = concat!(
    "fun label value =>\n",
    "    let checked = value | {\n",
    "      \"type\" | String,\n",
    "      column | String,\n",
    "      description | String | optional,\n",
    "      enabled | Bool | optional,\n",
    "      params | { .. } | optional,\n",
    "      where_clause | String | optional,\n",
    "      validate | { .. } | optional,\n",
    "      output_mode | optional,\n",
    "      index | Number | optional | default = 0,\n",
    "      ..\n",
    "    } in\n",
    "    let validate_params =  in\n",
    "    validate_params label checked"
)
.len();

#[cfg(feature = "registry-contracts")]
const PARAMS_CONTRACT_FIELD_SEPARATOR_BYTES: usize = ",\n    ".len();

#[cfg(feature = "registry-contracts")]
const PARAMS_BLOCK_LITERAL_BYTES: usize = {
    let empty = "{ params | { .. } | optional }".len();
    let non_empty = "{ params | {  } }".len();
    if non_empty > empty { non_empty } else { empty }
};

#[cfg(feature = "registry-contracts")]
const PARAMS_BLOCK_FIELD_SEPARATOR_BYTES: usize = ", ".len();

#[cfg(feature = "registry-contracts")]
const ALL_CONTRACT_ENTRY_LITERAL_BYTES: usize = "  ".len() + " = ".len();

#[cfg(feature = "registry-contracts")]
const ALL_CONTRACT_ENTRY_SEPARATOR_BYTES: usize = ",\n".len();

#[cfg(feature = "registry-contracts")]
const PLUGIN_CONTRACT_FIELD_SEPARATOR_BYTES: usize = ",\n  ".len();

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_VALIDATOR_BRANCH_LITERAL_BYTES: usize = concat!(
    "  else if t == \"\" then\n",
    "    if has_params then value & { params = p | { , .. } } else value"
)
.len();

#[cfg(feature = "registry-contracts")]
const TYPED_PARAMS_FIELD_SEPARATOR_BYTES: usize = ", ".len();

#[cfg(feature = "registry-contracts")]
const USIZE_LIMITS_MATCH_U32: bool = usize::BITS >= u32::BITS;

#[cfg(feature = "registry-contracts")]
fn limit_u32_to_usize(limit: u32) -> usize {
    assert!(
        USIZE_LIMITS_MATCH_U32,
        "usize must be able to hold u32 limits"
    );
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

#[cfg(feature = "registry-contracts")]
fn max_contract_output_entries_usize() -> usize {
    limit_u32_to_usize(MAX_CONTRACT_OUTPUT_ENTRIES)
}

#[cfg(feature = "registry-contracts")]
fn max_parameters_per_transformation_usize() -> usize {
    limit_u32_to_usize(MAX_PARAMETERS_PER_TRANSFORMATION)
}

#[cfg(feature = "registry-contracts")]
fn max_transformation_name_bytes_usize() -> usize {
    limit_u32_to_usize(MAX_TRANSFORMATION_NAME_BYTES)
}

#[cfg(feature = "registry-contracts")]
fn assert_metadata_list_within_bounds(metadata_list: &[TransformationMetadata]) {
    assert!(metadata_list.len() <= max_contract_output_entries_usize());
}

#[cfg(feature = "registry-contracts")]
fn assert_parameter_list_within_bounds(parameters: &[ParameterDef]) {
    assert!(parameters.len() <= max_parameters_per_transformation_usize());
}

#[cfg(feature = "registry-contracts")]
// Derived cap inputs: shared entry-count, parameter-count, and name-size limits
// bound metadata-controlled growth. Free-form direct inputs that reach output
// directly (`plugin_name`, `static_contract`, and default strings) contribute
// their actual lengths inside the calculators below.
fn assert_contract_output_within_bound(output: &str, cap: usize) {
    assert!(
        output.len() <= cap,
        "generated Nickel contract output exceeded derived bound"
    );
}

#[cfg(feature = "registry-contracts")]
fn params_contract_output_cap(meta: &TransformationMetadata) -> usize {
    let max_params = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    let parameter_count = meta.parameters.len().min(max_params);

    PARAMS_CONTRACT_LITERAL_BYTES
        .saturating_add(meta.name.len().min(max_name_bytes))
        .saturating_add(
            meta.parameters
                .iter()
                .take(max_params)
                .map(|param| param_contract_field_output_cap(param, max_name_bytes))
                .fold(0usize, |acc, len| acc.saturating_add(len)),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PARAMS_CONTRACT_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn all_contracts_output_cap(metadata_list: &[TransformationMetadata]) -> usize {
    let max_entries = max_contract_output_entries_usize();
    let max_params = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    let entry_count = metadata_list.len().min(max_entries);

    ALL_CONTRACTS_LITERAL_BYTES
        .saturating_add(
            metadata_list
                .iter()
                .take(max_entries)
                .map(|meta| {
                    ALL_CONTRACT_ENTRY_LITERAL_BYTES
                        .saturating_add(escaped_field_name_len(&meta.name, max_name_bytes))
                        .saturating_add(params_block_output_cap(
                            &meta.parameters,
                            max_params,
                            max_name_bytes,
                        ))
                })
                .fold(0usize, |acc, len| acc.saturating_add(len)),
        )
        .saturating_add(
            entry_count
                .saturating_sub(1)
                .saturating_mul(ALL_CONTRACT_ENTRY_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn plugin_contract_output_cap(plugin_name: &str, parameters: &[ParameterDef]) -> usize {
    let max_params = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();
    let parameter_count = parameters.len().min(max_params);
    let plugin_name_bytes = plugin_name.len().min(max_name_bytes);

    PLUGIN_CONTRACT_LITERAL_BYTES
        .saturating_add(plugin_name.len().min(plugin_name_bytes))
        .saturating_add(
            parameters
                .iter()
                .take(max_params)
                .map(|param| param_contract_field_output_cap(param, max_name_bytes))
                .fold(0usize, |acc, len| acc.saturating_add(len)),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PLUGIN_CONTRACT_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn transformation_validator_output_cap(metadata_list: &[TransformationMetadata]) -> usize {
    let max_entries = max_contract_output_entries_usize();
    let max_params = max_parameters_per_transformation_usize();
    let max_name_bytes = max_transformation_name_bytes_usize();

    let constrained_count = metadata_list
        .iter()
        .take(max_entries)
        .filter(|meta| !meta.parameters.is_empty())
        .count();

    TRANSFORMATION_VALIDATOR_LITERAL_BYTES
        .saturating_add(
            metadata_list
                .iter()
                .take(max_entries)
                .filter(|meta| !meta.parameters.is_empty())
                .map(|meta| {
                    TRANSFORMATION_VALIDATOR_BRANCH_LITERAL_BYTES
                        .saturating_add(
                            escape_nickel_string(&meta.name)
                                .len()
                                .min(max_name_bytes.saturating_mul(2)),
                        )
                        .saturating_add(typed_params_fields_output_cap(
                            &meta.parameters,
                            max_params,
                            max_name_bytes,
                        ))
                })
                .fold(0usize, |acc, len| acc.saturating_add(len)),
        )
        .saturating_add(constrained_count)
}

#[cfg(feature = "registry-contracts")]
fn dynamic_pipeline_contract_output_cap(
    static_contract: &str,
    metadata_list: &[TransformationMetadata],
) -> usize {
    DYNAMIC_PIPELINE_CONTRACT_LITERAL_BYTES
        .saturating_add(static_contract.len())
        .saturating_add(transformation_validator_output_cap(metadata_list))
}

/// Generate a Nickel contract string for a single transformation's `params` record.
///
/// Maps each `ParameterDef` to a typed Nickel field with optional/default annotations.
/// Transformations with no parameters produce `{ .. }` (open record, accepts anything).
#[cfg(feature = "registry-contracts")]
pub fn generate_params_contract(meta: &TransformationMetadata) -> String {
    assert!(meta.name.len() <= max_transformation_name_bytes_usize());
    assert_parameter_list_within_bounds(&meta.parameters);

    let output = if meta.parameters.is_empty() {
        format!(
            "# Contract for {name}\n{{ params | {{ .. }} | optional }}",
            name = meta.name
        )
    } else {
        let mut fields = Vec::with_capacity(meta.parameters.len());
        for param in &meta.parameters {
            fields.push(param_to_nickel_field(param));
        }

        let fields_str = fields.join(",\n    ");
        format!(
            "# Contract for {name}\n{{\n  params | {{\n    {fields_str},\n  }},\n}}",
            name = meta.name
        )
    };

    assert_contract_output_within_bound(&output, params_contract_output_cap(meta));
    output
}

/// Generate a combined contract record covering all transformations.
///
/// Produces a Nickel record keyed by transformation type name:
/// ```nickel
/// {
///   RegexReplace = { params | { pattern | String, replacement | String } },
///   Split = { params | { delimiter | String, index | String } },
///   ...
/// }
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_all_contracts(metadata_list: &[TransformationMetadata]) -> String {
    assert_metadata_list_within_bounds(metadata_list);

    let output = if metadata_list.is_empty() {
        "{}".to_string()
    } else {
        let mut entries = Vec::with_capacity(metadata_list.len());
        for meta in metadata_list {
            let params_block = generate_params_block(&meta.parameters);
            entries.push(format!(
                "  {name} = {params_block}",
                name = escape_field_name(&meta.name)
            ));
        }

        let entries_str = entries.join(",\n");
        format!("{{\n{entries_str},\n}}")
    };

    assert_contract_output_within_bound(&output, all_contracts_output_cap(metadata_list));
    output
}

/// Look up a single transformation's contract source by type name.
///
/// Returns `None` for unknown types. The returned string can be passed
/// to `evaluate_with_contract`.
#[cfg(feature = "registry-contracts")]
pub fn transformation_contract_source(
    transform_type: &str,
    metadata_list: &[TransformationMetadata],
) -> Option<String> {
    assert!(transform_type.len() <= max_transformation_name_bytes_usize());
    assert_metadata_list_within_bounds(metadata_list);

    metadata_list
        .iter()
        .find(|m| m.name == transform_type)
        .map(|meta| generate_params_contract(meta))
}

/// Generate a Nickel contract for a plugin's parameter schema.
///
/// Reuses the same `ParameterDef → Nickel field` mapping as transformation contracts.
/// Produces a standalone contract record:
/// ```nickel
/// { param1 | String, param2 | Number | optional, ... }
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_plugin_contract(plugin_name: &str, parameters: &[ParameterDef]) -> String {
    assert!(plugin_name.len() <= max_transformation_name_bytes_usize());
    assert_parameter_list_within_bounds(parameters);

    let output = if parameters.is_empty() {
        format!("# Contract for plugin {plugin_name}\n{{ .. }}")
    } else {
        let mut fields = Vec::with_capacity(parameters.len());
        for param in parameters {
            fields.push(param_to_nickel_field(param));
        }

        let fields_str = fields.join(",\n  ");
        format!("# Contract for plugin {plugin_name}\n{{\n  {fields_str},\n}}")
    };

    assert_contract_output_within_bound(
        &output,
        plugin_contract_output_cap(plugin_name, parameters),
    );
    output
}

/// Generate a Nickel validator function that matches on `type` and applies
/// the correct params contract for each known transformation.
///
/// Produces a Nickel `fun label value =>` contract that can replace the
/// open `params | { .. }` in the pipeline's Transformation contract.
/// Unknown transformation types pass through without validation.
///
/// Example output:
/// ```nickel
/// fun label value =>
///   let t = value."type" in
///   if t == "RegexReplace" then
///     value | { params | { pattern | String, replacement | String } }
///   else if t == "Split" then
///     value | { params | { delimiter | String } }
///   else
///     value
/// ```
#[cfg(feature = "registry-contracts")]
pub fn generate_transformation_validator(metadata_list: &[TransformationMetadata]) -> String {
    assert_metadata_list_within_bounds(metadata_list);

    // Only generate branches for transformations with actual parameter constraints.
    // No-param transforms use `{ .. }` which adds no value over the base contract.
    let constrained: Vec<_> = metadata_list
        .iter()
        .filter(|m| !m.parameters.is_empty())
        .collect();

    let output = if constrained.is_empty() {
        "fun label value => value".to_string()
    } else {
        let mut lines = Vec::with_capacity(constrained.len() + 6);
        lines.push("fun label value =>".to_string());
        lines.push("  let t = value.\"type\" in".to_string());
        // Guard: params may be absent (contract marks it optional).
        // When absent, skip per-type param validation entirely.
        lines.push("  let has_params = std.record.has_field \"params\" value in".to_string());
        lines.push("  let p = if has_params then value.params else {} in".to_string());

        for (i, meta) in constrained.iter().enumerate() {
            let name = escape_nickel_string(&meta.name);
            let params_fields = generate_typed_params_fields(&meta.parameters);
            let keyword = if i == 0 { "if" } else { "else if" };
            lines.push(format!("  {keyword} t == \"{name}\" then"));
            // Only validate params if present — transforms can get their config
            // from top-level fields (e.g., where_clause) instead of params.
            lines.push(format!(
                "    if has_params then value & {{ params = p | {{ {params_fields}, .. }} }} else value"
            ));
        }

        lines.push("  else".to_string());
        lines.push("    value".to_string());
        lines.join("\n")
    };

    assert_contract_output_within_bound(
        &output,
        transformation_validator_output_cap(metadata_list),
    );
    output
}

/// Build a complete dynamic pipeline contract that includes per-transformation
/// parameter validation.
///
/// Takes the static pipeline contract source and the transformation metadata,
/// and produces a new contract where the `Transformation` type validates
/// params based on the `type` field.
///
/// The static contract's `params | { .. } | optional` is replaced with a
/// reference to the generated validator.
#[cfg(feature = "registry-contracts")]
pub fn build_dynamic_pipeline_contract(
    static_contract: &str,
    metadata_list: &[TransformationMetadata],
) -> String {
    assert_metadata_list_within_bounds(metadata_list);

    let validator = generate_transformation_validator(metadata_list);

    // Inject the validator as a let-binding before the contract body,
    // and replace the open params record with a validator application.
    //
    // Strategy: wrap the static contract in a let-block that defines
    // TransformValidator, then replace `params | { .. } | optional`
    // with `params | { .. } | optional` AND add a whole-transformation
    // validator. We apply it by replacing the Transformation definition.
    //
    // The static contract defines:
    //   Transformation = { "type" | String, ..., params | { .. } | optional, ... }
    //
    // We replace it with:
    //   Transformation = __sg_tv__,
    // And define __sg_tv__ as a contract that validates structure + typed params.

    // Build the replacement Transformation contract that:
    // 1. Checks structural fields (type, column, etc.) — same as static
    // 2. Validates params based on type — via the generated validator
    // Build a wrapper contract that applies structural checks first,
    // then dispatches on `type` for per-transformation params validation.
    let typed_transformation = format!(
        r#"fun label value =>
    let checked = value | {{
      "type" | String,
      column | String,
      description | String | optional,
      enabled | Bool | optional,
      params | {{ .. }} | optional,
      where_clause | String | optional,
      validate | {{ .. }} | optional,
      output_mode | optional,
      index | Number | optional | default = 0,
      ..
    }} in
    let validate_params = {validator} in
    validate_params label checked"#
    );

    // Replace the Transformation definition in the static contract.
    // The static contract has:
    //   Transformation = { ... },
    // We replace it with our function contract.

    let output = replace_transformation_definition(static_contract, &typed_transformation);
    assert_contract_output_within_bound(
        &output,
        dynamic_pipeline_contract_output_cap(static_contract, metadata_list),
    );
    output
}

/// Replace the `Transformation = { ... },` definition in the contract source
/// with a new definition.
#[cfg(feature = "registry-contracts")]
fn replace_transformation_definition(contract: &str, new_def: &str) -> String {
    // Find "Transformation = {" and match to its closing "},"
    // This is a simple brace-depth parser.
    let marker = "Transformation = {";
    let start = match contract.find(marker) {
        Some(pos) => pos,
        None => return contract.to_string(), // Can't find it — return unchanged
    };

    let after_eq = start + "Transformation = ".len();
    let rest = &contract[after_eq..];

    // Find the matching close brace
    let mut depth = 0i32;
    let mut end_offset = 0;
    for (i, ch) in rest.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end_offset = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }

    if end_offset == 0 {
        return contract.to_string(); // Couldn't find matching brace
    }

    // Build replacement: "Transformation = <new_def>"
    let before = &contract[..start];
    let after = &contract[after_eq + end_offset..];

    format!("{before}Transformation = {new_def}{after}")
}

// --- Internal helpers ---

#[cfg(feature = "registry-contracts")]
fn escaped_field_name_len(name: &str, max_name_bytes: usize) -> usize {
    escape_field_name(name)
        .len()
        .min(max_name_bytes.saturating_mul(2).saturating_add(2))
}

#[cfg(feature = "registry-contracts")]
fn param_contract_field_output_cap(param: &ParameterDef, max_name_bytes: usize) -> usize {
    let mut len =
        escaped_field_name_len(&param.name, max_name_bytes).saturating_add(" | String".len());

    if !param.required {
        len = len.saturating_add(" | optional".len());
    }

    if let Some(default) = &param.default_value {
        len = len
            .saturating_add(" | default = \"\"".len())
            .saturating_add(escape_nickel_string(default).len());
    }

    len
}

#[cfg(feature = "registry-contracts")]
fn params_block_output_cap(
    parameters: &[ParameterDef],
    max_params: usize,
    max_name_bytes: usize,
) -> usize {
    let parameter_count = parameters.len().min(max_params);

    PARAMS_BLOCK_LITERAL_BYTES
        .saturating_add(
            parameters
                .iter()
                .take(max_params)
                .map(|param| param_contract_field_output_cap(param, max_name_bytes))
                .fold(0usize, |acc, len| acc.saturating_add(len)),
        )
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(PARAMS_BLOCK_FIELD_SEPARATOR_BYTES),
        )
}

#[cfg(feature = "registry-contracts")]
fn typed_params_fields_output_cap(
    parameters: &[ParameterDef],
    max_params: usize,
    max_name_bytes: usize,
) -> usize {
    let parameter_count = parameters.len().min(max_params);

    parameters
        .iter()
        .take(max_params)
        .map(|param| {
            escaped_field_name_len(&param.name, max_name_bytes)
                .saturating_add(" | String | optional".len())
        })
        .fold(0usize, |acc, len| acc.saturating_add(len))
        .saturating_add(
            parameter_count
                .saturating_sub(1)
                .saturating_mul(TYPED_PARAMS_FIELD_SEPARATOR_BYTES),
        )
}

/// Convert a `ParameterDef` to a Nickel field declaration string.
///
/// Examples:
///   `pattern | String`
///   `flags | String | optional | default = ""`
///   `count | Number | optional`
#[cfg(feature = "registry-contracts")]
fn param_to_nickel_field(param: &ParameterDef) -> String {
    assert!(param.name.len() <= max_transformation_name_bytes_usize());

    let name = escape_field_name(&param.name);
    let type_str = param_type_to_nickel(&param.param_type);

    let mut field = format!("{name} | {type_str}");

    if !param.required {
        field.push_str(" | optional");
    }

    if let Some(ref default) = param.default_value {
        let escaped = escape_nickel_string(default);
        // Default values are always strings in ParameterDef, emit as Nickel strings
        field.push_str(&format!(" | default = \"{escaped}\""));
    }

    field
}

/// Map `ParameterType` to Nickel type annotation.
///
/// In pipeline context, ALL param values are serialized as strings
/// (Rust `HashMap<String, String>`). Number/Integer/Boolean params
/// are string-encoded and validated at execution time. The Nickel
/// contract uses `String` for all types — the Rust-side
/// `contract_validation` module handles format checks (numeric ranges,
/// valid regex, allowed enum values, etc.).
#[cfg(feature = "registry-contracts")]
fn param_type_to_nickel(pt: &ParameterType) -> &'static str {
    match pt {
        ParameterType::String => "String",
        ParameterType::Number { .. } => "String",
        ParameterType::Integer { .. } => "String",
        ParameterType::Boolean => "String",
        ParameterType::Column => "String",
        ParameterType::Regex => "String",
        ParameterType::DateFormat => "String",
        ParameterType::Enum { .. } => "String",
    }
}

/// Generate typed field declarations for params in the dynamic validator.
///
/// All fields are emitted as optional — the Nickel contract validates types,
/// while the Rust executor validates required-ness at runtime. This avoids
/// false rejections when config uses alternative locations (e.g., `where_clause`
/// at the transform level instead of `params.condition`).
///
/// Example output: `pattern | String | optional, replacement | String | optional`
#[cfg(feature = "registry-contracts")]
fn generate_typed_params_fields(parameters: &[ParameterDef]) -> String {
    parameters
        .iter()
        .map(|p| {
            let name = escape_field_name(&p.name);
            let type_str = param_type_to_nickel(&p.param_type);
            // Always optional in the validator — Rust checks required-ness.
            format!("{name} | {type_str} | optional")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Generate the `{ params | { ... } }` block for a transformation's parameters.
#[cfg(feature = "registry-contracts")]
fn generate_params_block(parameters: &[ParameterDef]) -> String {
    if parameters.is_empty() {
        return "{ params | { .. } | optional }".to_string();
    }

    let mut fields = Vec::with_capacity(parameters.len());
    for param in parameters {
        fields.push(param_to_nickel_field(param));
    }

    let fields_str = fields.join(", ");
    format!("{{ params | {{ {fields_str} }} }}")
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_text(len: usize) -> String {
    "\"".repeat(len)
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_param(max_name_bytes: usize) -> ParameterDef {
    use seaglass_registry_model::{ParameterType, UiHint};

    ParameterDef {
        name: worst_case_text(max_name_bytes),
        param_type: ParameterType::String,
        required: false,
        default_value: Some(worst_case_text(max_name_bytes)),
        description: String::new(),
        validation: None,
        ui_hint: UiHint::TextField,
    }
}

#[cfg(all(test, feature = "registry-contracts"))]
fn worst_case_metadata(name: String, parameters: Vec<ParameterDef>) -> TransformationMetadata {
    use seaglass_registry_model::{MemoryHints, PerformanceHints, TransformationCategory};

    TransformationMetadata {
        name,
        category: TransformationCategory::String,
        description: String::new(),
        parameters,
        output_modes: Vec::new(),
        examples: Vec::new(),
        validation_rules: Vec::new(),
        performance_hints: PerformanceHints::default(),
        memory_hints: MemoryHints::default(),
    }
}

#[cfg(all(test, feature = "registry-contracts"))]
pub(crate) fn contract_output_bound_proof() {
    use crate::contracts;

    let max_name_bytes = max_transformation_name_bytes_usize();
    let max_entries = max_contract_output_entries_usize();
    let max_params = max_parameters_per_transformation_usize();

    let parameters = (0..max_params)
        .map(|_| worst_case_param(max_name_bytes))
        .collect::<Vec<_>>();
    let transform_name = worst_case_text(max_name_bytes);
    let metadata = worst_case_metadata(transform_name.clone(), parameters.clone());
    let metadata_list = vec![metadata.clone(); max_entries];
    let plugin_name = worst_case_text(max_name_bytes);
    let static_contract = contracts::PIPELINE;

    let params_contract = generate_params_contract(&metadata);
    assert!(
        params_contract.len() <= params_contract_output_cap(&metadata),
        "params contract length {} exceeded cap {}",
        params_contract.len(),
        params_contract_output_cap(&metadata)
    );

    let all_contracts = generate_all_contracts(&metadata_list);
    assert!(
        all_contracts.len() <= all_contracts_output_cap(&metadata_list),
        "all-contracts length {} exceeded cap {}",
        all_contracts.len(),
        all_contracts_output_cap(&metadata_list)
    );

    let looked_up = transformation_contract_source(&transform_name, &metadata_list)
        .expect("worst-case transform should be present");
    assert!(
        looked_up.len() <= params_contract_output_cap(&metadata),
        "lookup contract length {} exceeded cap {}",
        looked_up.len(),
        params_contract_output_cap(&metadata)
    );

    let plugin_contract = generate_plugin_contract(&plugin_name, &parameters);
    assert!(
        plugin_contract.len() <= plugin_contract_output_cap(&plugin_name, &parameters),
        "plugin contract length {} exceeded cap {}",
        plugin_contract.len(),
        plugin_contract_output_cap(&plugin_name, &parameters)
    );

    let validator = generate_transformation_validator(&metadata_list);
    assert!(
        validator.len() <= transformation_validator_output_cap(&metadata_list),
        "validator length {} exceeded cap {}",
        validator.len(),
        transformation_validator_output_cap(&metadata_list)
    );

    let dynamic_contract = build_dynamic_pipeline_contract(static_contract, &metadata_list);
    assert!(
        dynamic_contract.len()
            <= dynamic_pipeline_contract_output_cap(static_contract, &metadata_list),
        "dynamic contract length {} exceeded cap {}",
        dynamic_contract.len(),
        dynamic_pipeline_contract_output_cap(static_contract, &metadata_list)
    );
}
