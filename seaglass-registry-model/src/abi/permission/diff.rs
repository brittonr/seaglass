/// Permission fact bundle compared during update review.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginPermissionFacts<'a> {
    pub record: &'a PluginInstallRecord,
    pub endpoints: &'a [&'a str],
    pub secret_handles: &'a [&'a str],
    pub provenance_state: PluginProvenanceDecisionState,
}

/// Diff field category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginPermissionField {
    ProviderIdentity,
    Version,
    ArtifactHash,
    ManifestHash,
    PolicyFingerprint,
    RuntimeBudgetIdentity,
    Capability,
    Endpoint,
    SecretHandle,
    ProductKind,
    Adapter,
    ProvenanceState,
}

/// Permission change classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginPermissionChangeKind {
    Added,
    Removed,
    Changed,
    Unchanged,
    AuthorityExpanded,
    AuthorityReduced,
    ReviewRequired,
}

/// One redaction-safe permission change.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPermissionChange {
    pub field: PluginPermissionField,
    pub kind: PluginPermissionChangeKind,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub risk_class: Option<String>,
    pub next_step: Option<String>,
}

/// Grouped authority risk for review UI/status.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPermissionRiskGroup {
    pub risk_class: String,
    pub change_count: usize,
}

/// Redaction-safe installed-versus-proposed permission diff.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPermissionDiff {
    pub provider_name: String,
    pub installed_version: String,
    pub proposed_version: String,
    pub authority_expanded: bool,
    pub review_required: bool,
    pub changes: Vec<PluginPermissionChange>,
    pub risk_groups: Vec<PluginPermissionRiskGroup>,
}

/// Explicit operator approval fact for authority expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPermissionReviewApproval {
    pub authority_expansion_approved: bool,
}

/// Review gate decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPermissionReviewDecision {
    pub admitted: bool,
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Build a redaction-safe permission diff over already-collected facts.
pub fn build_plugin_permission_diff(
    installed: PluginPermissionFacts<'_>,
    proposed: PluginPermissionFacts<'_>,
) -> PluginPermissionDiff {
    let mut changes = Vec::new();
    push_changed_field(
        &mut changes,
        PluginPermissionField::ProviderIdentity,
        &installed.record.provider_name,
        &proposed.record.provider_name,
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::Version,
        &installed.record.provider_version,
        &proposed.record.provider_version,
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::ArtifactHash,
        &installed.record.artifact.blake3_hash,
        &proposed.record.artifact.blake3_hash,
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::ManifestHash,
        &installed.record.manifest_blake3_hash,
        &proposed.record.manifest_blake3_hash,
    );
    push_review_required_field(
        &mut changes,
        PluginPermissionField::PolicyFingerprint,
        &installed.record.policy_fingerprint,
        &proposed.record.policy_fingerprint,
    );
    push_review_required_field(
        &mut changes,
        PluginPermissionField::RuntimeBudgetIdentity,
        &installed.record.runtime_budget_identity,
        &proposed.record.runtime_budget_identity,
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::ProductKind,
        installed.record.product_kind.canonical_name(),
        proposed.record.product_kind.canonical_name(),
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::Adapter,
        &format!("{:?}", installed.record.adapter),
        &format!("{:?}", proposed.record.adapter),
    );
    push_changed_field(
        &mut changes,
        PluginPermissionField::ProvenanceState,
        &format!("{:?}", installed.provenance_state),
        &format!("{:?}", proposed.provenance_state),
    );
    push_capability_changes(
        &mut changes,
        &installed.record.allowed_capabilities,
        &proposed.record.allowed_capabilities,
    );
    push_string_set_changes(
        &mut changes,
        PluginPermissionField::Endpoint,
        installed.endpoints,
        proposed.endpoints,
        "external_io_authority",
    );
    push_string_set_changes(
        &mut changes,
        PluginPermissionField::SecretHandle,
        installed.secret_handles,
        proposed.secret_handles,
        "credential_authority",
    );
    let authority_expanded = changes
        .iter()
        .any(|change| change.kind == PluginPermissionChangeKind::AuthorityExpanded);
    let review_required = authority_expanded
        || changes
            .iter()
            .any(|change| change.kind == PluginPermissionChangeKind::ReviewRequired);
    let risk_groups = permission_risk_groups(&changes);
    PluginPermissionDiff {
        provider_name: redaction_safe_observability_label(&proposed.record.provider_name),
        installed_version: redaction_safe_observability_label(&installed.record.provider_version),
        proposed_version: redaction_safe_observability_label(&proposed.record.provider_version),
        authority_expanded,
        review_required,
        changes,
        risk_groups,
    }
}

