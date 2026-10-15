pub fn inspect_fixture(fixture: &PluginConformanceFixture) -> PluginInspectReport {
    let host_policy = HostPluginPolicy::declarative_only(default_sdk_limits());
    let summary = summarize_plugin_status(&fixture.manifest, &host_policy);
    let report = PluginInspectReport {
        provider: ProviderOperationProviderReport {
            name: summary.provider_name,
            version: summary.provider_version,
            display_name: fixture.manifest.provider.display_name.clone(),
        },
        abi_version: summary.abi_version,
        adapter: summary.adapter,
        product_kind: summary.product_kind,
        support_status: summary.support_status,
        capabilities: summary.capabilities,
        operations: inspect_operations(&fixture.manifest.operations),
        source_endpoints: inspect_endpoints(&fixture.manifest.source_endpoints),
        sink_endpoints: inspect_endpoints(&fixture.manifest.sink_endpoints),
        requested_capabilities: requested_capabilities(fixture),
    };
    debug_assert_eq!(report.operations.len(), fixture.manifest.operations.len());
    debug_assert_eq!(
        report
            .source_endpoints
            .len()
            .saturating_add(report.sink_endpoints.len()),
        fixture
            .manifest
            .source_endpoints
            .len()
            .saturating_add(fixture.manifest.sink_endpoints.len())
    );
    report
}

pub fn operator_status_report(fixture: &PluginConformanceFixture) -> PluginOperatorStatusReport {
    let host_policy = HostPluginPolicy::declarative_only(default_sdk_limits());
    operator_status_report_with_policy(fixture, &host_policy, None)
}

pub fn operator_status_report_with_policy(
    fixture: &PluginConformanceFixture,
    host_policy: &HostPluginPolicy,
    receipt: Option<&ExecutionReceipt>,
) -> PluginOperatorStatusReport {
    let summary = summarize_plugin_status(&fixture.manifest, host_policy);
    let conformance_policy = PluginConformancePolicy {
        limits: host_policy.abi_limits,
        allowed_capabilities: host_policy.allowed_capabilities.clone(),
    };
    let conformance = evaluate_conformance(fixture, &conformance_policy);
    let capabilities = status_capabilities(fixture);
    let denied_capabilities = denied_capabilities(&capabilities, host_policy);
    let report = PluginOperatorStatusReport {
        provider: ProviderOperationProviderReport {
            name: summary.provider_name,
            version: summary.provider_version,
            display_name: fixture.manifest.provider.display_name.clone(),
        },
        abi_version: summary.abi_version,
        adapter: summary.adapter,
        product_kind: summary.product_kind,
        support_status: summary.support_status,
        manifest_state: present_state("manifest decoded from fixture"),
        lockfile_state: not_provided_state("lockfile facts were not supplied"),
        policy: OperatorPolicyStatus {
            fingerprint: host_policy_fingerprint(host_policy),
            allowed_capabilities: sorted_capabilities(host_policy.allowed_capabilities.clone()),
            denied_capabilities: denied_capabilities.clone(),
            runtime_budget_identity: runtime_budget_state(host_policy.runtime_budgets),
        },
        capability_groups: capability_groups(&capabilities, &denied_capabilities),
        operations: inspect_operations(&fixture.manifest.operations),
        source_endpoints: inspect_endpoints(&fixture.manifest.source_endpoints),
        sink_endpoints: inspect_endpoints(&fixture.manifest.sink_endpoints),
        admission: admission_state(&conformance),
        last_receipt: receipt_summary(receipt),
        diagnostics: status_diagnostics(&conformance),
    };
    debug_assert_eq!(report.provider.name, fixture.manifest.provider.name);
    debug_assert_eq!(report.diagnostics.len(), conformance.diagnostics.len());
    report
}

pub fn operator_status_json(
    report: &PluginOperatorStatusReport,
) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

pub fn installed_provider_absent_status(provider_name: &str) -> InstalledPluginStatusReport {
    installed_provider_status_report(InstalledPluginStatusInput {
        provider_name: provider_name.to_string(),
        provider_version: None,
        display_name: None,
        manifest: None,
        lockfile_state: not_provided_state("lockfile facts were not supplied"),
        host_policy: None,
        adapter_state: unavailable_state("adapter registration was not inspected"),
        admission: not_configured_state("provider has not been admitted"),
        last_receipt: None,
        diagnostics: Vec::new(),
    })
}

