/// Canonical product-facing extension kinds used by docs, policy, receipts, and labels.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ProductKind {
    StaticNativeBuiltIn,
    DeclarativeTransformPlanProvider,
    MaterializedDataProvider,
    SourceProvider,
    SinkProvider,
    BuiltInSteelEvaluator,
}

impl ProductKind {
    pub fn canonical_name(self) -> &'static str {
        product_kind_definition(self).canonical_name
    }

    pub fn support_status(self) -> ProductSupportStatus {
        product_kind_definition(self).support_status
    }
}

/// Product support state attached to a canonical kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductSupportStatus {
    Shipped,
    Staged,
    Draft,
    CompatibilityOnly,
    Unsupported,
}

/// Runtime policy class selected from the product kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductKindPolicy {
    AllowBuiltInStaticNative,
    AllowDeclarativePlanOnly,
    RequireMaterializedRunGrant,
    RequireSourceReadGrant,
    RequireSinkWriteGrant,
    RejectSteelUnlessBuiltInEvaluatorOptIn,
}

/// Request-local Steel evaluator policy fact used by the pure classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltInSteelEvaluatorPolicy {
    Reject,
    AllowBuiltInEvaluator,
}

/// Explicit input facts for classifying one provider or extension surface.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExtensionSurfaceFacts {
    pub adapter: ProviderAdapterKind,
    pub provider_capabilities: Vec<ProviderCapability>,
    pub operation_capabilities: Vec<ProviderCapability>,
    pub endpoint_mode: Option<EndpointMode>,
    pub steel_policy: BuiltInSteelEvaluatorPolicy,
}

impl ExtensionSurfaceFacts {
    pub fn provider(adapter: ProviderAdapterKind, capabilities: Vec<ProviderCapability>) -> Self {
        Self {
            adapter,
            provider_capabilities: capabilities,
            operation_capabilities: Vec::new(),
            endpoint_mode: None,
            steel_policy: BuiltInSteelEvaluatorPolicy::Reject,
        }
    }
}

/// Durable definition for one product kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductKindDefinition {
    pub kind: ProductKind,
    pub canonical_name: &'static str,
    pub support_status: ProductSupportStatus,
    pub policy: ProductKindPolicy,
    pub authority_summary: &'static str,
}

const PRODUCT_KIND_COUNT: usize = 6;
const STATIC_NATIVE_BUILT_IN_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::StaticNativeBuiltIn,
    canonical_name: "static native built-in",
    support_status: ProductSupportStatus::Shipped,
    policy: ProductKindPolicy::AllowBuiltInStaticNative,
    authority_summary: "compiled Seaglass-owned behavior; not dynamic plugin installation",
};
const DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION: ProductKindDefinition =
    ProductKindDefinition {
        kind: ProductKind::DeclarativeTransformPlanProvider,
        canonical_name: "declarative transform-plan provider",
        support_status: ProductSupportStatus::Staged,
        policy: ProductKindPolicy::AllowDeclarativePlanOnly,
        authority_summary: "provider emits a host-lowered plan without direct data-plane or shell authority",
    };
const MATERIALIZED_DATA_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::MaterializedDataProvider,
    canonical_name: "materialized data provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireMaterializedRunGrant,
    authority_summary: "provider receives bounded data-plane payloads only with explicit materialized-run approval",
};
const SOURCE_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::SourceProvider,
    canonical_name: "source provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireSourceReadGrant,
    authority_summary: "provider reads external or local state only with explicit source authority",
};
const SINK_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::SinkProvider,
    canonical_name: "sink provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireSinkWriteGrant,
    authority_summary: "provider writes external or local state only with explicit sink authority",
};
const BUILT_IN_STEEL_EVALUATOR_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::BuiltInSteelEvaluator,
    canonical_name: "built-in Steel evaluator",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RejectSteelUnlessBuiltInEvaluatorOptIn,
    authority_summary: "Seaglass-owned scripted transformation evaluator; not external plugin hosting",
};