/// Gate update admission on explicit approval when authority expands.
pub fn evaluate_plugin_permission_review(
    diff: &PluginPermissionDiff,
    approval: PluginPermissionReviewApproval,
) -> PluginPermissionReviewDecision {
    if diff.review_required && !approval.authority_expansion_approved {
        return PluginPermissionReviewDecision {
            admitted: false,
            code: "plugin_permission_review_required".to_string(),
            message: "plugin update changes authority without explicit review".to_string(),
            next_step: "review permission diff and approve authority expansion before admission"
                .to_string(),
        };
    }
    PluginPermissionReviewDecision {
        admitted: true,
        code: "plugin_permission_review_accepted".to_string(),
        message: "plugin permission diff is approved for admission".to_string(),
        next_step: "continue install or admission".to_string(),
    }
}

/// Render a stable redaction-safe text review summary.
pub fn render_plugin_permission_diff_text(diff: &PluginPermissionDiff) -> String {
    let mut lines = vec![format!(
        "plugin_permission_diff provider={} installed={} proposed={} review_required={}",
        diff.provider_name, diff.installed_version, diff.proposed_version, diff.review_required
    )];
    for group in &diff.risk_groups {
        lines.push(format!(
            "risk_group class={} changes={}",
            group.risk_class, group.change_count
        ));
    }
    for change in &diff.changes {
        lines.push(format!(
            "change field={:?} kind={:?} old={} new={} risk={}",
            change.field,
            change.kind,
            change.old_value.as_deref().unwrap_or("none"),
            change.new_value.as_deref().unwrap_or("none"),
            change.risk_class.as_deref().unwrap_or("none")
        ));
    }
    lines.join("\n")
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "permission diffs append redacted owned values through non-const collection APIs"
    )
)]
fn push_changed_field(
    changes: &mut Vec<PluginPermissionChange>,
    field: PluginPermissionField,
    old_value: &str,
    new_value: &str,
) {
    if old_value == new_value {
        return;
    }
    changes.push(PluginPermissionChange {
        field,
        kind: PluginPermissionChangeKind::Changed,
        old_value: Some(redaction_safe_observability_label(old_value)),
        new_value: Some(redaction_safe_observability_label(new_value)),
        risk_class: None,
        next_step: None,
    });
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "review-required diffs append redacted owned policy guidance through non-const APIs"
    )
)]
fn push_review_required_field(
    changes: &mut Vec<PluginPermissionChange>,
    field: PluginPermissionField,
    old_value: &str,
    new_value: &str,
) {
    if old_value == new_value {
        return;
    }
    changes.push(PluginPermissionChange {
        field,
        kind: PluginPermissionChangeKind::ReviewRequired,
        old_value: Some(redaction_safe_observability_label(old_value)),
        new_value: Some(redaction_safe_observability_label(new_value)),
        risk_class: Some("policy_authority".to_string()),
        next_step: Some("review changed policy or runtime budget identity".to_string()),
    });
}

