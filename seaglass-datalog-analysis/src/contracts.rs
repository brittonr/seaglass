//! Pure-core Datalog contract evaluators with real derivation witnesses and BLAKE3 receipts.
//!
//! Compiles structural and referential contracts (`foreign_key`, `unique`,
//! `functional_dependency`, `acyclic_hierarchy`) into bounded positive Datalog programs
//! evaluated by [`crate::analyze`], preserving minimal derivation witnesses and fail-closed
//! snapshot admission.

mod rules;

pub use rules::{
    evaluate_acyclic_hierarchy_contract, evaluate_functional_dependency_contract,
    FunctionalDependencyTypes,
};

pub(super) const CONTRACT_SCHEMA_VERSION: u32 = 1;
const RECEIPT_SCHEMA_VERSION: &str = "seaglass.datalog-contracts.v1";
const RECEIPT_DOMAIN: &str = "seaglass.datalog-contracts.receipt.v1\n";
const BLAKE3_HEX_LEN: usize = 64;

/// Canonical receipt wrapping a [`crate::AnalysisReport`] with a BLAKE3 verification digest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ContractVerificationReceipt {
    pub schema_version: String,
    pub contract_id: String,
    pub family: String,
    pub passed: bool,
    pub violation_count: u64,
    pub report: crate::findings::AnalysisReport,
    pub receipt_digest_b3: String,
}

/// Evaluate a complete-snapshot foreign-key contract by materializing orphan references into a
/// positive Datalog witness relation and running [`crate::analyze`].
pub fn evaluate_foreign_key_contract(
    contract_id: &str,
    child_node: &str,
    child_keys: &[crate::domain::Value],
    parent_keys: &[crate::domain::Value],
    limits: crate::budget::Limits,
) -> Result<ContractVerificationReceipt, crate::errors::ShapeError> {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(child_node, "");
    let mut parent_set = std::collections::BTreeSet::new();
    for key in parent_keys {
        if key.is_matchable() {
            parent_set.insert(key.clone());
        }
    }
    let mut orphan_rows = Vec::new();
    for (row_idx, key) in child_keys.iter().enumerate() {
        if key.is_matchable() && !parent_set.contains(key) {
            let row_i64 = i64::try_from(row_idx).unwrap_or(i64::MAX);
            orphan_rows.push(crate::snapshot::Row {
                values: vec![crate::domain::Value::Int(row_i64)],
                original_row: Some(u64::try_from(row_idx).unwrap_or(u64::MAX)),
            });
        }
    }
    let relation = crate::snapshot::Relation::new(
        vec![crate::domain::ValueType::Int],
        CONTRACT_SCHEMA_VERSION,
        orphan_rows,
    )?;
    let program = crate::fragment::Program {
        schema_version: CONTRACT_SCHEMA_VERSION,
        inputs: vec![crate::fragment::RelationDecl::new(
            "missing_ref",
            vec![crate::domain::ValueType::Int],
        )],
        derived: vec![crate::fragment::RelationDecl::new(
            "fk_violation",
            vec![
                crate::domain::ValueType::Int,
                crate::domain::ValueType::Record,
            ],
        )],
        rules: vec![crate::fragment::Rule {
            id: contract_id.to_string(),
            head: crate::fragment::Atom::new(
                "fk_violation",
                vec![
                    crate::fragment::Term::var("row_pos"),
                    crate::fragment::Term::var("rec"),
                ],
            ),
            body: vec![crate::fragment::Literal::Atom(
                crate::fragment::Atom::new(
                    "missing_ref",
                    vec![crate::fragment::Term::var("row_pos")],
                )
                .with_record("rec"),
            )],
        }],
        violations: vec!["fk_violation".to_string()],
    };
    let slots = vec![crate::snapshot::InputSlot::complete(
        crate::snapshot::SlotTarget {
            relation: "missing_ref",
            node_id: child_node,
        },
        relation,
    )];
    Ok(run_and_seal(
        contract_id,
        "foreign_key",
        &program,
        &slots,
        limits,
    ))
}

