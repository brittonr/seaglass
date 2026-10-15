//! Typed source/sink role facts for pipeline nodes.
//!
//! Functional core: pure inference and validation over explicit node and metadata
//! facts. Shells own discovery, permissions, and UI rendering.

use crate::pipeline::{InputSource, Node};
#[cfg(test)]
use crate::pipeline::{Transformation, Validation};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const EXPORT_TRANSFORMATION_TYPE: &str = "Export";
const FILE_PROVIDER: &str = "file";
const EXPORT_PROVIDER: &str = "export";
const GENERIC_PROVIDER: &str = "generic";
const LEGACY_PROVIDER: &str = "legacy";
const PLUGIN_PROVIDER_PREFIX: &str = "plugin:";

/// Semantic node role used by planners, validators, and UI diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRoleKind {
    Source,
    Transform,
    Sink,
    Compatibility,
    Unknown,
}

/// Authority for a role fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRoleAuthority {
    Declared,
    Inferred,
    LegacyCompatibility,
}

/// Output policy expected from a node role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRoleOutputPolicy {
    EmitsRows,
    ConsumesRows,
    Unknown,
}

/// Minimal schema fact used by role checks without depending on DataFrame types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRoleSchema {
    columns: Vec<String>,
}

impl NodeRoleSchema {
    pub fn new(columns: Vec<String>) -> Self {
        Self { columns }
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    fn is_valid(&self) -> bool {
        !self.columns.is_empty() && self.columns.iter().all(|column| !column.trim().is_empty())
    }
}

/// Optional declared role metadata from templates, plugins, or adapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRoleMetadata {
    pub role: NodeRoleKind,
    pub provider: String,
    pub authority: Option<NodeRoleAuthority>,
    pub produced_schema: Option<NodeRoleSchema>,
    pub accepted_schema: Option<NodeRoleSchema>,
    pub compatibility_node_id: Option<String>,
}

/// Normalized node role fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRoleFacts {
    pub node_id: String,
    pub role: NodeRoleKind,
    pub provider: String,
    pub authority: NodeRoleAuthority,
    pub produced_schema: Option<NodeRoleSchema>,
    pub accepted_schema: Option<NodeRoleSchema>,
    pub output_policy: NodeRoleOutputPolicy,
}

/// UI/source-sink template diagnostic derived from role facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRoleDiagnostic {
    pub node_id: String,
    pub role_label: String,
    pub authority_label: String,
    pub provider: String,
    pub output_policy_label: String,
    pub compatibility_note: Option<String>,
}

/// Role-aware planner decision for connecting or ordering nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeRolePlan {
    pub source_node_id: String,
    pub target_node_id: String,
    pub source_policy: NodeRoleOutputPolicy,
    pub target_role: NodeRoleKind,
}

/// Fail-closed role inference and validation errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NodeRoleError {
    #[error("node id is required for role inference")]
    EmptyNodeId,
    #[error("unsupported node role provider: {provider}")]
    UnsupportedProvider { provider: String },
    #[error("declared role metadata for node {node_id} is missing authority")]
    MissingAuthority { node_id: String },
    #[error("source node {node_id} has invalid produced schema")]
    InvalidSourceSchema { node_id: String },
    #[error("sink node {node_id} has invalid accepted schema")]
    InvalidSinkAcceptedSchema { node_id: String },
    #[error("node {node_id} declares role {role:?} but contains conflicting transforms")]
    RoleTransformConflict { node_id: String, role: NodeRoleKind },
    #[error(
        "role metadata for node {node_id} was inferred for stale node {compatibility_node_id}"
    )]
    StaleCompatibilityInference {
        node_id: String,
        compatibility_node_id: String,
    },
    #[error("node {node_id} with role {role:?} cannot produce rows for a target")]
    UnsupportedSourceRole { node_id: String, role: NodeRoleKind },
    #[error("node {node_id} with role {role:?} cannot accept upstream rows")]
    UnsupportedTargetRole { node_id: String, role: NodeRoleKind },
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "transformation iteration and type-name conversion are not const on the pinned compiler"
    )
)]
fn node_has_export_transform(node: &Node) -> bool {
    node.transformations
        .iter()
        .any(|transformation| transformation.type_name.to_string() == EXPORT_TRANSFORMATION_TYPE)
}

