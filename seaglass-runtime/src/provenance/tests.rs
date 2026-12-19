fn build_table(columns: Vec<(&str, Vec<crate::RuntimeValue>)>) -> crate::RuntimeTable {
    let runtime_cols = columns
        .into_iter()
        .map(|(name, values)| crate::RuntimeColumn::new(name, values).expect("column"))
        .collect();
    crate::RuntimeTable::new(runtime_cols).expect("table")
}

#[test]
fn lineage_graph_unifies_native_transforms_sql_and_abi_provenance_safely() {
    let mut graph = super::LineageGraph::new();
    let rename = crate::TransformationSpec {
        type_name: "RenameColumn".to_string(),
        column: "raw_amt".to_string(),
        params: Some(std::collections::BTreeMap::from([(
            "new_name".to_string(),
            "gross_amt".to_string(),
        )])),
        enabled: true,
        ..crate::TransformationSpec::default()
    };
    let sql_calc = crate::TransformationSpec {
        type_name: "SqlExpression".to_string(),
        column: "gross_amt".to_string(),
        output_mode: crate::OutputMode::CustomColumn("net_amt".to_string()),
        params: Some(std::collections::BTreeMap::from([(
            "expression".to_string(),
            "gross_amt - tax_amt".to_string(),
        )])),
        enabled: true,
        ..crate::TransformationSpec::default()
    };
    let disabled = crate::TransformationSpec {
        type_name: "CopyColumn".to_string(),
        column: "ignored".to_string(),
        enabled: false,
        ..crate::TransformationSpec::default()
    };
    graph.ingest_transformation_specs("native_stage", &[rename, sql_calc, disabled]);

    let abi_edge =
        seaglass_registry_model::AbiProvenanceEdge::new("net_amt", "final_payout", "port_fx")
            .with_rule_id("FX-1");
    graph.ingest_abi_provenance_edges("port_stage", &[abi_edge]);

    let origins = graph.trace_column_origins("final_payout");
    assert_eq!(origins.len(), 4);
    assert!(origins.iter().any(|e| e.source_column == "raw_amt"));
    assert!(origins.iter().any(|e| e.source_column == "tax_amt"));
    assert!(origins
        .iter()
        .any(|e| e.stage_id == "port_stage" && e.rule_id.as_deref() == Some("FX-1")));

    let impacted = graph.impacted_columns("raw_amt");
    assert_eq!(
        impacted,
        vec![
            "final_payout".to_string(),
            "gross_amt".to_string(),
            "net_amt".to_string(),
        ]
    );
}

#[test]
fn lineage_graph_handles_cycles_without_infinite_loops() {
    let mut graph = super::LineageGraph::new();
    graph.add_edge(super::LineageEdge {
        stage_id: "s1".to_string(),
        source_column: "a".to_string(),
        target_column: "b".to_string(),
        operation: "op1".to_string(),
        rule_id: None,
    });
    graph.add_edge(super::LineageEdge {
        stage_id: "s2".to_string(),
        source_column: "b".to_string(),
        target_column: "a".to_string(),
        operation: "op2".to_string(),
        rule_id: None,
    });

    let origins = graph.trace_column_origins("a");
    assert_eq!(origins.len(), 2);
    let impacted = graph.impacted_columns("a");
    assert_eq!(impacted, vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn referential_contracts_detect_all_families_without_pii_leaks() {
    let parents = build_table(vec![("dept_id", vec!["D1".into(), "D2".into()])]);
    let workers = build_table(vec![
        (
            "emp_id",
            vec!["E1".into(), "E1".into(), "E3".into(), "E4".into()],
        ),
        (
            "dept_id",
            vec!["D1".into(), "D99_SECRET".into(), "D2".into(), "D2".into()],
        ),
        (
            "email",
            vec![
                "a@example.test".into(),
                crate::RuntimeValue::Null,
                "c@example.test".into(),
                "d@example.test".into(),
            ],
        ),
        (
            "cost_center",
            vec!["CC1".into(), "CC2".into(), "CC3".into(), "CC4".into()],
        ),
        (
            "manager_id",
            vec!["E3".into(), "E3".into(), "E4".into(), "E3".into()],
        ),
    ]);

    let mut tables = std::collections::BTreeMap::new();
    tables.insert("departments".to_string(), parents);
    tables.insert("workers".to_string(), workers);

    let rules = vec![
        super::ReferentialContractRule::ForeignKey {
            contract_id: "fk_dept".to_string(),
            child_table: "workers".to_string(),
            child_column: "dept_id".to_string(),
            parent_table: "departments".to_string(),
            parent_column: "dept_id".to_string(),
        },
        super::ReferentialContractRule::Unique {
            contract_id: "uniq_emp".to_string(),
            table: "workers".to_string(),
            columns: vec!["emp_id".to_string()],
        },
        super::ReferentialContractRule::NotNull {
            contract_id: "nn_email".to_string(),
            table: "workers".to_string(),
            column: "email".to_string(),
        },
        super::ReferentialContractRule::FunctionalDependency {
            contract_id: "fd_dept_cc".to_string(),
            table: "workers".to_string(),
            determinant_columns: vec!["dept_id".to_string()],
            dependent_column: "cost_center".to_string(),
        },
        super::ReferentialContractRule::AcyclicHierarchy {
            contract_id: "acyclic_mgr".to_string(),
            table: "workers".to_string(),
            child_column: "emp_id".to_string(),
            parent_column: "manager_id".to_string(),
        },
    ];

    let result = super::evaluate_referential_contracts(&tables, &rules);
    assert!(!result.passed);
    assert_eq!(result.evaluated_rule_count, 5);
    assert_eq!(result.violation_count, 5);
    assert_eq!(result.violations.len(), 5);
    assert_eq!(result.receipt_digest_b3.len(), 64);

    let json = result.to_canonical_json();
    assert!(!json.contains("D99_SECRET"));
    assert!(!json.contains("a@example.test"));
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(
        parsed["schema_version"],
        serde_json::json!(super::CONTRACT_REPORT_SCHEMA_VERSION)
    );
}

#[test]
fn referential_contracts_fail_closed_on_missing_table() {
    let tables = std::collections::BTreeMap::new();
    let rules = vec![super::ReferentialContractRule::NotNull {
        contract_id: "nn_missing".to_string(),
        table: "ghost".to_string(),
        column: "id".to_string(),
    }];
    let result = super::evaluate_referential_contracts(&tables, &rules);
    assert!(!result.passed);
    assert_eq!(result.violation_count, 1);
    assert_eq!(result.violations[0].table, "ghost");
}