/// Evaluate a uniqueness contract directly in positive Datalog via a self-join on distinct records.
pub fn evaluate_uniqueness_contract(
    contract_id: &str,
    node_id: &str,
    key_type: crate::domain::ValueType,
    keys: &[crate::domain::Value],
    limits: crate::budget::Limits,
) -> Result<ContractVerificationReceipt, crate::errors::ShapeError> {
    debug_assert_ne!(contract_id, "");
    debug_assert_ne!(node_id, "");
    let rows = keys
        .iter()
        .enumerate()
        .map(|(row_idx, value)| crate::snapshot::Row {
            values: vec![value.clone()],
            original_row: Some(u64::try_from(row_idx).unwrap_or(u64::MAX)),
        })
        .collect();
    let relation = crate::snapshot::Relation::new(vec![key_type], CONTRACT_SCHEMA_VERSION, rows)?;
    let program = crate::fragment::Program {
        schema_version: CONTRACT_SCHEMA_VERSION,
        inputs: vec![crate::fragment::RelationDecl::new(
            "key_row",
            vec![key_type],
        )],
        derived: vec![crate::fragment::RelationDecl::new(
            "dup_violation",
            vec![
                key_type,
                crate::domain::ValueType::Record,
                crate::domain::ValueType::Record,
            ],
        )],
        rules: vec![crate::fragment::Rule {
            id: contract_id.to_string(),
            head: crate::fragment::Atom::new(
                "dup_violation",
                vec![
                    crate::fragment::Term::var("k"),
                    crate::fragment::Term::var("r1"),
                    crate::fragment::Term::var("r2"),
                ],
            ),
            body: vec![
                crate::fragment::Literal::Atom(
                    crate::fragment::Atom::new("key_row", vec![crate::fragment::Term::var("k")])
                        .with_record("r1"),
                ),
                crate::fragment::Literal::Atom(
                    crate::fragment::Atom::new("key_row", vec![crate::fragment::Term::var("k")])
                        .with_record("r2"),
                ),
                crate::fragment::Literal::NotEqual(
                    crate::fragment::Term::var("r1"),
                    crate::fragment::Term::var("r2"),
                ),
            ],
        }],
        violations: vec!["dup_violation".to_string()],
    };
    let slots = vec![crate::snapshot::InputSlot::complete(
        crate::snapshot::SlotTarget {
            relation: "key_row",
            node_id,
        },
        relation,
    )];
    Ok(run_and_seal(
        contract_id,
        "unique",
        &program,
        &slots,
        limits,
    ))
}

pub(super) fn run_and_seal(
    contract_id: &str,
    family: &str,
    program: &crate::fragment::Program,
    slots: &[crate::snapshot::InputSlot],
    limits: crate::budget::Limits,
) -> ContractVerificationReceipt {
    let revisions = crate::run::Revisions {
        pipeline: "contract-eval".to_string(),
        rules: contract_id.to_string(),
    };
    let report = crate::run::analyze(crate::run::Request {
        program,
        revisions: &revisions,
        inputs: slots,
        limits,
        disclosure: crate::findings::Disclosure::Withheld,
    });
    let passed = report.outcome.is_pass();
    let violation_count = report.violation_count;
    let receipt_digest_b3 =
        seal_contract_digest(contract_id, family, passed, violation_count, &report);
    debug_assert_eq!(receipt_digest_b3.len(), BLAKE3_HEX_LEN);
    debug_assert_eq!(passed, report.outcome.is_pass());
    ContractVerificationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.to_string(),
        contract_id: contract_id.to_string(),
        family: family.to_string(),
        passed,
        violation_count,
        report,
        receipt_digest_b3,
    }
}

fn seal_contract_digest(
    contract_id: &str,
    family: &str,
    passed: bool,
    violation_count: u64,
    report: &crate::findings::AnalysisReport,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(RECEIPT_DOMAIN.as_bytes());
    hasher.update(RECEIPT_SCHEMA_VERSION.as_bytes());
    hasher.update(b"\n");
    hasher.update(contract_id.as_bytes());
    hasher.update(b"\n");
    hasher.update(family.as_bytes());
    hasher.update(b"\n");
    hasher.update(if passed { b"1\n" } else { b"0\n" });
    hasher.update(&violation_count.to_le_bytes());
    hasher.update(report.binding.program_digest.as_bytes());
    for input in &report.binding.inputs {
        hasher.update(b"\n");
        hasher.update(input.relation.as_bytes());
        hasher.update(b":");
        if let Some(digest) = &input.fact_digest {
            hasher.update(digest.as_bytes());
        }
    }
    hasher.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests;
