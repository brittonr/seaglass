/// Compatibility support state used by conformance, docs, and author tooling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCompatibilitySupportState {
    Supported,
    Staged,
    Denied,
    Future,
}

/// Compatibility matrix axis.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PluginCompatibilityAxis {
    AbiVersion,
    ProductKind,
    CapabilityClass,
    PlanOperation,
    EndpointMode,
    RuntimeAdapter,
}

/// One compatibility matrix row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCompatibilityMatrixEntry {
    pub axis: PluginCompatibilityAxis,
    pub name: String,
    pub state: PluginCompatibilitySupportState,
    pub diagnostic_code: String,
    pub positive_fixture: Option<String>,
    pub negative_fixture: Option<String>,
    pub docs_label: String,
}

/// Compatibility matrix validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCompatibilityDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Compatibility matrix validation result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCompatibilityValidation {
    pub accepted: bool,
    pub diagnostics: Vec<PluginCompatibilityDiagnostic>,
}

/// Build the current compatibility matrix from explicit ABI vocabulary.
pub fn default_plugin_compatibility_matrix() -> Vec<PluginCompatibilityMatrixEntry> {
    let mut entries = vec![
        compatibility_entry(
            PluginCompatibilityAxis::AbiVersion,
            PLUGIN_ABI_VERSION,
            PluginCompatibilitySupportState::Supported,
            "plugin_compatibility_abi_current",
            Some("fixtures/positive/current-abi.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::AbiVersion,
            DEPRECATED_PLUGIN_ABI_VERSION,
            PluginCompatibilitySupportState::Staged,
            "abi_version_deprecated",
            Some("fixtures/positive/deprecated-abi-warning.json"),
            Some("fixtures/negative/removed-abi.json"),
            "staged",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::AbiVersion,
            REMOVED_PLUGIN_ABI_VERSION,
            PluginCompatibilitySupportState::Denied,
            "abi_version_removed",
            None,
            Some("fixtures/negative/removed-abi.json"),
            "denied",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::ProductKind,
            ProductKind::DeclarativeTransformPlanProvider.canonical_name(),
            PluginCompatibilitySupportState::Supported,
            "plugin_product_declarative_supported",
            Some("fixtures/positive/declarative-plan.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::ProductKind,
            ProductKind::MaterializedDataProvider.canonical_name(),
            PluginCompatibilitySupportState::Staged,
            "plugin_product_materialized_staged",
            None,
            Some("fixtures/negative/materialized-without-grant.json"),
            "staged",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::ProductKind,
            ProductKind::SourceProvider.canonical_name(),
            PluginCompatibilitySupportState::Staged,
            "plugin_product_source_staged",
            None,
            Some("fixtures/negative/source-without-grant.json"),
            "staged",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::ProductKind,
            ProductKind::SinkProvider.canonical_name(),
            PluginCompatibilitySupportState::Staged,
            "plugin_product_sink_staged",
            None,
            Some("fixtures/negative/sink-without-grant.json"),
            "staged",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::CapabilityClass,
            "no_authority",
            PluginCompatibilitySupportState::Supported,
            "plugin_capability_no_authority_supported",
            Some("fixtures/positive/pure-transform-plan.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::CapabilityClass,
            "ambient_io_authority",
            PluginCompatibilitySupportState::Denied,
            "capability_denied",
            None,
            Some("fixtures/negative/network-denied.json"),
            "denied",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::CapabilityClass,
            "credential_authority",
            PluginCompatibilitySupportState::Denied,
            "capability_denied",
            None,
            Some("fixtures/negative/credential-denied.json"),
            "denied",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::PlanOperation,
            "rename_column",
            PluginCompatibilitySupportState::Supported,
            "plugin_plan_operation_supported",
            Some("fixtures/positive/rename-column.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::PlanOperation,
            "unsupported_operation",
            PluginCompatibilitySupportState::Denied,
            "unsupported_operation",
            None,
            Some("fixtures/negative/unsupported-operation.json"),
            "denied",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::EndpointMode,
            "none",
            PluginCompatibilitySupportState::Supported,
            "plugin_endpoint_none_supported",
            Some("fixtures/positive/no-endpoints.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::EndpointMode,
            "external_source_or_sink",
            PluginCompatibilitySupportState::Staged,
            "plugin_endpoint_authority_staged",
            None,
            Some("fixtures/negative/endpoint-without-grant.json"),
            "staged",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::RuntimeAdapter,
            "static_native",
            PluginCompatibilitySupportState::Supported,
            "plugin_adapter_static_native_supported",
            Some("fixtures/positive/static-native.json"),
            None,
            "supported",
        ),
        compatibility_entry(
            PluginCompatibilityAxis::RuntimeAdapter,
            "extism_wasm",
            PluginCompatibilitySupportState::Staged,
            "plugin_adapter_extism_staged",
            None,
            Some("fixtures/negative/extism-not-enabled.json"),
            "staged",
        ),
    ];
    entries.sort_by(|left, right| {
        (left.axis, left.name.as_str()).cmp(&(right.axis, right.name.as_str()))
    });
    entries
}

/// Validate fixture and diagnostic coverage for one compatibility matrix.
pub fn validate_plugin_compatibility_matrix(
    entries: &[PluginCompatibilityMatrixEntry],
) -> PluginCompatibilityValidation {
    let mut diagnostics = Vec::new();
    for entry in entries {
        if entry.diagnostic_code.trim().is_empty() {
            diagnostics.push(compatibility_diagnostic(
                "plugin_compatibility_missing_diagnostic",
                "compatibility entry is missing a stable diagnostic code",
                "add a diagnostic code before publishing the matrix entry",
            ));
        }
        if matches!(entry.state, PluginCompatibilitySupportState::Supported)
            && entry.positive_fixture.is_none()
        {
            diagnostics.push(compatibility_diagnostic(
                "plugin_compatibility_missing_positive_fixture",
                "supported compatibility entry lacks a positive fixture",
                "add a positive conformance fixture for every supported matrix entry",
            ));
        }
        if !matches!(entry.state, PluginCompatibilitySupportState::Supported)
            && entry.negative_fixture.is_none()
        {
            diagnostics.push(compatibility_diagnostic(
                "plugin_compatibility_missing_negative_fixture",
                "non-supported compatibility entry lacks a negative fixture",
                "add a negative conformance fixture for every denied, staged, or future entry",
            ));
        }
        if docs_label_for_state(entry.state) != entry.docs_label {
            diagnostics.push(compatibility_diagnostic(
                "plugin_compatibility_docs_label_mismatch",
                "compatibility docs label does not match support state",
                "render docs labels from the compatibility support state vocabulary",
            ));
        }
    }
    PluginCompatibilityValidation {
        accepted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Render stable docs rows from the same matrix consumed by tests.
pub fn render_plugin_compatibility_docs_rows(
    entries: &[PluginCompatibilityMatrixEntry],
) -> Vec<Vec<String>> {
    entries
        .iter()
        .map(|entry| {
            vec![
                format!("{:?}", entry.axis),
                entry.name.clone(),
                entry.docs_label.clone(),
                entry.diagnostic_code.clone(),
                entry
                    .positive_fixture
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
                entry
                    .negative_fixture
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
            ]
        })
        .collect()
}

fn compatibility_entry(
    axis: PluginCompatibilityAxis,
    name: &str,
    state: PluginCompatibilitySupportState,
    diagnostic_code: &str,
    positive_fixture: Option<&str>,
    negative_fixture: Option<&str>,
    docs_label: &str,
) -> PluginCompatibilityMatrixEntry {
    PluginCompatibilityMatrixEntry {
        axis,
        name: name.to_string(),
        state,
        diagnostic_code: diagnostic_code.to_string(),
        positive_fixture: positive_fixture.map(str::to_string),
        negative_fixture: negative_fixture.map(str::to_string),
        docs_label: docs_label.to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new compatibility states must fail compilation until their stable documentation label is defined"
    )
)]
const fn docs_label_for_state(state: PluginCompatibilitySupportState) -> &'static str {
    match state {
        PluginCompatibilitySupportState::Supported => "supported",
        PluginCompatibilitySupportState::Staged => "staged",
        PluginCompatibilitySupportState::Denied => "denied",
        PluginCompatibilitySupportState::Future => "future",
    }
}

fn compatibility_diagnostic(
    code: &str,
    message: &str,
    next_step: &str,
) -> PluginCompatibilityDiagnostic {
    PluginCompatibilityDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
