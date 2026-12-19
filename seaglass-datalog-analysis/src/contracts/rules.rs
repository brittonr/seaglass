//! Functional-dependency and acyclic-hierarchy Datalog contract evaluators.

/// Column type pair for a functional-dependency contract (`determinant -> dependent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionalDependencyTypes {
    pub determinant: crate::domain::ValueType,
    pub dependent: crate::domain::ValueType,
}

/// Evaluate a functional dependency (`determinant -> dependent`) directly in positive Datalog.
pub fn evaluate_functional_dependency_contract(
    contract_id: &str,
    node_id: &str,
    types: FunctionalDependencyTypes,
    pairs: &[(crate::domain::Value, crate::domain::Value)],
    limits: crate::budget::Limits,
) -> Result<super::ContractVerificationReceipt, crate::errors::ShapeError> {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(node_id, "");
    let rows = pairs
        .iter()
        .enumerate()
        .map(|(row_idx, (det, dep))| crate::snapshot::Row {
            values: vec![det.clone(), dep.clone()],
            original_row: Some(u64::try_from(row_idx).unwrap_or(u64::MAX)),
        })
        .collect();
    let relation = crate::snapshot::Relation::new(
        vec![types.determinant, types.dependent],
        super::CONTRACT_SCHEMA_VERSION,
        rows,
    )?;
    let program = functional_dependency_program(contract_id, types);
    let slots = vec![crate::snapshot::InputSlot::complete(
        crate::snapshot::SlotTarget {
            relation: "fd_row",
            node_id,
        },
        relation,
    )];
    Ok(super::run_and_seal(
        contract_id,
        "functional_dependency",
        &program,
        &slots,
        limits,
    ))
}

/// Evaluate an acyclic-hierarchy contract via recursive transitive closure in positive Datalog.
pub fn evaluate_acyclic_hierarchy_contract(
    contract_id: &str,
    node_id: &str,
    node_type: crate::domain::ValueType,
    edges: &[(crate::domain::Value, crate::domain::Value)],
    limits: crate::budget::Limits,
) -> Result<super::ContractVerificationReceipt, crate::errors::ShapeError> {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(node_id, "");
    let rows = edges
        .iter()
        .enumerate()
        .map(|(row_idx, (child, parent))| crate::snapshot::Row {
            values: vec![child.clone(), parent.clone()],
            original_row: Some(u64::try_from(row_idx).unwrap_or(u64::MAX)),
        })
        .collect();
    let relation = crate::snapshot::Relation::new(
        vec![node_type, node_type],
        super::CONTRACT_SCHEMA_VERSION,
        rows,
    )?;
    let program = acyclic_hierarchy_program(contract_id, node_type);
    let slots = vec![crate::snapshot::InputSlot::complete(
        crate::snapshot::SlotTarget {
            relation: "edge",
            node_id,
        },
        relation,
    )];
    Ok(super::run_and_seal(
        contract_id,
        "acyclic_hierarchy",
        &program,
        &slots,
        limits,
    ))
}

fn functional_dependency_program(
    contract_id: &str,
    types: FunctionalDependencyTypes,
) -> crate::fragment::Program {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(types.determinant, crate::domain::ValueType::Record);
    crate::fragment::Program {
        schema_version: super::CONTRACT_SCHEMA_VERSION,
        inputs: vec![crate::fragment::RelationDecl::new(
            "fd_row",
            vec![types.determinant, types.dependent],
        )],
        derived: vec![crate::fragment::RelationDecl::new(
            "fd_violation",
            vec![
                types.determinant,
                crate::domain::ValueType::Record,
                crate::domain::ValueType::Record,
            ],
        )],
        rules: vec![crate::fragment::Rule {
            id: contract_id.to_string(),
            head: crate::fragment::Atom::new(
                "fd_violation",
                vec![
                    crate::fragment::Term::var("k"),
                    crate::fragment::Term::var("r1"),
                    crate::fragment::Term::var("r2"),
                ],
            ),
            body: vec![
                crate::fragment::Literal::Atom(
                    crate::fragment::Atom::new(
                        "fd_row",
                        vec![
                            crate::fragment::Term::var("k"),
                            crate::fragment::Term::var("v1"),
                        ],
                    )
                    .with_record("r1"),
                ),
                crate::fragment::Literal::Atom(
                    crate::fragment::Atom::new(
                        "fd_row",
                        vec![
                            crate::fragment::Term::var("k"),
                            crate::fragment::Term::var("v2"),
                        ],
                    )
                    .with_record("r2"),
                ),
                crate::fragment::Literal::NotEqual(
                    crate::fragment::Term::var("v1"),
                    crate::fragment::Term::var("v2"),
                ),
            ],
        }],
        violations: vec!["fd_violation".to_string()],
    }
}

fn acyclic_hierarchy_program(
    contract_id: &str,
    node_type: crate::domain::ValueType,
) -> crate::fragment::Program {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(node_type, crate::domain::ValueType::Record);
    let var_x = crate::fragment::Term::var("x");
    let var_y = crate::fragment::Term::var("y");
    let var_z = crate::fragment::Term::var("z");
    crate::fragment::Program {
        schema_version: super::CONTRACT_SCHEMA_VERSION,
        inputs: vec![crate::fragment::RelationDecl::new(
            "edge",
            vec![node_type, node_type],
        )],
        derived: vec![
            crate::fragment::RelationDecl::new("reach", vec![node_type, node_type]),
            crate::fragment::RelationDecl::new("cycle_violation", vec![node_type]),
        ],
        rules: vec![
            crate::fragment::Rule {
                id: format!("{contract_id}:base"),
                head: crate::fragment::Atom::new("reach", vec![var_x.clone(), var_y.clone()]),
                body: vec![crate::fragment::Literal::Atom(crate::fragment::Atom::new(
                    "edge",
                    vec![var_x.clone(), var_y.clone()],
                ))],
            },
            crate::fragment::Rule {
                id: format!("{contract_id}:step"),
                head: crate::fragment::Atom::new("reach", vec![var_x.clone(), var_z.clone()]),
                body: vec![
                    crate::fragment::Literal::Atom(crate::fragment::Atom::new(
                        "reach",
                        vec![var_x.clone(), var_y.clone()],
                    )),
                    crate::fragment::Literal::Atom(crate::fragment::Atom::new(
                        "edge",
                        vec![var_y, var_z],
                    )),
                ],
            },
            crate::fragment::Rule {
                id: format!("{contract_id}:cycle"),
                head: crate::fragment::Atom::new("cycle_violation", vec![var_x.clone()]),
                body: vec![crate::fragment::Literal::Atom(crate::fragment::Atom::new(
                    "reach",
                    vec![var_x.clone(), var_x],
                ))],
            },
        ],
        violations: vec!["cycle_violation".to_string()],
    }
}