pub fn installed_provider_status_report(
    input: InstalledPluginStatusInput,
) -> InstalledPluginStatusReport {
    let expected_diagnostic_count = input.diagnostics.len();
    let manifest_summary = input.manifest.as_ref().map(|manifest| {
        let host_policy = input
            .host_policy
            .clone()
            .unwrap_or_else(|| HostPluginPolicy::declarative_only(default_sdk_limits()));
        summarize_plugin_status(manifest, &host_policy)
    });
    let provider = installed_provider_identity(&input, manifest_summary.as_ref());
    let manifest_state = installed_manifest_state(input.manifest.as_ref());
    let policy_state = installed_policy_state(input.host_policy.as_ref());
    let runtime_budget_identity = input
        .host_policy
        .as_ref()
        .map(|policy| runtime_budget_state(policy.runtime_budgets))
        .unwrap_or_else(|| not_configured_state("host policy was not supplied"));
    let capabilities = installed_capabilities(input.manifest.as_ref());
    let denied_capabilities = input
        .host_policy
        .as_ref()
        .map(|policy| denied_capabilities(&capabilities, policy))
        .unwrap_or_default();
    let last_receipt = receipt_summary(input.last_receipt.as_ref());
    let cache_state = cache_state_from_receipt(input.last_receipt.as_ref());

    let report = InstalledPluginStatusReport {
        provider,
        abi_version: manifest_summary
            .as_ref()
            .map(|summary| summary.abi_version.clone()),
        adapter: manifest_summary.as_ref().map(|summary| summary.adapter),
        product_kind: manifest_summary
            .as_ref()
            .map(|summary| summary.product_kind),
        support_status: manifest_summary
            .as_ref()
            .map(|summary| summary.support_status),
        manifest_state,
        lockfile_state: input.lockfile_state,
        policy_state,
        runtime_budget_identity,
        adapter_state: input.adapter_state,
        capability_groups: capability_groups(&capabilities, &denied_capabilities),
        admission: input.admission,
        last_receipt,
        cache_state,
        diagnostics: input.diagnostics,
    };
    debug_assert_eq!(report.diagnostics.len(), expected_diagnostic_count);
    debug_assert!(
        report
            .capability_groups
            .iter()
            .all(|group| !group.capabilities.is_empty())
    );
    report
}

pub fn installed_operator_status_json(
    report: &InstalledPluginStatusReport,
) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

pub fn render_installed_operator_status_text(report: &InstalledPluginStatusReport) -> String {
    let mut lines = vec![
        INSTALLED_STATUS_TEXT_HEADER.to_string(),
        format!("provider: {}", report.provider.name),
        format!(
            "version: {}",
            report
                .provider
                .version
                .as_deref()
                .unwrap_or(STATUS_NOT_PROVIDED)
        ),
        format!("manifest: {}", report.manifest_state.state),
        format!("lockfile: {}", report.lockfile_state.state),
        format!("policy: {}", report.policy_state.state),
        format!("runtime_budget: {}", report.runtime_budget_identity.state),
        format!("adapter: {}", report.adapter_state.state),
        format!("admission: {}", report.admission.state),
        format!("receipt: {}", report.last_receipt.state),
        format!("cache: {}", report.cache_state.state),
        "diagnostics:".to_string(),
    ];
    if report.diagnostics.is_empty() {
        lines.push("- none".to_string());
    } else {
        for diagnostic in &report.diagnostics {
            lines.push(format!(
                "- {}: {} next_step={}",
                diagnostic.code, diagnostic.message, diagnostic.next_step
            ));
        }
    }
    let rendered = lines.join("\n");
    debug_assert!(rendered.starts_with(INSTALLED_STATUS_TEXT_HEADER));
    debug_assert!(!rendered.is_empty());
    rendered
}

pub fn render_operator_status_text(report: &PluginOperatorStatusReport) -> String {
    let mut lines = vec![
        STATUS_TEXT_HEADER.to_string(),
        format!(
            "provider: {}@{}",
            report.provider.name, report.provider.version
        ),
        format!("abi: {}", report.abi_version),
        format!("adapter: {:?}", report.adapter),
        format!("product_kind: {:?}", report.product_kind),
        format!("support_status: {:?}", report.support_status),
        format!("manifest: {}", report.manifest_state.state),
        format!("lockfile: {}", report.lockfile_state.state),
        format!("policy_fingerprint: {}", report.policy.fingerprint),
        format!("admission: {}", report.admission.state),
        format!("receipt: {}", report.last_receipt.state),
        format!(
            "receipt_status: {}",
            report
                .last_receipt
                .status
                .map(|status| format!("{status:?}"))
                .unwrap_or_else(|| STATUS_NOT_PROVIDED.to_string())
        ),
        format!(
            "cache_denial_reason: {}",
            report
                .last_receipt
                .cache_denial_reason
                .map(|reason| format!("{reason:?}"))
                .unwrap_or_else(|| STATUS_NOT_PROVIDED.to_string())
        ),
        "capability_groups:".to_string(),
    ];
    for group in &report.capability_groups {
        lines.push(format!(
            "- {:?}: {:?} authority_bearing={} next_step={}",
            group.risk,
            group.capabilities,
            group.authority_bearing,
            group.next_step.as_deref().unwrap_or(STATUS_NOT_PROVIDED)
        ));
    }
    lines.push("diagnostics:".to_string());
    if report.diagnostics.is_empty() {
        lines.push("- none".to_string());
    } else {
        for diagnostic in &report.diagnostics {
            lines.push(format!(
                "- {}: {} next_step={}",
                diagnostic.code, diagnostic.message, diagnostic.next_step
            ));
        }
    }
    let rendered = lines.join("\n");
    debug_assert!(rendered.starts_with(STATUS_TEXT_HEADER));
    debug_assert!(!rendered.is_empty());
    rendered
}

pub fn installed_status_present_state(summary: &str) -> OperatorState {
    present_state(summary)
}

pub fn installed_status_not_provided_state(summary: &str) -> OperatorState {
    not_provided_state(summary)
}

pub fn installed_status_unavailable_state(summary: &str) -> OperatorState {
    unavailable_state(summary)
}

pub fn installed_status_not_configured_state(summary: &str) -> OperatorState {
    not_configured_state(summary)
}

pub fn installed_status_stale_state(summary: &str) -> OperatorState {
    OperatorState {
        state: STATUS_STALE.to_string(),
        summary: summary.to_string(),
    }
}