pub fn product_kind_definitions() -> [ProductKindDefinition; PRODUCT_KIND_COUNT] {
    [
        STATIC_NATIVE_BUILT_IN_DEFINITION,
        DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION,
        MATERIALIZED_DATA_PROVIDER_DEFINITION,
        SOURCE_PROVIDER_DEFINITION,
        SINK_PROVIDER_DEFINITION,
        BUILT_IN_STEEL_EVALUATOR_DEFINITION,
    ]
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new product kinds must fail compilation until their policy definition is assigned"
    )
)]
pub fn product_kind_definition(kind: ProductKind) -> ProductKindDefinition {
    match kind {
        ProductKind::StaticNativeBuiltIn => STATIC_NATIVE_BUILT_IN_DEFINITION,
        ProductKind::DeclarativeTransformPlanProvider => {
            DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION
        }
        ProductKind::MaterializedDataProvider => MATERIALIZED_DATA_PROVIDER_DEFINITION,
        ProductKind::SourceProvider => SOURCE_PROVIDER_DEFINITION,
        ProductKind::SinkProvider => SINK_PROVIDER_DEFINITION,
        ProductKind::BuiltInSteelEvaluator => BUILT_IN_STEEL_EVALUATOR_DEFINITION,
    }
}

pub fn default_policy_for_product_kind(kind: ProductKind) -> ProductKindPolicy {
    product_kind_definition(kind).policy
}

/// Classify one surface deterministically from explicit manifest/runtime facts.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new adapter kinds must fail compilation until their product classification is defined"
    )
)]
pub fn classify_extension_surface(facts: &ExtensionSurfaceFacts) -> ProductKind {
    if facts.steel_policy == BuiltInSteelEvaluatorPolicy::AllowBuiltInEvaluator {
        return ProductKind::BuiltInSteelEvaluator;
    }

    match facts.endpoint_mode {
        Some(EndpointMode::Source) => return ProductKind::SourceProvider,
        Some(EndpointMode::Sink) => return ProductKind::SinkProvider,
        None => {}
    }

    if surface_has_capability(facts, ProviderCapability::SourceRead) {
        return ProductKind::SourceProvider;
    }
    if surface_has_capability(facts, ProviderCapability::SinkWrite) {
        return ProductKind::SinkProvider;
    }
    if surface_has_capability(facts, ProviderCapability::MaterializedRun) {
        return ProductKind::MaterializedDataProvider;
    }
    if surface_has_capability(facts, ProviderCapability::PureTransformPlan) {
        return ProductKind::DeclarativeTransformPlanProvider;
    }

    match facts.adapter {
        ProviderAdapterKind::StaticNative => ProductKind::StaticNativeBuiltIn,
        ProviderAdapterKind::ExtismWasm | ProviderAdapterKind::TrustedNative => {
            ProductKind::DeclarativeTransformPlanProvider
        }
    }
}

fn surface_has_capability(facts: &ExtensionSurfaceFacts, capability: ProviderCapability) -> bool {
    facts.provider_capabilities.contains(&capability)
        || facts.operation_capabilities.contains(&capability)
}

/// Operator-facing capability risk grouping.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityRisk {
    PurePlanning,
    DataPlane,
    HostAuthority,
    ExternalAuthority,
    RuntimeEscapeHatch,
}

/// One capability with its operator-facing risk class.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CapabilityStatus {
    pub capability: ProviderCapability,
    pub risk: CapabilityRisk,
    pub authority_bearing: bool,
}

/// Stable provider status summary safe for text or JSON rendering.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginStatusSummary {
    pub provider_name: ProviderName,
    pub provider_version: String,
    pub abi_version: String,
    pub adapter: ProviderAdapterKind,
    pub product_kind: ProductKind,
    pub support_status: ProductSupportStatus,
    pub capabilities: Vec<CapabilityStatus>,
    pub denied_capabilities: Vec<ProviderCapability>,
}

const REDACTED_STATUS_PREFIX: &str = "redacted:blake3:";
const SENSITIVE_STATUS_MARKERS: &[&str] = &[
    "credential",
    "secret",
    "token",
    "password",
    "payload",
    "endpoint",
    "connection",
    "postgres://",
    "s3://",
    "http://",
    "https://",
    "file://",
];

