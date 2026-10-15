pub fn generate_contract_family(family: &ContractFamily) -> String {
    assert!(
        !family.root_type.is_empty(),
        "root contract type is required"
    );
    assert!(
        family
            .definitions
            .iter()
            .any(|definition| definition.name == family.root_type),
        "root contract definition must exist in family"
    );

    let mut definitions: Vec<&ContractDef> = family.definitions.iter().collect();
    definitions.sort_by_key(|definition| definition.name);
    assert_eq!(
        definitions.len(),
        family.definitions.len(),
        "definition sorting must preserve cardinality"
    );
    assert!(
        definitions
            .windows(2)
            .all(|pair| pair[0].name < pair[1].name),
        "contract definitions must be emitted in lexical order"
    );

    let mut output = String::new();
    output.push_str("# Generated from Rust-owned Seaglass DTO contract metadata.\n");
    output.push_str("# Do not edit by hand; update derivation.rs and refresh.\n\n");
    output.push_str("let rec\n");
    for (index, definition) in definitions.iter().enumerate() {
        output.push_str("  _");
        output.push_str(definition.name);
        output.push_str(" = ");
        push_record_contract(&mut output, definition, family.closed, "  ");
        if index.saturating_add(1) == definitions.len() {
            output.push('\n');
        } else {
            output.push_str(",\n");
        }
    }
    output.push_str("in\n{\n");
    for definition in definitions {
        output.push_str("  ");
        output.push_str(definition.name);
        output.push_str(" = _");
        output.push_str(definition.name);
        output.push_str(",\n");
    }
    output.push_str("}\n");
    output
}

pub fn generate_registry_manifest() -> String {
    assert!(
        !CONTRACT_FAMILIES.is_empty(),
        "registry manifest must include contract families"
    );
    assert!(
        !NON_CANDIDATE_SURFACES.is_empty(),
        "registry manifest must record non-candidate boundaries"
    );
    let mut output = String::from("# Rust-derived Nickel contract registry artifacts.\n\n{\n");
    let mut families: Vec<&ContractFamily> = CONTRACT_FAMILIES.iter().collect();
    families.sort_by_key(|family| family.id);
    output.push_str("  families = {\n");
    for family in families {
        output.push_str("    ");
        push_quoted_string(&mut output, family.id);
        output.push_str(" = { source_truth = ");
        push_quoted_string(&mut output, family.source_truth);
        output.push_str(", root_type = ");
        push_quoted_string(&mut output, family.root_type);
        output.push_str(", rust_source_type = ");
        push_quoted_string(&mut output, family.rust_source_type);
        output.push_str(", rust_source_file = ");
        push_quoted_string(&mut output, family.rust_source_file);
        output.push_str(", generated_contract_path = ");
        push_quoted_string(&mut output, family.generated_contract_path);
        output.push_str(", fixture_paths = [");
        push_string_array(&mut output, family.fixture_paths);
        output.push_str("], generation_command = ");
        push_quoted_string(&mut output, family.generation_command);
        output.push_str(", validation_command = ");
        push_quoted_string(&mut output, family.validation_command);
        output.push_str(", closed = ");
        output.push_str(if family.closed { "true" } else { "false" });
        output.push_str(", versioned = ");
        output.push_str(if family.versioned { "true" } else { "false" });
        if let Some(plan) = selected_domain_artifact_plan_for_family(family.id) {
            output.push_str(", artifact_plan = ");
            push_domain_artifact_plan(&mut output, plan);
        }
        output.push_str(" },\n");
    }
    let mut surfaces: Vec<&NonCandidateSurface> = NON_CANDIDATE_SURFACES.iter().collect();
    surfaces.sort_by_key(|surface| surface.id);
    output.push_str("  },\n  non_candidates = {\n");
    for surface in surfaces {
        output.push_str("    ");
        push_quoted_string(&mut output, surface.id);
        output.push_str(" = { source_truth = ");
        push_quoted_string(&mut output, surface.source_truth);
        output.push_str(", reason = ");
        push_quoted_string(&mut output, surface.reason);
        output.push_str(" },\n");
    }
    output.push_str("  },\n}\n");
    output
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_quoted_string(output: &mut String, value: &str) {
    output.push('"');
    output.push_str(value);
    output.push('"');
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_domain_artifact_plan(output: &mut String, plan: &DomainArtifactPlan) {
    output.push_str("{ domain_id = ");
    push_quoted_string(output, plan.domain_id);
    output.push_str(", owner_domain = ");
    push_quoted_string(output, plan.owner_domain);
    output.push_str(", generated_contract_path = ");
    push_quoted_string(output, plan.generated_contract_path);
    output.push_str(", fixture_paths = [");
    push_string_array(output, plan.fixture_paths);
    output.push_str("], generation_command = ");
    push_quoted_string(output, plan.generation_command);
    output.push_str(", validation_command = ");
    push_quoted_string(output, plan.validation_command);
    output.push_str(", compatibility_behavior = ");
    push_quoted_string(output, plan.compatibility_behavior);
    output.push_str(", failure_modes = [");
    push_string_array(output, plan.failure_modes);
    output.push_str("], allowed_exceptions = [");
    push_string_array(output, plan.allowed_exceptions);
    output.push_str("] }");
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "renderer appends output and requires String growth authority"))]
fn push_string_array(output: &mut String, values: &[&str]) {
    let mut sorted_values: Vec<&str> = values.to_vec();
    sorted_values.sort_unstable();
    assert_eq!(
        sorted_values.len(),
        values.len(),
        "string array sorting must preserve cardinality"
    );
    for (index, value) in sorted_values.iter().enumerate() {
        if index > 0 {
            output.push_str(", ");
        }
        output.push('\"');
        output.push_str(value);
        output.push('\"');
    }
}
