// Port topology and role boundary behavior.
use super::{
    DATAFRAME_PORT_TYPE_TAG, MATCHED_OUTPUT_PORT_LABEL, NodePortRoleFacts,
    PRIMARY_INPUT_PORT_LABEL, PortDirection, PortRole, PortSpec, PortTopologyError,
    node_port_role_facts, node_port_topology,
};
use crate::pipeline::{NodeRoleKind, NodeSpec, TransformationSpec, ValidationSpec};

#[test]
fn built_in_roles_decode_by_direction_without_claiming_custom_labels() {
    for role in [
        PortRole::PrimaryInput,
        PortRole::JoinInput,
        PortRole::MatchedOutput,
        PortRole::UnmatchedOutput,
    ] {
        assert_eq!(
            PortRole::from_label(role.direction(), role.label()),
            Some(role)
        );
        let opposite = if role.is_input() {
            PortDirection::Output
        } else {
            PortDirection::Input
        };
        assert_eq!(PortRole::from_label(opposite, role.label()), None);
    }
    assert_eq!(PortRole::from_label(PortDirection::Input, "custom"), None);
    assert_eq!(PortRole::from_label(PortDirection::Output, "custom"), None);
}

fn transformation(type_name: &str, enabled: bool) -> TransformationSpec {
    TransformationSpec {
        type_name: type_name.into(),
        enabled,
        ..TransformationSpec::default()
    }
}

#[test]
fn declared_source_ignores_disabled_steps_but_rejects_enabled_steps() {
    let mut node = NodeSpec::new(
        crate::pipeline::NodeId::try_from("source").expect("valid fixture ID"),
        "Source",
    );
    node.transformations = alloc::vec![
        transformation("Join", false),
        transformation("ConditionalSplit", false),
        transformation("Export", false),
    ];
    node.validations.push(ValidationSpec {
        enabled: false,
        ..ValidationSpec::default()
    });

    // Inference retains the existing distinction between no steps and disabled steps.
    assert!(node_port_role_facts(&node).unwrap().primary_input);
    node.role = Some(NodeRoleKind::Source);
    assert_eq!(
        node_port_role_facts(&node),
        Ok(NodePortRoleFacts {
            primary_input: false,
            join_input: false,
            matched_output: true,
            unmatched_output: false,
        })
    );
    let topology = node_port_topology(&node).unwrap();
    assert!(topology.inputs.is_empty());
    assert_eq!(
        topology.outputs,
        alloc::vec![PortSpec::new(
            MATCHED_OUTPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG
        )]
    );

    node.transformations[0].enabled = true;
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::SourceCannotJoin)
    );
    node.transformations[0].enabled = false;
    node.transformations.push(transformation("Trim", true));
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::SourceCannotTransform)
    );
    node.transformations.pop();
    node.validations[0].enabled = true;
    node.validations[0].active = false;
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::SourceCannotTransform)
    );
}

#[test]
fn enabled_export_split_is_terminal_for_declared_and_inferred_sink() {
    let mut node = NodeSpec::new(
        crate::pipeline::NodeId::try_from("export").expect("valid fixture ID"),
        "Export",
    );
    node.transformations = alloc::vec![
        transformation("Export", true),
        transformation("ConditionalSplit", true),
    ];

    let inferred_facts = node_port_role_facts(&node).unwrap();
    let inferred_topology = node_port_topology(&node).unwrap();
    node.role = Some(NodeRoleKind::Sink);
    let declared_facts = node_port_role_facts(&node).unwrap();
    let declared_topology = node_port_topology(&node).unwrap();

    let terminal_facts = NodePortRoleFacts {
        primary_input: true,
        join_input: false,
        matched_output: false,
        unmatched_output: false,
    };
    assert_eq!(inferred_facts, terminal_facts);
    assert_eq!(declared_facts, terminal_facts);
    assert_eq!(inferred_topology, declared_topology);
    assert_eq!(
        declared_topology.inputs,
        alloc::vec![PortSpec::new(
            PRIMARY_INPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG
        )]
    );
    assert!(declared_topology.outputs.is_empty());
}

#[test]
fn join_and_export_cannot_project_a_terminal_node() {
    let mut node = NodeSpec::new(
        crate::pipeline::NodeId::try_from("joined_export").expect("valid fixture ID"),
        "Joined Export",
    );
    node.transformations =
        alloc::vec![transformation("Join", true), transformation("Export", true),];
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::JoinCannotExport)
    );

    node.transformations[1].enabled = false;
    let join_only = node_port_topology(&node).unwrap();
    assert_eq!(join_only.inputs.len(), 2);
    assert_eq!(join_only.outputs.len(), 1);

    node.transformations[1].enabled = true;
    node.transformations[0].enabled = false;
    let export_only = node_port_topology(&node).unwrap();
    assert_eq!(export_only.inputs.len(), 1);
    assert!(export_only.outputs.is_empty());
}

#[test]
fn join_rejects_every_other_enabled_transformation_before_projecting_ports() {
    let mut node = NodeSpec::new(
        crate::pipeline::NodeId::try_from("joined").expect("valid fixture ID"),
        "Joined",
    );
    for other in ["Trim", "ConditionalSplit", "Join"] {
        node.transformations =
            alloc::vec![transformation("Join", true), transformation(other, true),];
        assert_eq!(
            node_port_topology(&node),
            Err(PortTopologyError::JoinRequiresSoleTransformation),
            "{other} after Join must not project executable ports",
        );
        node.transformations.reverse();
        assert_eq!(
            node_port_topology(&node),
            Err(PortTopologyError::JoinRequiresSoleTransformation),
            "{other} before Join must not project executable ports",
        );
        node.transformations[0].enabled = false;
        let topology = node_port_topology(&node).unwrap();
        assert_eq!(topology.inputs.len(), 2);
        assert_eq!(topology.outputs.len(), 1);
    }
}

#[test]
fn declared_sink_split_without_enabled_export_is_rejected() {
    let mut node = NodeSpec::new(
        crate::pipeline::NodeId::try_from("sink").expect("valid fixture ID"),
        "Sink",
    );
    node.role = Some(NodeRoleKind::Sink);
    node.transformations
        .push(transformation("ConditionalSplit", true));
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::SinkCannotSplit)
    );

    node.transformations.push(transformation("Export", false));
    assert_eq!(
        node_port_topology(&node),
        Err(PortTopologyError::SinkCannotSplit)
    );
}