pub fn summarize_plugin_status(
    manifest: &PluginManifest,
    host_policy: &HostPluginPolicy,
) -> PluginStatusSummary {
    let facts = ExtensionSurfaceFacts::provider(
        manifest.provider.adapter,
        manifest.provider.capabilities.clone(),
    );
    let product_kind = classify_extension_surface(&facts);
    let mut capabilities = manifest.provider.capabilities.clone();
    capabilities.sort();
    capabilities.dedup();

    let capability_statuses = capabilities
        .iter()
        .copied()
        .map(capability_status)
        .collect();
    let denied_capabilities = capabilities
        .into_iter()
        .filter(|capability| !host_policy.allowed_capabilities.contains(capability))
        .collect();

    PluginStatusSummary {
        provider_name: manifest.provider.name.clone(),
        provider_version: manifest.provider.version.clone(),
        abi_version: manifest.abi_version.clone(),
        adapter: manifest.provider.adapter,
        product_kind,
        support_status: product_kind.support_status(),
        capabilities: capability_statuses,
        denied_capabilities,
    }
}

pub fn capability_status(capability: ProviderCapability) -> CapabilityStatus {
    let risk = capability_risk(capability);
    CapabilityStatus {
        capability,
        risk,
        authority_bearing: risk != CapabilityRisk::PurePlanning,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new provider capabilities must fail compilation until their authority risk is classified"
    )
)]
pub fn capability_risk(capability: ProviderCapability) -> CapabilityRisk {
    match capability {
        ProviderCapability::PureTransformPlan => CapabilityRisk::PurePlanning,
        ProviderCapability::MaterializedRun
        | ProviderCapability::SourceRead
        | ProviderCapability::SinkWrite => CapabilityRisk::DataPlane,
        ProviderCapability::FilesystemRead
        | ProviderCapability::FilesystemWrite
        | ProviderCapability::Clock
        | ProviderCapability::CacheRead
        | ProviderCapability::CacheWrite
        | ProviderCapability::TransactionalWrite => CapabilityRisk::HostAuthority,
        ProviderCapability::Network | ProviderCapability::CredentialRef => {
            CapabilityRisk::ExternalAuthority
        }
        ProviderCapability::ScalarUdf
        | ProviderCapability::BatchUdf
        | ProviderCapability::TrustedNativeExecutor => CapabilityRisk::RuntimeEscapeHatch,
    }
}

pub fn redact_plugin_status_value(value: &str) -> String {
    let lower = value.to_lowercase();
    if SENSITIVE_STATUS_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        let hash = blake3::hash(value.as_bytes()).to_hex().to_string();
        return format!("{REDACTED_STATUS_PREFIX}{hash}");
    }
    value.to_string()
}

#[cfg(test)]
mod plugin_kind_tests {
    use super::*;

    #[test]
    fn product_kind_definitions_cover_canonical_names_and_policies() {
        let definitions = product_kind_definitions();
        assert_eq!(definitions.len(), PRODUCT_KIND_COUNT);
        assert!(
            definitions
                .iter()
                .any(|definition| definition.kind == ProductKind::BuiltInSteelEvaluator)
        );
        assert!(
            definitions
                .iter()
                .all(|definition| !definition.canonical_name.is_empty())
        );
        assert!(
            definitions
                .iter()
                .all(|definition| !definition.authority_summary.is_empty())
        );
    }

    #[test]
    fn classifier_maps_safe_declarative_provider_from_explicit_capability() {
        let facts = ExtensionSurfaceFacts::provider(
            ProviderAdapterKind::ExtismWasm,
            vec![ProviderCapability::PureTransformPlan],
        );

        assert_eq!(
            classify_extension_surface(&facts),
            ProductKind::DeclarativeTransformPlanProvider
        );
        assert_eq!(
            default_policy_for_product_kind(ProductKind::DeclarativeTransformPlanProvider),
            ProductKindPolicy::AllowDeclarativePlanOnly
        );
    }

