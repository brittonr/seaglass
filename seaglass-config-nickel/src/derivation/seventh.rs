pub fn generated_contract_artifacts() -> Vec<(String, String)> {
    let artifact_count = CONTRACT_FAMILIES
        .len()
        .saturating_add(REGISTRY_MANIFEST_ARTIFACT_COUNT);
    let mut artifacts = Vec::with_capacity(artifact_count);
    assert!(
        artifact_count >= CONTRACT_FAMILIES.len(),
        "capacity includes manifest"
    );
    assert!(
        artifact_count <= MAX_GENERATED_CONTRACT_ARTIFACTS,
        "rust-derived contract registry remains bounded"
    );
    let mut families: Vec<&ContractFamily> = CONTRACT_FAMILIES.iter().collect();
    families.sort_by_key(|family| family.id);
    for family in families {
        artifacts.push((
            generated_contract_artifact_path(family),
            generate_contract_family(family),
        ));
    }
    artifacts.push((
        REGISTRY_MANIFEST_CONTRACT_PATH.to_string(),
        generate_registry_manifest(),
    ));
    artifacts
}

const fn field(name: &'static str, contract: FieldContract, required: bool) -> ContractField {
    ContractField {
        name,
        contract,
        required,
    }
}

const fn def(name: &'static str, fields: &'static [ContractField]) -> ContractDef {
    ContractDef { name, fields }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn push_record_contract(output: &mut String, definition: &ContractDef, closed: bool, indent: &str) {
    assert!(
        !definition.name.is_empty(),
        "contract definition must be named"
    );
    assert!(
        !definition.fields.is_empty(),
        "contract fields must be bounded"
    );

    let mut fields: Vec<&ContractField> = definition.fields.iter().collect();
    fields.sort_by_key(|field| field.name);
    assert_eq!(
        fields.len(),
        definition.fields.len(),
        "field sorting must preserve cardinality"
    );
    assert!(
        fields.windows(2).all(|pair| pair[0].name < pair[1].name),
        "contract fields must be emitted in lexical order"
    );

    output.push_str("{\n");
    let field_indent = format!("{indent}  ");
    for field in fields {
        output.push_str(&field_indent);
        output.push_str(field.name);
        output.push_str(" | ");
        push_field_contract(output, &field.contract);
        if !field.required {
            output.push_str(" | optional");
        }
        output.push_str(",\n");
    }
    if !closed {
        output.push_str(&field_indent);
        output.push_str("..\n");
    }
    output.push_str(indent);
    output.push('}');
}

const MAX_NULLABLE_CONTRACT_DEPTH: usize = 8;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn push_field_contract(output: &mut String, contract: &FieldContract) {
    let mut nullable_depth = 0usize;
    let mut current = contract;
    for _ in 0..MAX_NULLABLE_CONTRACT_DEPTH {
        let FieldContract::Nullable(inner) = current else {
            break;
        };
        // A Rust `Option` without `skip_serializing_if` serializes as `null`, which
        // `| optional` alone does not accept (that only allows an absent field).
        output.push_str(
            "(std.contract.custom (fun label value => if value == null then 'Ok value else std.contract.check (",
        );
        nullable_depth = nullable_depth.saturating_add(1);
        current = inner;
    }
    debug_assert!(
        nullable_depth <= MAX_NULLABLE_CONTRACT_DEPTH,
        "nullable wrapper depth must remain bounded"
    );
    debug_assert!(
        !matches!(current, FieldContract::Nullable(_)),
        "nullable nesting depth exceeded static contract bound"
    );

    match current {
        FieldContract::String => output.push_str("String"),
        FieldContract::NonEmptyString => output.push_str("(fun label value => if std.is_string value && std.string.length (std.string.trim value) > 0 then value else std.contract.blame_with_message \"expected a non-empty string\" label)"),
        FieldContract::Bool => output.push_str("Bool"),
        FieldContract::Number => output.push_str("Number"),
        FieldContract::NonNegativeInteger => output.push_str("(fun label value => if std.is_number value && value >= 0 && value == std.number.floor value then value else std.contract.blame_with_message \"expected a non-negative integer\" label)"),
        FieldContract::Timestamp => output.push_str("(fun label value => if std.is_string value && std.string.is_match \"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\" value then value else std.contract.blame_with_message \"expected RFC3339-like timestamp\" label)"),
        FieldContract::Blake3Hex => {
            output.push_str("(fun label value => if std.is_string value && std.string.length value == ");
            output.push_str(&BLAKE3_HEX_LENGTH.to_string());
            output.push_str(" && std.string.is_match \"^[0-9a-f]+$\" value then value else std.contract.blame_with_message \"expected BLAKE3 hex digest\" label)");
        }
        FieldContract::UriLike => output.push_str("(fun label value => if std.is_string value && std.string.is_match \"^[A-Za-z][A-Za-z0-9+.-]*:.+$\" value then value else std.contract.blame_with_message \"expected URI-like string\" label)"),
        FieldContract::MimeLike => output.push_str("(fun label value => if std.is_string value && std.string.is_match \"^[A-Za-z0-9!#$&^_.+-]+/[A-Za-z0-9!#$&^_.+-]+$\" value then value else std.contract.blame_with_message \"expected MIME-like string\" label)"),
        FieldContract::Dyn => output.push_str("Dyn"),
        FieldContract::ExactNumber(expected) => {
            output.push_str("(fun label value => if value == ");
            output.push_str(&expected.to_string());
            output.push_str(
                " then value else std.contract.blame_with_message \"unexpected schema version\" label)",
            );
        }
        FieldContract::Array(item) => {
            output.push_str("Array ");
            push_named_contract(output, item);
        }
        FieldContract::Named(name) => push_named_contract(output, name),
        FieldContract::Enum(values) => push_enum_contract(output, values),
        FieldContract::Nullable(_) => output.push_str("Dyn"),
    }

    for _ in 0..nullable_depth {
        output.push_str(") label value))");
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn push_named_contract(output: &mut String, name: &str) {
    if matches!(name, "String" | "Bool" | "Number" | "Dyn") {
        output.push_str(name);
    } else {
        output.push('_');
        output.push_str(name);
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "renderer appends output and requires String growth authority"
    )
)]
fn push_enum_contract(output: &mut String, values: &[&str]) {
    output.push_str("(fun label value => if std.is_string value && std.array.elem value [");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            output.push_str(", ");
        }
        output.push('"');
        output.push_str(value);
        output.push('"');
    }
    output.push_str(
        "] then value else std.contract.blame_with_message \"unexpected enum tag\" label)",
    );
}
