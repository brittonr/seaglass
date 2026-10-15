pub fn generated_contract_artifact_path(family: &ContractFamily) -> String {
    family.generated_contract_path.to_string()
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn ensure_plan_metadata_present(plan: &DomainArtifactPlan) -> Result<(), ContractDomainError> {
    for (fact, value) in [
        ("domain id", plan.domain_id),
        ("owner domain", plan.owner_domain),
        ("generated artifact path", plan.generated_contract_path),
        ("generation command", plan.generation_command),
        ("validation command", plan.validation_command),
        ("compatibility behavior", plan.compatibility_behavior),
    ] {
        ensure_non_empty(RequiredFact {
            fact: MissingFact {
                domain_id: plan.domain_id,
                fact,
            },
            value,
        })?;
    }
    for (fact, values) in [
        ("fixture paths", plan.fixture_paths),
        ("failure modes", plan.failure_modes),
        ("allowed exceptions", plan.allowed_exceptions),
    ] {
        ensure_non_empty_slice(RequiredFactSlice {
            fact: MissingFact {
                domain_id: plan.domain_id,
                fact,
            },
            values,
        })?;
    }
    Ok(())
}

fn ensure_non_empty(input: RequiredFact<'_>) -> Result<(), ContractDomainError> {
    if input.value.trim().is_empty() {
        return Err(ContractDomainError::missing_fact(input.fact));
    }
    Ok(())
}

fn ensure_non_empty_slice(input: RequiredFactSlice<'_>) -> Result<(), ContractDomainError> {
    if input.values.is_empty() {
        return Err(ContractDomainError::missing_fact(input.fact));
    }
    if input.values.iter().any(|value| value.trim().is_empty()) {
        return Err(ContractDomainError::missing_fact(input.fact));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn ensure_equal(input: DomainMismatch<'_>) -> Result<(), ContractDomainError> {
    if input.expected == input.actual {
        return Ok(());
    }
    Err(ContractDomainError::mismatch(input))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn ensure_fixture_paths_match(
    domain_id: &str,
    family_fixture_paths: &[&str],
    plan_fixture_paths: &[&str],
) -> Result<(), ContractDomainError> {
    let mut expected_paths = family_fixture_paths.to_vec();
    expected_paths.sort_unstable();
    let mut actual_paths = plan_fixture_paths.to_vec();
    actual_paths.sort_unstable();
    if expected_paths == actual_paths {
        return Ok(());
    }
    let expected = expected_paths.join(", ");
    let actual = actual_paths.join(", ");
    Err(ContractDomainError::mismatch(DomainMismatch {
        domain_id,
        fact: "fixture paths",
        expected: &expected,
        actual: &actual,
    }))
}

fn ensure_plan_has_domain_command(input: DomainCommand<'_>) -> Result<(), ContractDomainError> {
    if input.command.contains(input.fact.domain_id) {
        return Ok(());
    }
    Err(ContractDomainError::mismatch(DomainMismatch {
        domain_id: input.fact.domain_id,
        fact: input.fact.fact,
        expected: "command naming the selected domain",
        actual: input.command,
    }))
}
