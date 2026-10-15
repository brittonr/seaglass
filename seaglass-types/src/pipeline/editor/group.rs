//! Durable editor metadata for visual node groups.
//!
//! Groups are display/editor metadata only. They do not change pipeline DAG
//! execution order.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Stable editor group metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorNodeGroup {
    pub group_id: String,
    pub label: String,
    pub member_node_ids: Vec<String>,
    pub collapsed: bool,
    pub layout_bounds: Option<GroupLayoutBounds>,
    pub display_order: u32,
}

/// Optional group layout box in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupLayoutBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Group metadata validation error.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum EditorNodeGroupError {
    #[error("group id is required")]
    EmptyGroupId,
    #[error("group label is required")]
    EmptyLabel,
    #[error("duplicate group id: {group_id}")]
    DuplicateGroupId { group_id: String },
    #[error("group {group_id} references missing member node {node_id}")]
    MissingMember { group_id: String, node_id: String },
    #[error("group {group_id} contains duplicate member node {node_id}")]
    DuplicateMember { group_id: String, node_id: String },
    #[error("group {group_id} has invalid layout bounds")]
    InvalidBounds { group_id: String },
    #[error("nested groups are not supported: {group_id} -> {nested_group_id}")]
    InvalidNesting {
        group_id: String,
        nested_group_id: String,
    },
    #[error("group command references missing group {group_id}")]
    MissingGroup { group_id: String },
}

/// Undoable group operation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditorNodeGroupOperation {
    Create(EditorNodeGroup),
    Rename {
        group_id: String,
        label: String,
    },
    Collapse {
        group_id: String,
    },
    Expand {
        group_id: String,
    },
    Move {
        group_id: String,
        bounds: GroupLayoutBounds,
    },
    Delete {
        group_id: String,
    },
    Duplicate {
        group_id: String,
        new_group_id: String,
        label: String,
    },
    SetMembers {
        group_id: String,
        member_node_ids: Vec<String>,
    },
}

/// Planned undoable group command metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorNodeGroupCommandPlan {
    pub operation: EditorNodeGroupOperation,
    pub affected_group_ids: Vec<String>,
    pub before: Vec<EditorNodeGroup>,
    pub after: Vec<EditorNodeGroup>,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeSet construction and String cloning are not const on the pinned compiler"
    )
)]
fn known_node_set(node_ids: &[String]) -> BTreeSet<String> {
    node_ids.iter().cloned().collect()
}

fn group_map(groups: &[EditorNodeGroup]) -> BTreeMap<String, EditorNodeGroup> {
    groups
        .iter()
        .map(|group| (group.group_id.clone(), group.clone()))
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invalid-bound diagnostics clone an owned group ID through non-const stable APIs"
    )
)]
fn validate_bounds(group: &EditorNodeGroup) -> Result<(), EditorNodeGroupError> {
    if let Some(bounds) = group.layout_bounds {
        if bounds.width == 0 || bounds.height == 0 {
            return Err(EditorNodeGroupError::InvalidBounds {
                group_id: group.group_id.clone(),
            });
        }
    }

    Ok(())
}

fn validate_group_shape(group: &EditorNodeGroup) -> Result<(), EditorNodeGroupError> {
    if group.group_id.trim().is_empty() {
        return Err(EditorNodeGroupError::EmptyGroupId);
    }

    if group.label.trim().is_empty() {
        return Err(EditorNodeGroupError::EmptyLabel);
    }

    validate_bounds(group)
}

fn validate_group_members(
    group: &EditorNodeGroup,
    known_nodes: &BTreeSet<String>,
    group_ids: &BTreeSet<String>,
) -> Result<(), EditorNodeGroupError> {
    let mut members = BTreeSet::new();
    for member in &group.member_node_ids {
        if group_ids.contains(member) {
            return Err(EditorNodeGroupError::InvalidNesting {
                group_id: group.group_id.clone(),
                nested_group_id: member.clone(),
            });
        }

        if !known_nodes.contains(member) {
            return Err(EditorNodeGroupError::MissingMember {
                group_id: group.group_id.clone(),
                node_id: member.clone(),
            });
        }

        if !members.insert(member.clone()) {
            return Err(EditorNodeGroupError::DuplicateMember {
                group_id: group.group_id.clone(),
                node_id: member.clone(),
            });
        }
    }

    Ok(())
}

