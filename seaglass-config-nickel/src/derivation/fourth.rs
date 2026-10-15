pub fn contract_family(id: &str) -> Option<&'static ContractFamily> {
    CONTRACT_FAMILIES.iter().find(|family| family.id == id)
}

pub fn selected_domain_artifact_plans() -> &'static [DomainArtifactPlan] {
    SELECTED_DOMAIN_ARTIFACT_PLANS
}

pub fn domain_artifact_plan(
    domain_id: &str,
) -> Result<&'static DomainArtifactPlan, ContractDomainError> {
    selected_domain_artifact_plan_for_family(domain_id)
        .ok_or_else(|| ContractDomainError::missing_plan(domain_id))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn selected_domain_artifact_plan_for_family(
    domain_id: &str,
) -> Option<&'static DomainArtifactPlan> {
    SELECTED_DOMAIN_ARTIFACT_PLANS
        .iter()
        .find(|plan| plan.domain_id == domain_id)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn validate_domain_artifact_plan(
    plan: &DomainArtifactPlan,
) -> Result<&'static ContractFamily, ContractDomainError> {
    ensure_plan_metadata_present(plan)?;
    let family = contract_family(plan.domain_id)
        .ok_or_else(|| ContractDomainError::missing_family(plan.domain_id))?;
    ensure_equal(DomainMismatch {
        domain_id: plan.domain_id,
        fact: "generated artifact path",
        expected: family.generated_contract_path,
        actual: plan.generated_contract_path,
    })?;
    ensure_fixture_paths_match(plan.domain_id, family.fixture_paths, plan.fixture_paths)?;
    ensure_plan_has_domain_command(DomainCommand {
        fact: MissingFact {
            domain_id: plan.domain_id,
            fact: "generation command",
        },
        command: plan.generation_command,
    })?;
    ensure_plan_has_domain_command(DomainCommand {
        fact: MissingFact {
            domain_id: plan.domain_id,
            fact: "validation command",
        },
        command: plan.validation_command,
    })?;
    Ok(family)
}

pub fn generated_contract_artifacts_for_domain(
    domain_id: &str,
) -> Result<Vec<(String, String)>, ContractDomainError> {
    let plan = domain_artifact_plan(domain_id)?;
    let family = validate_domain_artifact_plan(plan)?;
    Ok(vec![(
        generated_contract_artifact_path(family),
        generate_contract_family(family),
    )])
}

pub fn non_candidate_surface(id: &str) -> Option<&'static NonCandidateSurface> {
    NON_CANDIDATE_SURFACES
        .iter()
        .find(|surface| surface.id == id)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn dyn_field_exception_inventory() -> Vec<DynFieldException> {
    let mut exceptions = Vec::with_capacity(CONTRACT_FAMILIES.len());
    for family in CONTRACT_FAMILIES {
        for definition in family.definitions {
            for field in definition.fields {
                if field_is_dynamic_exception(field) {
                    exceptions.push(DynFieldException {
                        family_id: family.id,
                        type_name: definition.name,
                        field_name: field.name,
                        source_truth_owner: family.source_truth,
                        rationale: dyn_field_rationale(family.id),
                        next_tightening_gate: dyn_field_next_tightening_gate(family.id),
                    });
                }
            }
        }
    }
    exceptions.sort_by_key(|exception| {
        (
            exception.family_id,
            exception.type_name,
            exception.field_name,
        )
    });
    exceptions
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn validate_dyn_field_exception_inventory() -> Result<(), String> {
    let exceptions = dyn_field_exception_inventory();
    if exceptions.is_empty() {
        return Err("expected reviewed Dyn field exceptions".to_string());
    }
    for exception in exceptions {
        for (fact, value) in [
            ("type", exception.type_name),
            ("field", exception.field_name),
            ("source truth owner", exception.source_truth_owner),
            ("rationale", exception.rationale),
            ("next tightening gate", exception.next_tightening_gate),
        ] {
            ensure_non_empty(RequiredFact {
                fact: MissingFact {
                    domain_id: exception.family_id,
                    fact,
                },
                value,
            })
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn dyn_field_budgets() -> &'static [DynFieldBudget] {
    DYN_FIELD_BUDGETS
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
pub fn validate_dyn_field_budget() -> Result<(), String> {
    validate_dyn_field_exception_inventory()?;
    for budget in DYN_FIELD_BUDGETS {
        let actual = dyn_field_count_for_family(budget.family_id);
        if actual > budget.max_dynamic_fields {
            return Err(format!(
                "Dyn budget exceeded for {}: actual {}, budget {}",
                budget.family_id, actual, budget.max_dynamic_fields
            ));
        }
        ensure_non_empty(RequiredFact {
            fact: MissingFact {
                domain_id: budget.family_id,
                fact: "next Dyn review gate",
            },
            value: budget.next_review_gate,
        })
        .map_err(|error| error.to_string())?;
    }
    for family in CONTRACT_FAMILIES {
        if DYN_FIELD_BUDGETS
            .iter()
            .any(|budget| budget.family_id == family.id)
        {
            continue;
        }
        return Err(format!(
            "missing Dyn budget for contract family {}",
            family.id
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn dyn_field_count_for_family(family_id: &str) -> usize {
    dyn_field_exception_inventory()
        .iter()
        .filter(|exception| exception.family_id == family_id)
        .count()
}

fn field_is_dynamic_exception(field: &ContractField) -> bool {
    matches!(
        field.contract,
        FieldContract::Dyn | FieldContract::Array("Dyn")
    )
}

fn dyn_field_rationale(family_id: &str) -> &'static str {
    match family_id {
        "agent-session" => {
            "agent-session runtime policy and patch payloads remain Rust-owned dynamic data"
        }
        "mcp" => {
            "MCP content and arguments are protocol payloads intentionally modeled as dynamic JSON"
        }
        "receipt" => "execution receipts preserve runtime plan/options/node payloads as audit JSON",
        _ => "dynamic field retained for compatibility with Rust-owned runtime payload",
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn dyn_field_next_tightening_gate(family_id: &str) -> &'static str {
    match family_id {
        "agent-session" => AGENT_SESSION_DYN_REVIEW_GATE,
        "mcp" => MCP_DYN_REVIEW_GATE,
        "receipt" => RECEIPT_DYN_REVIEW_GATE,
        _ => "define a source-owned schema before replacing this dynamic field",
    }
}