fn metadata_provider_supported(provider: &str) -> bool {
    matches!(
        provider,
        FILE_PROVIDER | EXPORT_PROVIDER | GENERIC_PROVIDER | LEGACY_PROVIDER
    ) || provider.starts_with(PLUGIN_PROVIDER_PREFIX)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "role labels are exhaustive so new roles require explicit stable operator text"
    )
)]
const fn role_label(role: NodeRoleKind) -> &'static str {
    match role {
        NodeRoleKind::Source => "source",
        NodeRoleKind::Transform => "transform",
        NodeRoleKind::Sink => "sink",
        NodeRoleKind::Compatibility => "compatibility",
        NodeRoleKind::Unknown => "unknown",
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "authority labels are exhaustive so new authority modes require explicit stable text"
    )
)]
const fn authority_label(authority: NodeRoleAuthority) -> &'static str {
    match authority {
        NodeRoleAuthority::Declared => "declared",
        NodeRoleAuthority::Inferred => "inferred",
        NodeRoleAuthority::LegacyCompatibility => "legacy compatibility",
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "output-policy labels are exhaustive so new policies require explicit stable text"
    )
)]
const fn output_policy_label(policy: NodeRoleOutputPolicy) -> &'static str {
    match policy {
        NodeRoleOutputPolicy::EmitsRows => "emits rows",
        NodeRoleOutputPolicy::ConsumesRows => "consumes rows",
        NodeRoleOutputPolicy::Unknown => "unknown",
    }
}

fn compatibility_note(facts: &NodeRoleFacts) -> Option<String> {
    if facts.authority != NodeRoleAuthority::LegacyCompatibility {
        return None;
    }
    Some(format!(
        "legacy compatibility role inferred for provider {}; connector support is unchanged",
        facts.provider
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "role output policy is exhaustive so new roles require an explicit data-flow policy"
    )
)]
const fn output_policy(role: NodeRoleKind) -> NodeRoleOutputPolicy {
    match role {
        NodeRoleKind::Source | NodeRoleKind::Transform | NodeRoleKind::Compatibility => {
            NodeRoleOutputPolicy::EmitsRows
        }
        NodeRoleKind::Sink => NodeRoleOutputPolicy::ConsumesRows,
        NodeRoleKind::Unknown => NodeRoleOutputPolicy::Unknown,
    }
}

fn validate_node_id(node: &Node) -> Result<(), NodeRoleError> {
    if node.id.trim().is_empty() {
        return Err(NodeRoleError::EmptyNodeId);
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "metadata validation trims and clones owned diagnostics through non-const stable APIs"
    )
)]
fn validate_declared_metadata(
    node: &Node,
    metadata: &NodeRoleMetadata,
) -> Result<(), NodeRoleError> {
    if !metadata_provider_supported(&metadata.provider) {
        return Err(NodeRoleError::UnsupportedProvider {
            provider: metadata.provider.clone(),
        });
    }

    if metadata.authority.is_none() {
        return Err(NodeRoleError::MissingAuthority {
            node_id: node.id.clone(),
        });
    }

    if let Some(compatibility_node_id) = metadata.compatibility_node_id.as_ref() {
        if compatibility_node_id != &node.id {
            return Err(NodeRoleError::StaleCompatibilityInference {
                node_id: node.id.clone(),
                compatibility_node_id: compatibility_node_id.clone(),
            });
        }
    }

    if metadata.role == NodeRoleKind::Source && node_has_export_transform(node) {
        return Err(NodeRoleError::RoleTransformConflict {
            node_id: node.id.clone(),
            role: metadata.role,
        });
    }

    if metadata.role == NodeRoleKind::Source
        && !metadata
            .produced_schema
            .as_ref()
            .is_some_and(NodeRoleSchema::is_valid)
    {
        return Err(NodeRoleError::InvalidSourceSchema {
            node_id: node.id.clone(),
        });
    }

    if metadata.role == NodeRoleKind::Sink
        && !metadata
            .accepted_schema
            .as_ref()
            .is_some_and(NodeRoleSchema::is_valid)
    {
        return Err(NodeRoleError::InvalidSinkAcceptedSchema {
            node_id: node.id.clone(),
        });
    }

    Ok(())
}

