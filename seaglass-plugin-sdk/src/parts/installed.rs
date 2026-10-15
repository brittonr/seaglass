fn installed_provider_identity(
    input: &InstalledPluginStatusInput,
    summary: Option<&PluginStatusSummary>,
) -> InstalledProviderIdentityStatus {
    InstalledProviderIdentityStatus {
        name: summary
            .map(|summary| summary.provider_name.clone())
            .unwrap_or_else(|| input.provider_name.clone()),
        version: summary
            .map(|summary| summary.provider_version.clone())
            .or_else(|| input.provider_version.clone()),
        display_name: input
            .manifest
            .as_ref()
            .map(|manifest| manifest.provider.display_name.clone())
            .or_else(|| input.display_name.clone()),
    }
}

fn installed_manifest_state(manifest: Option<&PluginManifest>) -> OperatorState {
    if manifest.is_some() {
        present_state("manifest decoded from installed provider state")
    } else {
        not_provided_state("manifest facts were not supplied")
    }
}

fn installed_policy_state(host_policy: Option<&HostPluginPolicy>) -> OperatorState {
    if let Some(policy) = host_policy {
        OperatorState {
            state: STATUS_PRESENT.to_string(),
            summary: host_policy_fingerprint(policy),
        }
    } else {
        not_configured_state("host policy was not supplied")
    }
}

fn installed_capabilities(manifest: Option<&PluginManifest>) -> Vec<ProviderCapability> {
    let Some(manifest) = manifest else {
        return Vec::new();
    };
    let fixture = PluginConformanceFixture {
        manifest: manifest.clone(),
        validate_response: validate_ok(TableSchema { fields: Vec::new() }),
        plan_response: PlanResponse {
            plan: None,
            diagnostics: Vec::new(),
        },
    };
    status_capabilities(&fixture)
}

fn cache_state_from_receipt(receipt: Option<&ExecutionReceipt>) -> OperatorState {
    let Some(receipt) = receipt else {
        return not_provided_state("no receipt cache decision was supplied");
    };
    let mut summary = format!("{:?}", receipt.cache_decision);
    if let Some(reason) = receipt.cache_denial_reason {
        summary.push_str(&format!(" ({reason:?})"));
    }
    OperatorState {
        state: STATUS_PRESENT.to_string(),
        summary,
    }
}

fn inspect_operations(operations: &[OperationMetadata]) -> Vec<PluginInspectOperationReport> {
    let mut reports: Vec<PluginInspectOperationReport> = operations
        .iter()
        .map(|operation| PluginInspectOperationReport {
            name: operation.name.clone(),
            capabilities: sorted_capabilities(operation.capabilities.clone()),
            deterministic: operation.deterministic,
        })
        .collect();
    reports.sort_by(|left, right| left.name.cmp(&right.name));
    reports
}

fn inspect_endpoints(endpoints: &[EndpointMetadata]) -> Vec<PluginInspectEndpointReport> {
    let mut reports: Vec<PluginInspectEndpointReport> = endpoints
        .iter()
        .map(|endpoint| PluginInspectEndpointReport {
            name: redact_plugin_status_value(&endpoint.name),
            mode: endpoint.mode,
            capabilities: sorted_capabilities(endpoint.capabilities.clone()),
        })
        .collect();
    reports.sort_by(|left, right| left.name.cmp(&right.name));
    reports
}

fn requested_capabilities(fixture: &PluginConformanceFixture) -> Vec<ProviderCapability> {
    let mut capabilities = fixture.validate_response.requested_capabilities.clone();
    if let Some(plan) = &fixture.plan_response.plan {
        capabilities.extend(plan.required_capabilities.iter().copied());
    }
    sorted_capabilities(capabilities)
}

fn sorted_capabilities(mut capabilities: Vec<ProviderCapability>) -> Vec<ProviderCapability> {
    capabilities.sort();
    capabilities.dedup();
    capabilities
}

fn status_capabilities(fixture: &PluginConformanceFixture) -> Vec<ProviderCapability> {
    let mut capabilities = fixture.manifest.provider.capabilities.clone();
    for operation in &fixture.manifest.operations {
        capabilities.extend(operation.capabilities.iter().copied());
    }
    for endpoint in &fixture.manifest.source_endpoints {
        capabilities.extend(endpoint.capabilities.iter().copied());
    }
    for endpoint in &fixture.manifest.sink_endpoints {
        capabilities.extend(endpoint.capabilities.iter().copied());
    }
    capabilities.extend(requested_capabilities(fixture));
    sorted_capabilities(capabilities)
}

fn denied_capabilities(
    capabilities: &[ProviderCapability],
    host_policy: &HostPluginPolicy,
) -> Vec<ProviderCapability> {
    capabilities
        .iter()
        .copied()
        .filter(|capability| !host_policy.allowed_capabilities.contains(capability))
        .collect()
}

fn capability_groups(
    capabilities: &[ProviderCapability],
    denied_capabilities: &[ProviderCapability],
) -> Vec<OperatorCapabilityGroup> {
    let risks = [
        CapabilityRisk::PurePlanning,
        CapabilityRisk::DataPlane,
        CapabilityRisk::HostAuthority,
        CapabilityRisk::ExternalAuthority,
        CapabilityRisk::RuntimeEscapeHatch,
    ];
    let mut groups = Vec::with_capacity(risks.len());
    for risk in risks {
        let group_capabilities: Vec<ProviderCapability> = capabilities
            .iter()
            .copied()
            .filter(|capability| capability_risk(*capability) == risk)
            .collect();
        if group_capabilities.is_empty() {
            continue;
        }
        let is_denied = group_capabilities
            .iter()
            .any(|capability| denied_capabilities.contains(capability));
        groups.push(OperatorCapabilityGroup {
            risk,
            authority_bearing: risk != CapabilityRisk::PurePlanning,
            capabilities: group_capabilities,
            next_step: capability_next_step(risk, is_denied),
        });
    }
    debug_assert!(groups.len() <= risks.len());
    debug_assert!(groups.iter().all(|group| !group.capabilities.is_empty()));
    groups
}
