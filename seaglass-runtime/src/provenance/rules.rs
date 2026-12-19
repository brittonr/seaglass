//! Multi-table Datalog-aligned referential and structural contract verification API.

/// Canonical schema version stamped on every Datalog contract check receipt.
pub const CONTRACT_REPORT_SCHEMA_VERSION: &str = "seaglass.datalog-contracts.v1";

const BLAKE3_HEX_LEN: usize = 64;

/// Declarative cross-table or intra-table invariant verified deterministically over snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferentialContractRule {
    /// Every non-null `child_table.child_column` must exist in `parent_table.parent_column`.
    ForeignKey {
        contract_id: String,
        child_table: String,
        child_column: String,
        parent_table: String,
        parent_column: String,
    },
    /// Every non-null tuple across `columns` in `table` must be unique.
    Unique {
        contract_id: String,
        table: String,
        columns: Vec<String>,
    },
    /// Every cell in `table.column` must be non-null and non-blank.
    NotNull {
        contract_id: String,
        table: String,
        column: String,
    },
    /// Equal non-null `determinant_columns` tuples in `table` must imply equal `dependent_column`.
    FunctionalDependency {
        contract_id: String,
        table: String,
        determinant_columns: Vec<String>,
        dependent_column: String,
    },
    /// Directed `(child_column -> parent_column)` edges in `table` must be acyclic.
    AcyclicHierarchy {
        contract_id: String,
        table: String,
        child_column: String,
        parent_column: String,
    },
}

/// Redacted, cell-pinnable violation witness emitted by contract verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractViolation {
    pub contract_id: String,
    pub rule_kind: String,
    pub table: String,
    pub row_index: Option<u64>,
    pub column: Option<String>,
    pub message: String,
    pub witness_digest_b3: String,
}

/// Deterministic multi-table contract verification report sealed with a BLAKE3 receipt digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatalogContractCheckResult {
    pub schema_version: String,
    pub passed: bool,
    pub evaluated_rule_count: u32,
    pub violation_count: u64,
    pub violations: Vec<ContractViolation>,
    pub receipt_digest_b3: String,
}

impl DatalogContractCheckResult {
    /// Encode this contract check result as canonical sorted-key JSON.
    pub fn to_canonical_json(&self) -> String {
        super::evaljson::encode_contract_result_json(self, true)
    }
}

/// Evaluate all supplied referential, uniqueness, non-null, functional-dependency, and acyclicity
/// contracts deterministically across `tables` and seal a canonical BLAKE3 receipt.
pub fn evaluate_referential_contracts(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    rules: &[ReferentialContractRule],
) -> DatalogContractCheckResult {
    let mut sink = super::evalbase::ViolationSink::new();
    let mut evaluated_rule_count = 0_u32;
    for rule in rules {
        evaluated_rule_count = evaluated_rule_count.saturating_add(1);
        evaluate_single_rule(tables, rule, &mut sink);
    }

    let mut result = DatalogContractCheckResult {
        schema_version: CONTRACT_REPORT_SCHEMA_VERSION.to_string(),
        passed: sink.total_count == 0,
        evaluated_rule_count,
        violation_count: sink.total_count,
        violations: sink.items,
        receipt_digest_b3: String::new(),
    };
    result.receipt_digest_b3 = super::evaljson::compute_contract_receipt_digest(&result);
    debug_assert_eq!(result.passed, result.violation_count == 0);
    debug_assert_eq!(result.receipt_digest_b3.len(), BLAKE3_HEX_LEN);
    result
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::missing_const_fn,
        reason = "every ReferentialContractRule variant dispatches to its runtime evaluator"
    )
)]
fn evaluate_single_rule(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    rule: &ReferentialContractRule,
    sink: &mut super::evalbase::ViolationSink,
) {
    match rule {
        ReferentialContractRule::ForeignKey { .. } | ReferentialContractRule::NotNull { .. } => {
            evaluate_base_rule(tables, rule, sink);
        }
        ReferentialContractRule::Unique { .. }
        | ReferentialContractRule::FunctionalDependency { .. }
        | ReferentialContractRule::AcyclicHierarchy { .. } => {
            evaluate_structural_rule(tables, rule, sink);
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "dispatches to runtime table evaluators that allocate violation witnesses"
    )
)]
fn evaluate_base_rule(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    rule: &ReferentialContractRule,
    sink: &mut super::evalbase::ViolationSink,
) {
    match rule {
        ReferentialContractRule::ForeignKey {
            contract_id,
            child_table,
            child_column,
            parent_table,
            parent_column,
        } => {
            let spec = super::evalbase::ForeignKeySpec {
                contract_id,
                child_table,
                child_column,
                parent_table,
                parent_column,
            };
            super::evalbase::eval_foreign_key(tables, &spec, sink);
        }
        ReferentialContractRule::NotNull {
            contract_id,
            table,
            column,
        } => {
            let spec = super::evalbase::NotNullSpec {
                contract_id,
                table_name: table,
                column_name: column,
            };
            super::evalbase::eval_not_null(tables, &spec, sink);
        }
        ReferentialContractRule::Unique { .. }
        | ReferentialContractRule::FunctionalDependency { .. }
        | ReferentialContractRule::AcyclicHierarchy { .. } => {}
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "dispatches to runtime table evaluators that allocate violation witnesses"
    )
)]
fn evaluate_structural_rule(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    rule: &ReferentialContractRule,
    sink: &mut super::evalbase::ViolationSink,
) {
    match rule {
        ReferentialContractRule::Unique {
            contract_id,
            table,
            columns,
        } => {
            let spec = super::evalextra::UniqueSpec {
                contract_id,
                table_name: table,
                columns,
            };
            super::evalextra::eval_unique(tables, &spec, sink);
        }
        ReferentialContractRule::FunctionalDependency {
            contract_id,
            table,
            determinant_columns,
            dependent_column,
        } => {
            let spec = super::evalextra::FunctionalDependencySpec {
                contract_id,
                table_name: table,
                determinant_columns,
                dependent_column,
            };
            super::evalextra::eval_functional_dependency(tables, &spec, sink);
        }
        ReferentialContractRule::AcyclicHierarchy {
            contract_id,
            table,
            child_column,
            parent_column,
        } => {
            let spec = super::evalcycle::AcyclicHierarchySpec {
                contract_id,
                table_name: table,
                child_column,
                parent_column,
            };
            super::evalcycle::eval_acyclic_hierarchy(tables, &spec, sink);
        }
        ReferentialContractRule::ForeignKey { .. } | ReferentialContractRule::NotNull { .. } => {}
    }
}