fn facts_from_metadata(
    node: &Node,
    metadata: &NodeRoleMetadata,
) -> Result<NodeRoleFacts, NodeRoleError> {
    validate_declared_metadata(node, metadata)?;
    let authority = metadata
        .authority
        .ok_or_else(|| NodeRoleError::MissingAuthority {
            node_id: node.id.clone(),
        })?;

    Ok(NodeRoleFacts {
        node_id: node.id.clone(),
        role: metadata.role,
        provider: metadata.provider.clone(),
        authority,
        produced_schema: metadata.produced_schema.clone(),
        accepted_schema: metadata.accepted_schema.clone(),
        output_policy: output_policy(metadata.role),
    })
}

fn inferred_role(node: &Node) -> (NodeRoleKind, &'static str, NodeRoleAuthority) {
    if node_has_export_transform(node) {
        return (
            NodeRoleKind::Sink,
            EXPORT_PROVIDER,
            NodeRoleAuthority::Inferred,
        );
    }

    if matches!(node.input_source, InputSource::File | InputSource::Original)
        && node.transformations.is_empty()
        && node.validations.is_empty()
    {
        return (
            NodeRoleKind::Source,
            FILE_PROVIDER,
            NodeRoleAuthority::Inferred,
        );
    }

    if !node.transformations.is_empty() || !node.validations.is_empty() {
        return (
            NodeRoleKind::Transform,
            GENERIC_PROVIDER,
            NodeRoleAuthority::Inferred,
        );
    }

    (
        NodeRoleKind::Compatibility,
        LEGACY_PROVIDER,
        NodeRoleAuthority::LegacyCompatibility,
    )
}

/// Infer or normalize a node role fact from node configuration and optional metadata.
pub fn node_role_facts(
    node: &Node,
    metadata: Option<&NodeRoleMetadata>,
) -> Result<NodeRoleFacts, NodeRoleError> {
    validate_node_id(node)?;

    if let Some(metadata) = metadata {
        return facts_from_metadata(node, metadata);
    }

    let (role, provider, authority) = inferred_role(node);
    Ok(NodeRoleFacts {
        node_id: node.id.clone(),
        role,
        provider: provider.to_string(),
        authority,
        produced_schema: None,
        accepted_schema: None,
        output_policy: output_policy(role),
    })
}

/// Validate a role-aware source-to-target planning edge.
pub fn node_role_diagnostic(facts: &NodeRoleFacts) -> NodeRoleDiagnostic {
    NodeRoleDiagnostic {
        node_id: facts.node_id.clone(),
        role_label: role_label(facts.role).to_string(),
        authority_label: authority_label(facts.authority).to_string(),
        provider: facts.provider.clone(),
        output_policy_label: output_policy_label(facts.output_policy).to_string(),
        compatibility_note: compatibility_note(facts),
    }
}

pub fn node_role_diagnostics(facts: &[NodeRoleFacts]) -> Vec<NodeRoleDiagnostic> {
    facts.iter().map(node_role_diagnostic).collect()
}