    #[test]
    fn classifier_requires_authority_for_materialized_source_and_sink_surfaces() {
        let materialized = ExtensionSurfaceFacts::provider(
            ProviderAdapterKind::ExtismWasm,
            vec![ProviderCapability::MaterializedRun],
        );
        let source = ExtensionSurfaceFacts {
            endpoint_mode: Some(EndpointMode::Source),
            ..ExtensionSurfaceFacts::provider(
                ProviderAdapterKind::StaticNative,
                vec![ProviderCapability::SourceRead],
            )
        };
        let sink = ExtensionSurfaceFacts {
            endpoint_mode: Some(EndpointMode::Sink),
            ..ExtensionSurfaceFacts::provider(
                ProviderAdapterKind::StaticNative,
                vec![ProviderCapability::SinkWrite],
            )
        };

        assert_eq!(
            classify_extension_surface(&materialized),
            ProductKind::MaterializedDataProvider
        );
        assert_eq!(
            classify_extension_surface(&source),
            ProductKind::SourceProvider
        );
        assert_eq!(classify_extension_surface(&sink), ProductKind::SinkProvider);
        assert_eq!(
            default_policy_for_product_kind(ProductKind::MaterializedDataProvider),
            ProductKindPolicy::RequireMaterializedRunGrant
        );
        assert_eq!(
            default_policy_for_product_kind(ProductKind::SourceProvider),
            ProductKindPolicy::RequireSourceReadGrant
        );
        assert_eq!(
            default_policy_for_product_kind(ProductKind::SinkProvider),
            ProductKindPolicy::RequireSinkWriteGrant
        );
    }

    #[test]
    fn classifier_keeps_static_native_and_builtin_steel_distinct_from_external_plugins() {
        let static_native =
            ExtensionSurfaceFacts::provider(ProviderAdapterKind::StaticNative, Vec::new());
        let steel = ExtensionSurfaceFacts {
            steel_policy: BuiltInSteelEvaluatorPolicy::AllowBuiltInEvaluator,
            ..ExtensionSurfaceFacts::provider(ProviderAdapterKind::StaticNative, Vec::new())
        };

        assert_eq!(
            classify_extension_surface(&static_native),
            ProductKind::StaticNativeBuiltIn
        );
        assert_eq!(
            classify_extension_surface(&steel),
            ProductKind::BuiltInSteelEvaluator
        );
        assert_eq!(
            default_policy_for_product_kind(ProductKind::BuiltInSteelEvaluator),
            ProductKindPolicy::RejectSteelUnlessBuiltInEvaluatorOptIn
        );
    }

    #[test]
    fn authority_capabilities_are_not_downgraded_to_declarative_planning() {
        let mut facts = ExtensionSurfaceFacts::provider(
            ProviderAdapterKind::ExtismWasm,
            vec![
                ProviderCapability::PureTransformPlan,
                ProviderCapability::SourceRead,
            ],
        );
        facts.operation_capabilities = vec![ProviderCapability::SinkWrite];

        assert_ne!(
            classify_extension_surface(&facts),
            ProductKind::DeclarativeTransformPlanProvider
        );
        assert_eq!(
            classify_extension_surface(&facts),
            ProductKind::SourceProvider
        );
    }

    #[test]
    fn plugin_status_summary_groups_risk_and_denied_capabilities() {
        let limits = AbiLimits {
            max_name_bytes: 128,
            max_parameters: 32,
            max_plan_depth: 16,
            max_plan_steps: 256,
            max_payload_bytes: 1_048_576,
            max_rows: 10_000,
            max_endpoint_bytes: 512,
        };
        let host_policy = HostPluginPolicy::declarative_only(limits);
        let manifest = PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: "status-provider".to_string(),
                version: "1".to_string(),
                display_name: "Status provider".to_string(),
                description: "fixture".to_string(),
                adapter: ProviderAdapterKind::ExtismWasm,
                capabilities: vec![
                    ProviderCapability::PureTransformPlan,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            },
            operations: Vec::new(),
            source_endpoints: Vec::new(),
            sink_endpoints: Vec::new(),
        };

        let summary = summarize_plugin_status(&manifest, &host_policy);

        assert_eq!(summary.provider_name, "status-provider");
        assert_eq!(
            summary.product_kind,
            ProductKind::DeclarativeTransformPlanProvider
        );
        assert_eq!(summary.support_status, ProductSupportStatus::Staged);
        assert_eq!(summary.denied_capabilities.len(), 2);
        assert!(
            summary
                .capabilities
                .iter()
                .any(|status| status.risk == CapabilityRisk::ExternalAuthority)
        );
    }

    #[test]
    fn status_redaction_hashes_sensitive_values_without_hiding_plain_labels() {
        let sensitive = redact_plugin_status_value("https://example.test/secret-token");
        let plain = redact_plugin_status_value("pure-transform-plan");

        assert!(sensitive.starts_with(REDACTED_STATUS_PREFIX));
        assert!(!sensitive.contains("secret-token"));
        assert_eq!(plain, "pure-transform-plan");
    }
}
