#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

const ROW_COUNT: u64 = 4;
const ROW_COUNT_FLOAT: f64 = 4.0;
const NULL_COUNT: u64 = 1;
const SCORE_SUM: f64 = 10.0;
const SCORE_MINIMUM: f64 = 1.0;
const SCORE_MAXIMUM: f64 = 4.0;
const CUSTOM_THRESHOLD: f64 = 5.0;
const MAX_NULL_RATE: f64 = 0.20;

struct FakeTable {
    empty: bool,
    fail_metrics: bool,
}

impl seaglass_validation_core::validation::ValidationTable for FakeTable {
    fn row_count(
        &self,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(if self.empty { 0 } else { ROW_COUNT })
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn has_column(
        &self,
        column_name: &str,
    ) -> Result<bool, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(column_name == "score")
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn null_count(
        &self,
        column_name: &str,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        if column_name == "score" {
            Ok(if self.empty { 0 } else { NULL_COUNT })
        } else {
            Err(
                seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                    "Column {column_name} not found"
                )),
            )
        }
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn aggregate(
        &self,
        column_name: &str,
        aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> Result<
        seaglass_validation_core::advanced::ValidationValue,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        if column_name != "score" {
            return Err(
                seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                    "Column {column_name} not found"
                )),
            );
        }
        match aggregate {
            seaglass_validation_core::validation::ValidationAggregate::Sum => Ok(
                seaglass_validation_core::advanced::ValidationValue::Float(SCORE_SUM),
            ),
            seaglass_validation_core::validation::ValidationAggregate::Mean => {
                Ok(seaglass_validation_core::advanced::ValidationValue::Float(
                    SCORE_SUM / ROW_COUNT_FLOAT,
                ))
            }
            seaglass_validation_core::validation::ValidationAggregate::Min => Ok(
                seaglass_validation_core::advanced::ValidationValue::Float(SCORE_MINIMUM),
            ),
            seaglass_validation_core::validation::ValidationAggregate::Max => Ok(
                seaglass_validation_core::advanced::ValidationValue::Float(SCORE_MAXIMUM),
            ),
        }
    }

    fn statistical_metrics(
        &self,
        _column_name: &str,
    ) -> Result<
        seaglass_validation_core::advanced::StatisticalMetrics,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        if self.fail_metrics {
            return Err(
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "metrics unavailable".to_string(),
                ),
            );
        }
        Ok(seaglass_validation_core::advanced::StatisticalMetrics {
            count: if self.empty { 0 } else { ROW_COUNT },
            null_count: if self.empty { 0 } else { NULL_COUNT },
            unique_count: 0,
            mean: None,
            median: None,
            std_dev: None,
            min: None,
            max: None,
            percentiles: std::collections::HashMap::new(),
            outliers: Vec::new(),
            value_distribution: std::collections::HashMap::new(),
        })
    }

    fn outlier_indices(
        &self,
        _column_name: &str,
        _bounds: &seaglass_validation_core::advanced::StatisticalBounds,
    ) -> Result<Vec<u64>, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(Vec::new())
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn column_profiles(
        &self,
    ) -> Result<
        Vec<seaglass_validation_core::validation::backend::ValidationColumnProfile>,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        Ok(vec![
            seaglass_validation_core::validation::backend::ValidationColumnProfile {
                name: "score".to_string(),
                row_count: if self.empty { 0 } else { ROW_COUNT },
                null_count: if self.empty { 0 } else { NULL_COUNT },
                is_numeric: true,
            },
        ])
    }
}

fn timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::UNIX_EPOCH
}

fn rule(
    rule_type: seaglass_validation_core::advanced::RuleCategory,
) -> seaglass_validation_core::advanced::AdvancedValidationRule {
    seaglass_validation_core::advanced::AdvancedValidationRule {
        id: "rule-1".to_string(),
        name: "Rule".to_string(),
        description: "Test rule".to_string(),
        rule_type,
        severity: seaglass_validation_core::advanced::Severity::Error,
        enabled: true,
        created_at: timestamp(),
        updated_at: timestamp(),
        author: None,
        tags: Vec::new(),
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: Vec::new(),
        applies_to_columns: Vec::new(),
        execution_context: seaglass_validation_core::advanced::ExecutionContext::PostNode,
    }
}

