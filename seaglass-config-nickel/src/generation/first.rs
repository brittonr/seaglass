#[cfg(feature = "registry-contracts")]
const PARAMS_CONTRACT_LITERAL_BYTES: usize = {
    let empty = "# Contract for \n{ params | { .. } | optional }".len();
    let non_empty = "# Contract for \n{\n  params | {\n    ,\n  },\n}".len();
    if non_empty > empty {
        non_empty
    } else {
        empty
    }
};

#[cfg(feature = "registry-contracts")]
const ALL_CONTRACTS_LITERAL_BYTES: usize = {
    let empty = "{}".len();
    let non_empty = "{\n,\n}".len();
    if non_empty > empty {
        non_empty
    } else {
        empty
    }
};

#[cfg(feature = "registry-contracts")]
const PLUGIN_CONTRACT_LITERAL_BYTES: usize = {
    let empty = "# Contract for plugin \n{ .. }".len();
    let non_empty = "# Contract for plugin \n{\n  ,\n}".len();
    if non_empty > empty {
        non_empty
    } else {
        empty
    }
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
    if non_empty > empty {
        non_empty
    } else {
        empty
    }
};

#[cfg(feature = "registry-contracts")]
const DYNAMIC_PIPELINE_CONTRACT_LITERAL_BYTES: usize = concat!(
    "\n\n  _TransformationParamsValidator = ,\n",
    "\n\n  _TransformationStrictDynamic = fun label value =>\n",
    "    let checked = value | _TransformationStrict in\n",
    "    _TransformationParamsValidator label checked,\n",
    "\n\n  _TransformationDynamic = fun label value =>\n",
    "    let checked = value | Transformation in\n",
    "    _TransformationParamsValidator label checked,\n"
)
.len();

#[cfg(feature = "registry-contracts")]
const DYNAMIC_PIPELINE_ARRAY_REFERENCE_BYTES: usize = concat!(
    "transformations | Array _TransformationStrictDynamic | optional,",
    "transformations | Array _TransformationDynamic | optional,"
)
.len();

#[cfg(feature = "registry-contracts")]
const PARAMS_CONTRACT_FIELD_SEPARATOR_BYTES: usize = ",\n    ".len();

#[cfg(feature = "registry-contracts")]
const PARAMS_BLOCK_LITERAL_BYTES: usize = {
    let empty = "{ params | { .. } | optional }".len();
    let non_empty = "{ params | {  } }".len();
    if non_empty > empty {
        non_empty
    } else {
        empty
    }
};

#[cfg(feature = "registry-contracts")]
const PARAMS_BLOCK_FIELD_SEPARATOR_BYTES: usize = ", ".len();

#[cfg(feature = "registry-contracts")]
const ALL_CONTRACT_ENTRY_LITERAL_BYTES: usize = "  ".len().saturating_add(" = ".len());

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
const TRANSFORMATION_VALIDATOR_FIXED_LINE_COUNT: usize = 6;

#[cfg(feature = "registry-contracts")]
const ESCAPED_NAME_WORST_CASE_MULTIPLIER: usize = 2;

#[cfg(feature = "registry-contracts")]
const QUOTED_FIELD_DELIMITER_BYTES: usize = 2;

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_STRICT_DEFINITION_MARKER: &str = "_TransformationStrict = {";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_STRICT_DEFINITION_PREFIX: &str = "_TransformationStrict = ";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_DEFINITION_MARKER: &str = "Transformation = {";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_DEFINITION_PREFIX: &str = "Transformation = ";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_STRICT_ARRAY_REFERENCE: &str =
    "transformations | Array _TransformationStrict | optional,";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_STRICT_DYNAMIC_ARRAY_REFERENCE: &str =
    "transformations | Array _TransformationStrictDynamic | optional,";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_ARRAY_REFERENCE: &str = "transformations | Array Transformation | optional,";

#[cfg(feature = "registry-contracts")]
const TRANSFORMATION_DYNAMIC_ARRAY_REFERENCE: &str =
    "transformations | Array _TransformationDynamic | optional,";

#[cfg(feature = "registry-contracts")]
const DEFINITION_SEPARATOR: &str = ",";

#[cfg(feature = "registry-contracts")]
#[derive(Clone, Copy)]
struct NameParameterBounds {
    max_parameter_count: usize,
    max_name_bytes: usize,
}

#[cfg(feature = "registry-contracts")]
const USIZE_LIMITS_MATCH_U32: bool = usize::BITS >= u32::BITS;

#[cfg(feature = "registry-contracts")]
struct U32Limit(u32);

#[cfg(feature = "registry-contracts")]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn limit_u32_to_usize(limit: U32Limit) -> usize {
    assert!(
        USIZE_LIMITS_MATCH_U32,
        "usize must be able to hold u32 limits"
    );
    match usize::try_from(limit.0) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

#[cfg(feature = "registry-contracts")]
fn max_contract_output_entries_usize() -> usize {
    limit_u32_to_usize(U32Limit(
        seaglass_types::plugin_limits::MAX_CONTRACT_OUTPUT_ENTRIES,
    ))
}

#[cfg(feature = "registry-contracts")]
fn max_parameters_per_transformation_usize() -> usize {
    limit_u32_to_usize(U32Limit(
        seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION,
    ))
}

#[cfg(feature = "registry-contracts")]
fn max_transformation_name_bytes_usize() -> usize {
    limit_u32_to_usize(U32Limit(
        seaglass_types::plugin_limits::MAX_TRANSFORMATION_NAME_BYTES,
    ))
}

#[cfg(feature = "registry-contracts")]
fn assert_metadata_list_within_bounds(metadata_list: &[seaglass_registry_model::TransformationMetadata]) {
    assert!(metadata_list.len() <= max_contract_output_entries_usize());
}

#[cfg(feature = "registry-contracts")]
fn assert_parameter_list_within_bounds(parameters: &[seaglass_registry_model::ParameterDef]) {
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
