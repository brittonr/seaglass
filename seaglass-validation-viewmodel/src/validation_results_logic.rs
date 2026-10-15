//! Pure grouping logic for validation results panel.
//!
//! Functional core: groups validation errors by originating rule.

use seaglass_types::pipeline::ValidationErrorRecord;

/// A single row-level error formatted for display.
#[derive(Debug, Clone, PartialEq)]
pub struct FormattedRowError {
    pub row_label: String,
    pub column: String,
    pub condition: String,
}

/// A single aggregate-level error formatted for display.
#[derive(Debug, Clone, PartialEq)]
pub struct FormattedAggregateError {
    pub condition: String,
    pub group_label: String,
    pub affected_count: u32,
}

/// A group of errors from the same validation rule.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationResultGroup {
    pub rule_name: String,
    pub error_count: u32,
    pub row_errors: Vec<FormattedRowError>,
    pub aggregate_errors: Vec<FormattedAggregateError>,
    /// Indices into the original error list (for highlight click-through)
    pub original_indices: Vec<usize>,
}

/// All validation errors grouped by rule.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedValidationResults {
    pub total_error_count: u32,
    pub groups: Vec<ValidationResultGroup>,
}

/// Group validation errors by the rule that produced them.
///
/// Uses `node_name()` on each error as the rule identifier.
/// Errors whose `node_name` is empty go into an "Unattributed" group.
pub fn group_validation_results(errors: &[ValidationErrorRecord]) -> GroupedValidationResults {
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, ValidationResultGroup> = BTreeMap::new();

    for (idx, error) in errors.iter().enumerate() {
        let rule_name = {
            let name = error.node_name();
            if name.is_empty() {
                "Unattributed"
            } else {
                name
            }
        };

        let group = groups
            .entry(rule_name.to_string())
            .or_insert_with(|| ValidationResultGroup {
                rule_name: rule_name.to_string(),
                error_count: 0,
                row_errors: Vec::new(),
                aggregate_errors: Vec::new(),
                original_indices: Vec::new(),
            });

        group.error_count += 1;
        group.original_indices.push(idx);

        match error {
            ValidationErrorRecord::RowLevel {
                row,
                column,
                condition,
                ..
            } => {
                let row_label = row
                    .map(|r| format!("R{}", r + 1))
                    .unwrap_or_else(|| "R?".to_string());
                group.row_errors.push(FormattedRowError {
                    row_label,
                    column: column.clone(),
                    condition: condition.clone(),
                });
            }
            ValidationErrorRecord::AggregateLevel {
                group_by_values,
                affected_original_rows,
                condition,
                ..
            } => {
                let group_label = if group_by_values.is_empty() {
                    "All rows".to_string()
                } else {
                    group_by_values
                        .iter()
                        .map(|(k, v)| format!("{k}:{v}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                group.aggregate_errors.push(FormattedAggregateError {
                    condition: condition.clone(),
                    group_label,
                    affected_count: affected_original_rows.len() as u32,
                });
            }
        }
    }

    let groups_vec: Vec<ValidationResultGroup> = groups.into_values().collect();
    let total = groups_vec.iter().map(|g| g.error_count).sum();

    GroupedValidationResults {
        total_error_count: total,
        groups: groups_vec,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn row_error(rule: &str, col: &str, row: usize, cond: &str) -> ValidationErrorRecord {
        ValidationErrorRecord::RowLevel {
            node_id: "n1".into(),
            node_name: rule.into(),
            column: col.into(),
            row: Some(row),
            original_row: Some(row),
            value: None,
            condition: cond.into(),
            message: "fail".into(),
            color: None,
            tags: vec![],
        }
    }

    fn agg_error(rule: &str, cond: &str, rows: Vec<usize>) -> ValidationErrorRecord {
        ValidationErrorRecord::AggregateLevel {
            node_id: "n1".into(),
            node_name: rule.into(),
            group_by_values: HashMap::from([("dept".into(), "Sales".into())]),
            affected_rows: rows.clone(),
            affected_original_rows: rows,
            aggregate_values: HashMap::new(),
            condition: cond.into(),
            message: "fail".into(),
            color: None,
            tags: vec![],
        }
    }

    #[test]
    fn empty_errors() {
        let result = group_validation_results(&[]);
        assert_eq!(result.total_error_count, 0);
        assert!(result.groups.is_empty());
    }

    #[test]
    fn single_rule_row_errors() {
        let errors = vec![
            row_error("Age Check", "age", 10, "age >= 0"),
            row_error("Age Check", "age", 20, "age >= 0"),
        ];
        let result = group_validation_results(&errors);
        assert_eq!(result.total_error_count, 2);
        assert_eq!(result.groups.len(), 1);
        assert_eq!(result.groups[0].rule_name, "Age Check");
        assert_eq!(result.groups[0].row_errors.len(), 2);
        assert_eq!(result.groups[0].row_errors[0].row_label, "R11");
    }

    #[test]
    fn multi_rule_mixed_errors() {
        let errors = vec![
            row_error("Age Check", "age", 5, "age >= 0"),
            agg_error("Dept Size", "COUNT(*) >= 5", vec![0, 1, 2]),
            row_error("Age Check", "age", 8, "age >= 0"),
            agg_error("Salary Check", "AVG(salary) > 50000", vec![3, 4]),
        ];
        let result = group_validation_results(&errors);
        assert_eq!(result.total_error_count, 4);
        assert_eq!(result.groups.len(), 3);

        let age_group = result
            .groups
            .iter()
            .find(|g| g.rule_name == "Age Check")
            .unwrap();
        assert_eq!(age_group.error_count, 2);
        assert_eq!(age_group.row_errors.len(), 2);

        let dept_group = result
            .groups
            .iter()
            .find(|g| g.rule_name == "Dept Size")
            .unwrap();
        assert_eq!(dept_group.error_count, 1);
        assert_eq!(dept_group.aggregate_errors.len(), 1);
        assert_eq!(dept_group.aggregate_errors[0].affected_count, 3);
    }

    #[test]
    fn unattributed_errors() {
        let errors = vec![row_error("", "x", 0, "x > 0")];
        let result = group_validation_results(&errors);
        assert_eq!(result.groups[0].rule_name, "Unattributed");
    }

    #[test]
    fn original_indices_preserved() {
        let errors = vec![
            row_error("A", "x", 0, "x > 0"),
            row_error("B", "y", 1, "y > 0"),
            row_error("A", "x", 2, "x > 0"),
        ];
        let result = group_validation_results(&errors);
        let a_group = result.groups.iter().find(|g| g.rule_name == "A").unwrap();
        assert_eq!(a_group.original_indices, vec![0, 2]);
    }
}