/// Validate group metadata without consulting execution edges.
pub fn validate_editor_node_groups(
    groups: &[EditorNodeGroup],
    node_ids: &[String],
) -> Result<(), EditorNodeGroupError> {
    let known_nodes = known_node_set(node_ids);
    let mut group_ids = BTreeSet::new();
    for group in groups {
        validate_group_shape(group)?;
        if !group_ids.insert(group.group_id.clone()) {
            return Err(EditorNodeGroupError::DuplicateGroupId {
                group_id: group.group_id.clone(),
            });
        }
    }

    for group in groups {
        validate_group_members(group, &known_nodes, &group_ids)?;
    }

    Ok(())
}

fn sorted_group(mut group: EditorNodeGroup) -> EditorNodeGroup {
    group.member_node_ids.sort();
    group.member_node_ids.dedup();
    group
}

fn next_display_order(groups: &[EditorNodeGroup]) -> u32 {
    groups
        .iter()
        .map(|group| group.display_order)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn validate_command_groups(
    groups: &[EditorNodeGroup],
    node_ids: &[String],
) -> Result<(), EditorNodeGroupError> {
    validate_editor_node_groups(groups, node_ids)
}

/// Plan an undoable group operation without mutating editor state.
pub fn plan_editor_node_group_operation(
    groups: &[EditorNodeGroup],
    node_ids: &[String],
    operation: EditorNodeGroupOperation,
) -> Result<EditorNodeGroupCommandPlan, EditorNodeGroupError> {
    validate_command_groups(groups, node_ids)?;
    let existing = group_map(groups);
    let mut after = groups.to_vec();
    let before = groups.to_vec();
    let mut affected_group_ids = Vec::new();

    match &operation {
        EditorNodeGroupOperation::Create(group) => {
            if existing.contains_key(&group.group_id) {
                return Err(EditorNodeGroupError::DuplicateGroupId {
                    group_id: group.group_id.clone(),
                });
            }
            let group = sorted_group(group.clone());
            validate_editor_node_groups(std::slice::from_ref(&group), node_ids)?;
            affected_group_ids.push(group.group_id.clone());
            after.push(group);
        }
        EditorNodeGroupOperation::Rename { group_id, label } => {
            let Some(group) = after.iter_mut().find(|group| group.group_id == *group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            if label.trim().is_empty() {
                return Err(EditorNodeGroupError::EmptyLabel);
            }
            group.label = label.clone();
            affected_group_ids.push(group_id.clone());
        }
        EditorNodeGroupOperation::Collapse { group_id } => {
            let Some(group) = after.iter_mut().find(|group| group.group_id == *group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            group.collapsed = true;
            affected_group_ids.push(group_id.clone());
        }
        EditorNodeGroupOperation::Expand { group_id } => {
            let Some(group) = after.iter_mut().find(|group| group.group_id == *group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            group.collapsed = false;
            affected_group_ids.push(group_id.clone());
        }
        EditorNodeGroupOperation::Move { group_id, bounds } => {
            let Some(group) = after.iter_mut().find(|group| group.group_id == *group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            group.layout_bounds = Some(*bounds);
            validate_bounds(group)?;
            affected_group_ids.push(group_id.clone());
        }
        EditorNodeGroupOperation::Delete { group_id } => {
            if !existing.contains_key(group_id) {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            }
            after.retain(|group| group.group_id != *group_id);
            affected_group_ids.push(group_id.clone());
        }
        EditorNodeGroupOperation::Duplicate {
            group_id,
            new_group_id,
            label,
        } => {
            let Some(source) = existing.get(group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            if existing.contains_key(new_group_id) {
                return Err(EditorNodeGroupError::DuplicateGroupId {
                    group_id: new_group_id.clone(),
                });
            }
            let mut duplicated = source.clone();
            duplicated.group_id = new_group_id.clone();
            duplicated.label = label.clone();
            duplicated.display_order = next_display_order(groups);
            validate_editor_node_groups(&[duplicated.clone()], node_ids)?;
            affected_group_ids.push(new_group_id.clone());
            after.push(duplicated);
        }
        EditorNodeGroupOperation::SetMembers {
            group_id,
            member_node_ids,
        } => {
            let Some(group) = after.iter_mut().find(|group| group.group_id == *group_id) else {
                return Err(EditorNodeGroupError::MissingGroup {
                    group_id: group_id.clone(),
                });
            };
            group.member_node_ids = member_node_ids.clone();
            *group = sorted_group(group.clone());
            validate_editor_node_groups(&after, node_ids)?;
            affected_group_ids.push(group_id.clone());
        }
    }

    validate_editor_node_groups(&after, node_ids)?;

    Ok(EditorNodeGroupCommandPlan {
        operation,
        affected_group_ids,
        before,
        after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUP_A: &str = "group-a";
    const GROUP_B: &str = "group-b";
    const NODE_A: &str = "node-a";
    const NODE_B: &str = "node-b";
    const NODE_C: &str = "node-c";
    const MISSING_NODE: &str = "missing-node";
    const LABEL_A: &str = "Inputs";
    const LABEL_B: &str = "Outputs";
    const MOVE_X: i32 = 10;
    const MOVE_Y: i32 = 20;
    const MOVE_WIDTH: u32 = 300;
    const MOVE_HEIGHT: u32 = 120;

    fn nodes() -> Vec<String> {
        vec![NODE_A.to_string(), NODE_B.to_string(), NODE_C.to_string()]
    }

    fn bounds() -> GroupLayoutBounds {
        GroupLayoutBounds {
            x: MOVE_X,
            y: MOVE_Y,
            width: MOVE_WIDTH,
            height: MOVE_HEIGHT,
        }
    }

    fn group(group_id: &str, label: &str, members: &[&str]) -> EditorNodeGroup {
        EditorNodeGroup {
            group_id: group_id.to_string(),
            label: label.to_string(),
            member_node_ids: members.iter().map(|member| (*member).to_string()).collect(),
            collapsed: false,
            layout_bounds: None,
            display_order: 0,
        }
    }
    #[test]
    fn validates_group_metadata_and_command_plans() {
        let initial = vec![group(GROUP_A, LABEL_A, &[NODE_B, NODE_A])];
        assert_eq!(validate_editor_node_groups(&initial, &nodes()), Ok(()));

        let create = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Create(EditorNodeGroup {
                display_order: 1,
                ..group(GROUP_B, LABEL_B, &[NODE_C])
            }),
        )
        .expect("create plan");
        assert_eq!(create.affected_group_ids, vec![GROUP_B.to_string()]);
        assert_eq!(create.after.len(), 2);

        let rename = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Rename {
                group_id: GROUP_A.to_string(),
                label: LABEL_B.to_string(),
            },
        )
        .expect("rename plan");
        assert_eq!(rename.after[0].label, LABEL_B);

        let collapse = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Collapse {
                group_id: GROUP_A.to_string(),
            },
        )
        .expect("collapse plan");
        assert!(collapse.after[0].collapsed);

        let expand = plan_editor_node_group_operation(
            &collapse.after,
            &nodes(),
            EditorNodeGroupOperation::Expand {
                group_id: GROUP_A.to_string(),
            },
        )
        .expect("expand plan");
        assert!(!expand.after[0].collapsed);

        let moved = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Move {
                group_id: GROUP_A.to_string(),
                bounds: bounds(),
            },
        )
        .expect("move plan");
        assert_eq!(moved.after[0].layout_bounds, Some(bounds()));

        let duplicated = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Duplicate {
                group_id: GROUP_A.to_string(),
                new_group_id: GROUP_B.to_string(),
                label: LABEL_B.to_string(),
            },
        )
        .expect("duplicate plan");
        assert_eq!(duplicated.after.len(), 2);
        assert_eq!(duplicated.after[1].display_order, 1);

        let members = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::SetMembers {
                group_id: GROUP_A.to_string(),
                member_node_ids: vec![NODE_C.to_string(), NODE_A.to_string()],
            },
        )
        .expect("set members plan");
        assert_eq!(
            members.after[0].member_node_ids,
            vec![NODE_A.to_string(), NODE_C.to_string()]
        );

        let deleted = plan_editor_node_group_operation(
            &initial,
            &nodes(),
            EditorNodeGroupOperation::Delete {
                group_id: GROUP_A.to_string(),
            },
        )
        .expect("delete plan");
        assert!(deleted.after.is_empty());
    }

    #[test]
    fn rejects_duplicate_groups_missing_members_invalid_bounds_and_nesting() {
        let duplicate_groups = vec![
            group(GROUP_A, LABEL_A, &[NODE_A]),
            group(GROUP_A, LABEL_B, &[NODE_B]),
        ];
        let missing_member = vec![group(GROUP_A, LABEL_A, &[MISSING_NODE])];
        let duplicate_member = vec![group(GROUP_A, LABEL_A, &[NODE_A, NODE_A])];
        let nested = vec![
            group(GROUP_A, LABEL_A, &[GROUP_B]),
            group(GROUP_B, LABEL_B, &[NODE_B]),
        ];
        let invalid_bounds = vec![EditorNodeGroup {
            layout_bounds: Some(GroupLayoutBounds {
                x: MOVE_X,
                y: MOVE_Y,
                width: 0,
                height: MOVE_HEIGHT,
            }),
            ..group(GROUP_A, LABEL_A, &[NODE_A])
        }];

        assert_eq!(
            validate_editor_node_groups(&duplicate_groups, &nodes()),
            Err(EditorNodeGroupError::DuplicateGroupId {
                group_id: GROUP_A.to_string(),
            })
        );
        assert_eq!(
            validate_editor_node_groups(&missing_member, &nodes()),
            Err(EditorNodeGroupError::MissingMember {
                group_id: GROUP_A.to_string(),
                node_id: MISSING_NODE.to_string(),
            })
        );
        assert_eq!(
            validate_editor_node_groups(&duplicate_member, &nodes()),
            Err(EditorNodeGroupError::DuplicateMember {
                group_id: GROUP_A.to_string(),
                node_id: NODE_A.to_string(),
            })
        );
        assert_eq!(
            validate_editor_node_groups(&nested, &nodes()),
            Err(EditorNodeGroupError::InvalidNesting {
                group_id: GROUP_A.to_string(),
                nested_group_id: GROUP_B.to_string(),
            })
        );
        assert_eq!(
            validate_editor_node_groups(&invalid_bounds, &nodes()),
            Err(EditorNodeGroupError::InvalidBounds {
                group_id: GROUP_A.to_string(),
            })
        );
    }

    #[test]
    fn rejects_command_errors_without_mutating_group_state() {
        let initial = vec![group(GROUP_A, LABEL_A, &[NODE_A])];

        assert_eq!(
            plan_editor_node_group_operation(
                &initial,
                &nodes(),
                EditorNodeGroupOperation::Rename {
                    group_id: GROUP_A.to_string(),
                    label: String::new(),
                },
            ),
            Err(EditorNodeGroupError::EmptyLabel)
        );
        assert_eq!(
            plan_editor_node_group_operation(
                &initial,
                &nodes(),
                EditorNodeGroupOperation::Delete {
                    group_id: GROUP_B.to_string(),
                },
            ),
            Err(EditorNodeGroupError::MissingGroup {
                group_id: GROUP_B.to_string(),
            })
        );
        assert_eq!(
            plan_editor_node_group_operation(
                &initial,
                &nodes(),
                EditorNodeGroupOperation::Create(group(GROUP_A, LABEL_A, &[NODE_A])),
            ),
            Err(EditorNodeGroupError::DuplicateGroupId {
                group_id: GROUP_A.to_string(),
            })
        );
    }
}
