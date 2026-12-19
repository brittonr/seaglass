#[test]
fn foreign_key_contract_detects_orphans_with_witness_and_receipt() {
    let children = vec![
        crate::Value::text("D1"),
        crate::Value::text("D_ORPHAN"),
        crate::Value::Null,
    ];
    let parents = vec![crate::Value::text("D1"), crate::Value::text("D2")];
    let receipt = super::evaluate_foreign_key_contract(
        "fk_dept",
        "workers",
        &children,
        &parents,
        crate::Limits::standard(),
    )
    .expect("fk contract");
    assert!(!receipt.passed);
    assert_eq!(receipt.violation_count, 1);
    assert_eq!(receipt.receipt_digest_b3.len(), 64);
    assert_eq!(receipt.report.violations.len(), 1);
}

#[test]
fn uniqueness_contract_evaluates_via_positive_datalog_self_join() {
    let clean = super::evaluate_uniqueness_contract(
        "uniq_ok",
        "users",
        crate::ValueType::Text,
        &[crate::Value::text("U1"), crate::Value::text("U2")],
        crate::Limits::standard(),
    )
    .expect("clean uniqueness");
    assert!(clean.passed);
    assert_eq!(clean.violation_count, 0);

    let dup = super::evaluate_uniqueness_contract(
        "uniq_dup",
        "users",
        crate::ValueType::Text,
        &[
            crate::Value::text("U1"),
            crate::Value::text("U2"),
            crate::Value::text("U1"),
        ],
        crate::Limits::standard(),
    )
    .expect("dup uniqueness");
    assert!(!dup.passed);
    assert_ne!(dup.violation_count, 0);
}

#[test]
fn functional_dependency_and_acyclic_hierarchy_contracts_produce_derivations() {
    let fd = super::evaluate_functional_dependency_contract(
        "fd_dept_cc",
        "workers",
        super::FunctionalDependencyTypes {
            determinant: crate::ValueType::Text,
            dependent: crate::ValueType::Text,
        },
        &[
            (crate::Value::text("D1"), crate::Value::text("CC1")),
            (crate::Value::text("D1"), crate::Value::text("CC2")),
        ],
        crate::Limits::standard(),
    )
    .expect("fd contract");
    assert!(!fd.passed);
    assert_ne!(fd.violation_count, 0);

    let cycle = super::evaluate_acyclic_hierarchy_contract(
        "acyclic_org",
        "org",
        crate::ValueType::Int,
        &[
            (crate::Value::Int(1), crate::Value::Int(2)),
            (crate::Value::Int(2), crate::Value::Int(3)),
            (crate::Value::Int(3), crate::Value::Int(1)),
        ],
        crate::Limits::standard(),
    )
    .expect("acyclic contract");
    assert!(!cycle.passed);
    assert_eq!(cycle.violation_count, 3);
}