#[test]
fn custom_rule_uses_backend_neutral_table(
) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
    let mut engine = seaglass_validation_core::advanced::AdvancedValidationEngine::new();
    let mut custom_rule = rule(seaglass_validation_core::advanced::RuleCategory::Custom);
    custom_rule.custom_expression = Some(
        seaglass_validation_core::advanced::ValidationExpression::BinaryOp {
            left: Box::new(
                seaglass_validation_core::advanced::ValidationExpression::Function {
                    name: "sum".to_string(),
                    args: vec![
                        seaglass_validation_core::advanced::ValidationExpression::Column(
                            "score".to_string(),
                        ),
                    ],
                },
            ),
            operator: ">".to_string(),
            right: Box::new(
                seaglass_validation_core::advanced::ValidationExpression::Literal(
                    seaglass_validation_core::advanced::ValidationValue::Float(CUSTOM_THRESHOLD),
                ),
            ),
        },
    );
    engine.add_rule(custom_rule)?;

    let table = FakeTable {
        empty: false,
        fail_metrics: false,
    };
    let results = engine.validate_pipeline_at(
        &seaglass_validation_core::validation::PipelineValidationFacts::new(true, "Pipeline"),
        seaglass_validation_core::advanced::ExecutionContext::PostNode,
        None,
        Some(&table),
        timestamp(),
    );

    assert_eq!(results.len(), 1);
    assert!(results[0].passed);
    Ok(())
}

#[test]
fn data_quality_rule_rejects_empty_table_facts(
) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
    let mut engine = seaglass_validation_core::advanced::AdvancedValidationEngine::new();
    let mut data_rule = rule(seaglass_validation_core::advanced::RuleCategory::DataQuality);
    data_rule.data_quality_rule = Some(data_quality_rule());
    engine.add_rule(data_rule)?;

    let table = FakeTable {
        empty: true,
        fail_metrics: false,
    };
    let results = engine.validate_pipeline_at(
        &seaglass_validation_core::validation::PipelineValidationFacts::new(true, "Pipeline"),
        seaglass_validation_core::advanced::ExecutionContext::PostNode,
        None,
        Some(&table),
        timestamp(),
    );

    assert_eq!(results.len(), 1);
    assert!(!results[0].passed);
    let details = format!("{:?}", results[0].details);
    assert!(details.contains("contains no rows"));
    Ok(())
}

#[test]
fn data_quality_rule_preserves_adapter_error_category(
) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
    let mut engine = seaglass_validation_core::advanced::AdvancedValidationEngine::new();
    let mut data_rule = rule(seaglass_validation_core::advanced::RuleCategory::DataQuality);
    data_rule.data_quality_rule = Some(data_quality_rule());
    engine.add_rule(data_rule)?;

    let table = FakeTable {
        empty: false,
        fail_metrics: true,
    };
    let results = engine.validate_pipeline_at(
        &seaglass_validation_core::validation::PipelineValidationFacts::new(true, "Pipeline"),
        seaglass_validation_core::advanced::ExecutionContext::PostNode,
        None,
        Some(&table),
        timestamp(),
    );

    assert_eq!(results.len(), 1);
    assert!(!results[0].passed);
    assert!(format!("{:?}", results[0].details).contains("metrics unavailable"));
    Ok(())
}

fn data_quality_rule() -> seaglass_validation_core::advanced::DataQualityRule {
    seaglass_validation_core::advanced::DataQualityRule {
        column: "score".to_string(),
        min_completeness: None,
        max_null_rate: Some(MAX_NULL_RATE),
        min_unique_rate: None,
        max_outlier_rate: None,
        value_range: None,
        allowed_values: None,
        pattern: None,
        statistical_bounds: None,
    }
}