fn push_capability_changes(
    changes: &mut Vec<PluginPermissionChange>,
    installed: &[ProviderCapability],
    proposed: &[ProviderCapability],
) {
    let installed_set = installed
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let proposed_set = proposed
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    for capability in proposed_set.difference(&installed_set) {
        let risk_class = observability_capability_risk_class(*capability);
        changes.push(PluginPermissionChange {
            field: PluginPermissionField::Capability,
            kind: PluginPermissionChangeKind::AuthorityExpanded,
            old_value: None,
            new_value: Some(capability_label(*capability).to_string()),
            risk_class: Some(risk_class),
            next_step: Some("review added plugin capability before admission".to_string()),
        });
    }
    for capability in installed_set.difference(&proposed_set) {
        changes.push(PluginPermissionChange {
            field: PluginPermissionField::Capability,
            kind: PluginPermissionChangeKind::AuthorityReduced,
            old_value: Some(capability_label(*capability).to_string()),
            new_value: None,
            risk_class: Some(observability_capability_risk_class(*capability)),
            next_step: None,
        });
    }
}

fn push_string_set_changes(
    changes: &mut Vec<PluginPermissionChange>,
    field: PluginPermissionField,
    installed: &[&str],
    proposed: &[&str],
    risk_class: &str,
) {
    let installed_set = installed
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let proposed_set = proposed
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    for value in proposed_set.difference(&installed_set) {
        changes.push(PluginPermissionChange {
            field,
            kind: PluginPermissionChangeKind::AuthorityExpanded,
            old_value: None,
            new_value: Some(redaction_safe_observability_label(value)),
            risk_class: Some(risk_class.to_string()),
            next_step: Some("review added endpoint or secret handle before admission".to_string()),
        });
    }
    for value in installed_set.difference(&proposed_set) {
        changes.push(PluginPermissionChange {
            field,
            kind: PluginPermissionChangeKind::AuthorityReduced,
            old_value: Some(redaction_safe_observability_label(value)),
            new_value: None,
            risk_class: Some(risk_class.to_string()),
            next_step: None,
        });
    }
}

fn permission_risk_groups(changes: &[PluginPermissionChange]) -> Vec<PluginPermissionRiskGroup> {
    let mut risk_classes = std::collections::BTreeSet::new();
    for change in changes {
        if change.kind == PluginPermissionChangeKind::AuthorityExpanded {
            if let Some(risk_class) = &change.risk_class {
                risk_classes.insert(risk_class.clone());
            }
        }
    }
    risk_classes
        .into_iter()
        .map(|risk_class| PluginPermissionRiskGroup {
            change_count: changes
                .iter()
                .filter(|change| {
                    change.kind == PluginPermissionChangeKind::AuthorityExpanded
                        && change.risk_class.as_deref() == Some(risk_class.as_str())
                })
                .count(),
            risk_class,
        })
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new capabilities must fail compilation until their stable permission label is defined"
    )
)]
const fn capability_label(capability: ProviderCapability) -> &'static str {
    match capability {
        ProviderCapability::PureTransformPlan => "pure_transform_plan",
        ProviderCapability::MaterializedRun => "materialized_run",
        ProviderCapability::SourceRead => "source_read",
        ProviderCapability::SinkWrite => "sink_write",
        ProviderCapability::TransformExecute => "transform_execute",
        ProviderCapability::ScalarUdf => "scalar_udf",
        ProviderCapability::BatchUdf => "batch_udf",
        ProviderCapability::TrustedNativeExecutor => "trusted_native_executor",
        ProviderCapability::FilesystemRead => "filesystem_read",
        ProviderCapability::FilesystemWrite => "filesystem_write",
        ProviderCapability::Network => "network",
        ProviderCapability::ProcessSpawn => "process_spawn",
        ProviderCapability::CredentialRef => "credential_ref",
        ProviderCapability::Clock => "clock",
        ProviderCapability::CacheRead => "cache_read",
        ProviderCapability::CacheWrite => "cache_write",
        ProviderCapability::TransactionalWrite => "transactional_write",
        ProviderCapability::ChunkedStreaming => "chunked_streaming",
    }
}
