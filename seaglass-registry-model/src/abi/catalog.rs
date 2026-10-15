/// Metadata-only catalog support label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCatalogSupportStatus {
    Shipped,
    Staged,
    Unsupported,
    Denied,
    Future,
}

/// Catalog compatibility label shown before install/admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCatalogCompatibilityState {
    Compatible,
    Warning,
    Incompatible,
    Unknown,
}

/// Metadata-only catalog entry. It intentionally stores references, not bytes or runtime handles.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCatalogEntry {
    pub provider_name: String,
    pub provider_version: String,
    pub display_name: String,
    pub description: String,
    pub product_kind: ProductKind,
    pub support_status: PluginCatalogSupportStatus,
    pub capabilities: Vec<ProviderCapability>,
    pub endpoint_summary: Vec<String>,
    pub provenance_summary: Option<PluginProvenanceSummary>,
    pub documentation_links: Vec<String>,
    pub examples: Vec<String>,
    pub compatibility: PluginCatalogCompatibilityState,
    pub risk_labels: Vec<String>,
    pub install_prerequisites: Vec<String>,
    pub artifact_reference: Option<String>,
}

/// Stable catalog validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCatalogDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Catalog validation result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCatalogValidation {
    pub accepted: bool,
    pub diagnostics: Vec<PluginCatalogDiagnostic>,
}

/// Redaction-safe catalog list row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCatalogListItem {
    pub provider_name: String,
    pub provider_version: String,
    pub display_name: String,
    pub product_kind: String,
    pub support_status: PluginCatalogSupportStatus,
    pub compatibility: PluginCatalogCompatibilityState,
    pub risk_labels: Vec<String>,
}

/// Redaction-safe catalog detail view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCatalogDetail {
    pub list_item: PluginCatalogListItem,
    pub description: String,
    pub capability_risk_classes: Vec<String>,
    pub endpoint_summary: Vec<String>,
    pub provenance_summary: Option<PluginProvenanceSummary>,
    pub documentation_links: Vec<String>,
    pub examples: Vec<String>,
    pub install_prerequisites: Vec<String>,
    pub browsing_only_notice: String,
}

fn missing_catalog_identity(entry: &PluginCatalogEntry) -> bool {
    if entry.provider_name.trim().is_empty() {
        return true;
    }
    if entry.provider_version.trim().is_empty() {
        return true;
    }
    if entry.display_name.trim().is_empty() {
        return true;
    }
    entry.description.trim().is_empty()
}

/// Validate catalog metadata without artifact I/O or runtime construction.
pub fn validate_plugin_catalog_entry(entry: &PluginCatalogEntry) -> PluginCatalogValidation {
    let mut diagnostics = Vec::new();
    if missing_catalog_identity(entry) {
        diagnostics.push(catalog_diagnostic(
            "plugin_catalog_malformed",
            "plugin catalog entry is missing required identity fields",
            "provide provider identity, version, display name, and description",
        ));
    }
    if entry.artifact_reference.is_some() {
        diagnostics.push(catalog_diagnostic(
            "plugin_catalog_artifact_reference_forbidden",
            "plugin catalog browsing must not carry runtime artifact references",
            "move artifact references to install/trust metadata instead of catalog metadata",
        ));
    }
    if support_overclaims_product(entry) {
        diagnostics.push(catalog_diagnostic(
            "plugin_catalog_support_overclaim",
            "plugin catalog support label overclaims product support status",
            "downgrade the catalog support label or promote the product kind first",
        ));
    }
    let missing_risk_labels = missing_capability_risk_labels(entry);
    if !missing_risk_labels.is_empty() {
        diagnostics.push(catalog_diagnostic(
            "plugin_catalog_hidden_authority",
            "plugin catalog risk labels do not disclose every capability risk class",
            "include risk labels for all declared capabilities",
        ));
    }
    PluginCatalogValidation {
        accepted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Render a safe list row for browsing.
pub fn render_plugin_catalog_list_item(entry: &PluginCatalogEntry) -> PluginCatalogListItem {
    PluginCatalogListItem {
        provider_name: redaction_safe_observability_label(&entry.provider_name),
        provider_version: redaction_safe_observability_label(&entry.provider_version),
        display_name: redaction_safe_observability_text(&entry.display_name),
        product_kind: entry.product_kind.canonical_name().to_string(),
        support_status: entry.support_status,
        compatibility: entry.compatibility,
        risk_labels: sorted_redacted_strings(&entry.risk_labels),
    }
}

/// Render a safe detail view for browsing.
pub fn render_plugin_catalog_detail(entry: &PluginCatalogEntry) -> PluginCatalogDetail {
    PluginCatalogDetail {
        list_item: render_plugin_catalog_list_item(entry),
        description: redaction_safe_observability_text(&entry.description),
        capability_risk_classes: catalog_capability_risk_classes(&entry.capabilities),
        endpoint_summary: sorted_redacted_strings(&entry.endpoint_summary),
        provenance_summary: entry.provenance_summary.clone(),
        documentation_links: sorted_redacted_strings(&entry.documentation_links),
        examples: entry
            .examples
            .iter()
            .map(|example| redaction_safe_observability_text(example))
            .collect(),
        install_prerequisites: sorted_redacted_strings(&entry.install_prerequisites),
        browsing_only_notice:
            "catalog browsing is metadata-only and does not install, load, or execute plugin code"
                .to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "catalog support comparison calls product policy methods over owned entry data"
    )
)]
fn support_overclaims_product(entry: &PluginCatalogEntry) -> bool {
    matches!(entry.support_status, PluginCatalogSupportStatus::Shipped)
        && entry.product_kind.support_status() != ProductSupportStatus::Shipped
}

fn missing_capability_risk_labels(entry: &PluginCatalogEntry) -> Vec<String> {
    let risk_labels = entry
        .risk_labels
        .iter()
        .map(|label| label.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    catalog_capability_risk_classes(&entry.capabilities)
        .into_iter()
        .filter(|risk_class| !risk_labels.contains(risk_class.as_str()))
        .collect()
}

fn catalog_capability_risk_classes(capabilities: &[ProviderCapability]) -> Vec<String> {
    let mut classes = capabilities
        .iter()
        .map(|capability| observability_capability_risk_class(*capability))
        .collect::<Vec<_>>();
    classes.sort();
    classes.dedup();
    classes
}

fn sorted_redacted_strings(values: &[String]) -> Vec<String> {
    let mut rendered = values
        .iter()
        .map(|value| redaction_safe_observability_label(value))
        .collect::<Vec<_>>();
    rendered.sort();
    rendered
}

fn catalog_diagnostic(code: &str, message: &str, next_step: &str) -> PluginCatalogDiagnostic {
    PluginCatalogDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
