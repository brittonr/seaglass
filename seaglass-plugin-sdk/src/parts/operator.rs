#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "capability guidance allocates runtime operator text"
    )
)]
fn capability_next_step(risk: CapabilityRisk, is_denied: bool) -> Option<String> {
    if is_denied {
        return Some(
            "grant the capability in host policy before enabling this provider".to_string(),
        );
    }
    if risk == CapabilityRisk::PurePlanning {
        None
    } else {
        Some("review authority-bearing capability before promotion".to_string())
    }
}

fn host_policy_fingerprint(policy: &HostPluginPolicy) -> String {
    let capabilities = sorted_capabilities(policy.allowed_capabilities.clone());
    let material = format!(
        "allowed={capabilities:?};max_name_bytes={};max_parameters={};max_plan_depth={};max_plan_steps={};max_payload_bytes={};max_rows={};max_endpoint_bytes={}",
        policy.abi_limits.max_name_bytes,
        policy.abi_limits.max_parameters,
        policy.abi_limits.max_plan_depth,
        policy.abi_limits.max_plan_steps,
        policy.abi_limits.max_payload_bytes,
        policy.abi_limits.max_rows,
        policy.abi_limits.max_endpoint_bytes,
    );
    let hash = blake3::hash(material.as_bytes()).to_hex().to_string();
    format!("{POLICY_FINGERPRINT_PREFIX}{hash}")
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime budget validation and redaction allocate status text"
    )
)]
fn runtime_budget_state(budgets: PluginRuntimeBudgets) -> OperatorState {
    match runtime_budget_policy_identity(budgets) {
        Ok(identity) => OperatorState {
            state: STATUS_PRESENT.to_string(),
            summary: identity,
        },
        Err(error) => OperatorState {
            state: STATUS_NOT_PROVIDED.to_string(),
            summary: redact_plugin_status_value(&error.message),
        },
    }
}

fn admission_state(report: &PluginConformanceReport) -> OperatorState {
    if report.installable {
        OperatorState {
            state: STATUS_ACCEPTED.to_string(),
            summary: "fixture passed offline conformance".to_string(),
        }
    } else {
        OperatorState {
            state: STATUS_REJECTED.to_string(),
            summary: "fixture failed offline conformance".to_string(),
        }
    }
}

fn receipt_summary(receipt: Option<&ExecutionReceipt>) -> OperatorReceiptSummary {
    match receipt {
        Some(receipt) => OperatorReceiptSummary {
            state: STATUS_PRESENT.to_string(),
            provider: Some(receipt.provider.clone()),
            operation: Some(receipt.operation.clone()),
            mode: Some(receipt.mode),
            product_kind: receipt.product_kind,
            status: Some(receipt.status),
            artifact_fingerprint: receipt.artifact_fingerprint.clone(),
            manifest_fingerprint: receipt.manifest_fingerprint.clone(),
            policy_fingerprint: receipt.policy_fingerprint.clone(),
            runtime_budget_identity: receipt.runtime_budget_identity.clone(),
            adapter_fingerprint: receipt.adapter_fingerprint.clone(),
            endpoint_ref: receipt
                .endpoint_ref
                .as_deref()
                .map(redact_plugin_status_value),
            cache_decision: Some(format!("{:?}", receipt.cache_decision)),
            cache_denial_reason: receipt.cache_denial_reason,
        },
        None => OperatorReceiptSummary {
            state: STATUS_NOT_PROVIDED.to_string(),
            provider: None,
            operation: None,
            mode: None,
            product_kind: None,
            status: None,
            artifact_fingerprint: None,
            manifest_fingerprint: None,
            policy_fingerprint: None,
            runtime_budget_identity: None,
            adapter_fingerprint: None,
            endpoint_ref: None,
            cache_decision: None,
            cache_denial_reason: None,
        },
    }
}

fn status_diagnostics(report: &PluginConformanceReport) -> Vec<OperatorStatusDiagnostic> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| OperatorStatusDiagnostic {
            code: diagnostic.code.clone(),
            message: redact_plugin_status_value(&diagnostic.message),
            next_step: diagnostic_next_step(&diagnostic.code),
        })
        .collect()
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "diagnostic guidance allocates runtime operator text"
    )
)]
fn diagnostic_next_step(code: &str) -> String {
    match code {
        "denied_manifest_capability" | "denied_validate_capability" | "invalid_plan_policy" => {
            "review requested capabilities and host policy".to_string()
        }
        "invalid_manifest"
        | "abi_version_removed"
        | "abi_version_downgrade_rejected"
        | "abi_version_future_unknown"
        | "abi_version_malformed" => "fix manifest identity before requesting install".to_string(),
        "abi_version_deprecated" | "abi_version_compatible" => {
            "migrate the provider manifest to the current ABI version".to_string()
        }
        "invalid_plan_bounds" | "missing_plan_response" | "plan_response_error" => {
            "fix the declarative plan response".to_string()
        }
        "invalid_validate_response" | "validate_response_error" => {
            "fix the validation response".to_string()
        }
        _ => "review the plugin fixture and policy evidence".to_string(),
    }
}

fn present_state(summary: &str) -> OperatorState {
    OperatorState {
        state: STATUS_PRESENT.to_string(),
        summary: summary.to_string(),
    }
}

fn not_provided_state(summary: &str) -> OperatorState {
    OperatorState {
        state: STATUS_NOT_PROVIDED.to_string(),
        summary: summary.to_string(),
    }
}

fn unavailable_state(summary: &str) -> OperatorState {
    OperatorState {
        state: STATUS_UNAVAILABLE.to_string(),
        summary: summary.to_string(),
    }
}

fn not_configured_state(summary: &str) -> OperatorState {
    OperatorState {
        state: STATUS_NOT_CONFIGURED.to_string(),
        summary: summary.to_string(),
    }
}

pub fn layer_conformance_report(report: &PluginConformanceReport) -> LayeredConformanceReport {
    let mut layers = vec![
        layer_report(
            "manifest",
            report,
            &[
                "abi_version_compatible",
                "abi_version_deprecated",
                "abi_version_removed",
                "abi_version_downgrade_rejected",
                "abi_version_future_unknown",
                "abi_version_malformed",
                "invalid_manifest",
            ],
        ),
        layer_report(
            "policy",
            report,
            &["denied_manifest_capability", "denied_validate_capability"],
        ),
        layer_report(
            "validation",
            report,
            &["invalid_validate_response", "validate_response_error"],
        ),
        layer_report(
            "planning",
            report,
            &[
                "invalid_plan_bounds",
                "invalid_plan_policy",
                "missing_plan_response",
                "plan_response_error",
            ],
        ),
    ];
    let declared_layer_count = layers.len();
    layers.retain(|layer| !layer.diagnostics.is_empty());
    debug_assert!(layers.len() <= declared_layer_count);
    debug_assert!(layers.iter().all(|layer| !layer.diagnostics.is_empty()));
    LayeredConformanceReport {
        installable: report.installable,
        layers,
    }
}