/// Validate a role-aware source-to-target planning edge.
pub fn plan_role_connection(
    source: &NodeRoleFacts,
    target: &NodeRoleFacts,
) -> Result<NodeRolePlan, NodeRoleError> {
    if !matches!(
        source.role,
        NodeRoleKind::Source | NodeRoleKind::Transform | NodeRoleKind::Compatibility
    ) {
        return Err(NodeRoleError::UnsupportedSourceRole {
            node_id: source.node_id.clone(),
            role: source.role,
        });
    }

    if !matches!(target.role, NodeRoleKind::Transform | NodeRoleKind::Sink) {
        return Err(NodeRoleError::UnsupportedTargetRole {
            node_id: target.node_id.clone(),
            role: target.role,
        });
    }

    if source.output_policy != NodeRoleOutputPolicy::EmitsRows {
        return Err(NodeRoleError::UnsupportedSourceRole {
            node_id: source.node_id.clone(),
            role: source.role,
        });
    }

    Ok(NodeRolePlan {
        source_node_id: source.node_id.clone(),
        target_node_id: target.node_id.clone(),
        source_policy: source.output_policy,
        target_role: target.role,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE_SOURCE_ID: &str = "file-source";
    const TRANSFORM_ID: &str = "transform-node";
    const VALIDATION_ID: &str = "validation-node";
    const EXPORT_ID: &str = "export-node";
    const PLUGIN_SOURCE_ID: &str = "plugin-source";
    const PLUGIN_SINK_ID: &str = "plugin-sink";
    const LEGACY_ID: &str = "legacy-node";
    const EMPTY_ID: &str = "";
    const MISSING_AUTHORITY_ID: &str = "missing-authority";
    const STALE_ID: &str = "stale-node";
    const STALE_COMPATIBILITY_ID: &str = "other-node";
    const UNSUPPORTED_PROVIDER: &str = "external-unknown";
    const PLUGIN_SOURCE_PROVIDER: &str = "plugin:s3-source";
    const PLUGIN_SINK_PROVIDER: &str = "plugin:s3-sink";
    const CUSTOMER_COLUMN: &str = "customer_id";
    const AMOUNT_COLUMN: &str = "amount";

    fn node(id: &str) -> Node {
        let mut node = Node::default();
        node.id = id.to_string();
        node.name = id.to_string();
        node
    }

    fn transform_node() -> Node {
        let mut node = node(TRANSFORM_ID);
        node.input_source = InputSource::Node(FILE_SOURCE_ID.to_string());
        node.transformations.push(Transformation::new(
            "Uppercase",
            CUSTOMER_COLUMN,
            "uppercase customer",
        ));
        node
    }

    fn validation_node() -> Node {
        let mut node = node(VALIDATION_ID);
        node.input_source = InputSource::Node(TRANSFORM_ID.to_string());
        node.validations.push(Validation::new(
            "customer required",
            "customer_id IS NOT NULL",
            "customer id is required",
        ));
        node
    }

    fn export_node() -> Node {
        let mut node = node(EXPORT_ID);
        node.input_source = InputSource::Node(TRANSFORM_ID.to_string());
        node.transformations.push(Transformation::new(
            EXPORT_TRANSFORMATION_TYPE,
            "",
            "export rows",
        ));
        node
    }

    fn schema() -> NodeRoleSchema {
        NodeRoleSchema::new(vec![CUSTOMER_COLUMN.to_string(), AMOUNT_COLUMN.to_string()])
    }

    fn metadata(role: NodeRoleKind, provider: &str) -> NodeRoleMetadata {
        NodeRoleMetadata {
            role,
            provider: provider.to_string(),
            authority: Some(NodeRoleAuthority::Declared),
            produced_schema: (role == NodeRoleKind::Source).then(schema),
            accepted_schema: (role == NodeRoleKind::Sink).then(schema),
            compatibility_node_id: None,
        }
    }

    #[test]
    fn infers_builtin_source_transform_sink_and_legacy_roles() {
        let source = node(FILE_SOURCE_ID);
        let transform = transform_node();
        let validation = validation_node();
        let export = export_node();
        let mut legacy = node(LEGACY_ID);
        legacy.input_source = InputSource::Node(FILE_SOURCE_ID.to_string());

        assert_eq!(
            node_role_facts(&source, None).map(|facts| facts.role),
            Ok(NodeRoleKind::Source)
        );
        assert_eq!(
            node_role_facts(&transform, None).map(|facts| facts.role),
            Ok(NodeRoleKind::Transform)
        );
        assert_eq!(
            node_role_facts(&validation, None).map(|facts| facts.role),
            Ok(NodeRoleKind::Transform)
        );
        assert_eq!(
            node_role_facts(&export, None).map(|facts| facts.role),
            Ok(NodeRoleKind::Sink)
        );
        assert_eq!(
            node_role_facts(&legacy, None).map(|facts| facts.role),
            Ok(NodeRoleKind::Compatibility)
        );
    }

    #[test]
    fn declared_plugin_source_and_sink_roles_preserve_schema_facts() {
        let source = node(PLUGIN_SOURCE_ID);
        let sink = node(PLUGIN_SINK_ID);

        let source_facts = node_role_facts(
            &source,
            Some(&metadata(NodeRoleKind::Source, PLUGIN_SOURCE_PROVIDER)),
        );
        let sink_facts = node_role_facts(
            &sink,
            Some(&metadata(NodeRoleKind::Sink, PLUGIN_SINK_PROVIDER)),
        );

        assert_eq!(
            source_facts.as_ref().map(|facts| facts.role),
            Ok(NodeRoleKind::Source)
        );
        assert_eq!(
            source_facts
                .as_ref()
                .ok()
                .and_then(|facts| facts.produced_schema.as_ref())
                .map(NodeRoleSchema::columns),
            Some(schema().columns())
        );
        assert_eq!(
            sink_facts.as_ref().map(|facts| facts.role),
            Ok(NodeRoleKind::Sink)
        );
        assert_eq!(
            sink_facts
                .as_ref()
                .ok()
                .and_then(|facts| facts.accepted_schema.as_ref())
                .map(NodeRoleSchema::columns),
            Some(schema().columns())
        );
    }

    #[test]
    fn role_plan_accepts_source_to_transform_and_transform_to_sink() {
        let source = node_role_facts(&node(FILE_SOURCE_ID), None).expect("source role");
        let transform = node_role_facts(&transform_node(), None).expect("transform role");
        let sink = node_role_facts(&export_node(), None).expect("sink role");

        assert_eq!(
            plan_role_connection(&source, &transform),
            Ok(NodeRolePlan {
                source_node_id: FILE_SOURCE_ID.to_string(),
                target_node_id: TRANSFORM_ID.to_string(),
                source_policy: NodeRoleOutputPolicy::EmitsRows,
                target_role: NodeRoleKind::Transform,
            })
        );
        assert_eq!(
            plan_role_connection(&transform, &sink),
            Ok(NodeRolePlan {
                source_node_id: TRANSFORM_ID.to_string(),
                target_node_id: EXPORT_ID.to_string(),
                source_policy: NodeRoleOutputPolicy::EmitsRows,
                target_role: NodeRoleKind::Sink,
            })
        );
    }

    #[test]
    fn invalid_metadata_and_unsupported_roles_fail_closed() {
        let empty = node(EMPTY_ID);
        let source_with_export = export_node();
        let mut unsupported = metadata(NodeRoleKind::Source, UNSUPPORTED_PROVIDER);
        let mut missing_authority = metadata(NodeRoleKind::Transform, GENERIC_PROVIDER);
        missing_authority.authority = None;
        let mut invalid_source_schema = metadata(NodeRoleKind::Source, PLUGIN_SOURCE_PROVIDER);
        invalid_source_schema.produced_schema = Some(NodeRoleSchema::new(vec![String::new()]));
        let mut invalid_sink_schema = metadata(NodeRoleKind::Sink, PLUGIN_SINK_PROVIDER);
        invalid_sink_schema.accepted_schema = Some(NodeRoleSchema::new(Vec::new()));
        let mut stale = metadata(NodeRoleKind::Compatibility, LEGACY_PROVIDER);
        stale.compatibility_node_id = Some(STALE_COMPATIBILITY_ID.to_string());
        unsupported.authority = Some(NodeRoleAuthority::Declared);

        assert_eq!(
            node_role_facts(&empty, None),
            Err(NodeRoleError::EmptyNodeId)
        );
        assert!(matches!(
            node_role_facts(&node(FILE_SOURCE_ID), Some(&unsupported)),
            Err(NodeRoleError::UnsupportedProvider { .. })
        ));
        assert_eq!(
            node_role_facts(&node(MISSING_AUTHORITY_ID), Some(&missing_authority)),
            Err(NodeRoleError::MissingAuthority {
                node_id: MISSING_AUTHORITY_ID.to_string(),
            })
        );
        assert!(matches!(
            node_role_facts(&node(PLUGIN_SOURCE_ID), Some(&invalid_source_schema)),
            Err(NodeRoleError::InvalidSourceSchema { .. })
        ));
        assert!(matches!(
            node_role_facts(&node(PLUGIN_SINK_ID), Some(&invalid_sink_schema)),
            Err(NodeRoleError::InvalidSinkAcceptedSchema { .. })
        ));
        assert!(matches!(
            node_role_facts(
                &source_with_export,
                Some(&metadata(NodeRoleKind::Source, PLUGIN_SOURCE_PROVIDER))
            ),
            Err(NodeRoleError::RoleTransformConflict { .. })
        ));
        assert_eq!(
            node_role_facts(&node(STALE_ID), Some(&stale)),
            Err(NodeRoleError::StaleCompatibilityInference {
                node_id: STALE_ID.to_string(),
                compatibility_node_id: STALE_COMPATIBILITY_ID.to_string(),
            })
        );
    }

    #[test]
    fn role_diagnostics_surface_declared_inferred_and_compatibility_roles() {
        let declared_sink = node_role_facts(
            &node(PLUGIN_SINK_ID),
            Some(&metadata(NodeRoleKind::Sink, PLUGIN_SINK_PROVIDER)),
        )
        .expect("declared sink facts");
        let inferred_export = node_role_facts(&export_node(), None).expect("inferred export sink");
        let mut legacy_node = node(LEGACY_ID);
        legacy_node.input_source = InputSource::Node(FILE_SOURCE_ID.to_string());
        let legacy = node_role_facts(&legacy_node, None).expect("legacy compatibility facts");

        let diagnostics = node_role_diagnostics(&[declared_sink, inferred_export, legacy]);

        assert_eq!(diagnostics[0].role_label, "sink");
        assert_eq!(diagnostics[0].authority_label, "declared");
        assert_eq!(diagnostics[0].output_policy_label, "consumes rows");
        assert_eq!(diagnostics[1].authority_label, "inferred");
        assert_eq!(diagnostics[2].role_label, "compatibility");
        assert!(diagnostics[2]
            .compatibility_note
            .as_deref()
            .is_some_and(|note| note.contains("connector support is unchanged")));
    }

    #[test]
    fn role_plan_rejects_sinks_as_sources_and_sources_as_targets() {
        let source = node_role_facts(&node(FILE_SOURCE_ID), None).expect("source role");
        let sink = node_role_facts(&export_node(), None).expect("sink role");

        assert_eq!(
            plan_role_connection(&sink, &source),
            Err(NodeRoleError::UnsupportedSourceRole {
                node_id: EXPORT_ID.to_string(),
                role: NodeRoleKind::Sink,
            })
        );
        assert_eq!(
            plan_role_connection(&source, &source),
            Err(NodeRoleError::UnsupportedTargetRole {
                node_id: FILE_SOURCE_ID.to_string(),
                role: NodeRoleKind::Source,
            })
        );
    }
}
