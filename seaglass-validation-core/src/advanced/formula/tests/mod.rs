//! Expression evaluator tests.

const SCORE_ROW_COUNT: u64 = 4;
const SCORE_ROW_COUNT_I64: i64 = 4;
const SCORE_NULL_COUNT: u64 = 1;
const COMPLETE_NULL_COUNT: u64 = 0;
const SCORE_SUM: f64 = 10.0;
const SCORE_MEAN: f64 = 2.5;
const SCORE_MIN: f64 = 1.0;
const SCORE_MAX: f64 = 4.0;
const SCORE_THRESHOLD: f64 = 9.0;
const EXPECTED_NULL_RATE: f64 = 0.25;
const IMPOSSIBLE_NULL_COUNT: u64 = SCORE_ROW_COUNT.saturating_add(1);

#[derive(Clone)]
struct FakeColumnFacts {
    null_count: u64,
    sum: Option<crate::definitions::ValidationValue>,
    mean: Option<crate::definitions::ValidationValue>,
    min: Option<crate::definitions::ValidationValue>,
    max: Option<crate::definitions::ValidationValue>,
}

impl FakeColumnFacts {
    fn numeric_score() -> Self {
        Self {
            null_count: SCORE_NULL_COUNT,
            sum: Some(crate::definitions::ValidationValue::Float(SCORE_SUM)),
            mean: Some(crate::definitions::ValidationValue::Float(SCORE_MEAN)),
            min: Some(crate::definitions::ValidationValue::Float(SCORE_MIN)),
            max: Some(crate::definitions::ValidationValue::Float(SCORE_MAX)),
        }
    }

    fn complete_numeric_score() -> Self {
        Self {
            null_count: COMPLETE_NULL_COUNT,
            ..Self::numeric_score()
        }
    }

    fn unsupported_label() -> Self {
        Self {
            null_count: COMPLETE_NULL_COUNT,
            sum: None,
            mean: None,
            min: None,
            max: None,
        }
    }

    fn impossible_null_count_score() -> Self {
        Self {
            null_count: IMPOSSIBLE_NULL_COUNT,
            ..Self::numeric_score()
        }
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "the fixture must define a value for every validation aggregate variant"
        )
    )]
    fn aggregate_value(
        &self,
        aggregate: crate::tabularfacts::ValidationAggregate,
    ) -> Option<crate::definitions::ValidationValue> {
        match aggregate {
            crate::tabularfacts::ValidationAggregate::Sum => self.sum.clone(),
            crate::tabularfacts::ValidationAggregate::Mean => self.mean.clone(),
            crate::tabularfacts::ValidationAggregate::Max => self.max.clone(),
            crate::tabularfacts::ValidationAggregate::Min => self.min.clone(),
        }
    }
}

struct FakeValidationTable {
    rows: u64,
    columns: std::collections::HashMap<String, FakeColumnFacts>,
    has_column_error: Option<String>,
    aggregate_error: Option<String>,
    null_count_error: Option<String>,
}

impl FakeValidationTable {
    fn with_score_columns() -> Self {
        let mut columns = std::collections::HashMap::new();
        columns.insert("score".to_string(), FakeColumnFacts::numeric_score());
        columns.insert(
            "complete".to_string(),
            FakeColumnFacts::complete_numeric_score(),
        );
        columns.insert("label".to_string(), FakeColumnFacts::unsupported_label());
        Self {
            rows: SCORE_ROW_COUNT,
            columns,
            has_column_error: None,
            aggregate_error: None,
            null_count_error: None,
        }
    }

    fn with_has_column_error(message: &str) -> Self {
        let mut table = Self::with_score_columns();
        table.has_column_error = Some(message.to_string());
        table
    }

    fn with_aggregate_error(message: &str) -> Self {
        let mut table = Self::with_score_columns();
        table.aggregate_error = Some(message.to_string());
        table
    }

    fn with_null_count_error(message: &str) -> Self {
        let mut table = Self::with_score_columns();
        table.null_count_error = Some(message.to_string());
        table
    }

    fn with_impossible_null_count() -> Self {
        let mut table = Self::with_score_columns();
        table.columns.insert(
            "score".to_string(),
            FakeColumnFacts::impossible_null_count_score(),
        );
        table
    }
}

impl crate::tabularfacts::ValidationTable for FakeValidationTable {
    fn row_count(&self) -> Result<u64, crate::definitions::AdvancedValidationError> {
        Ok(self.rows)
    }

    fn has_column(
        &self,
        column_name: &str,
    ) -> Result<bool, crate::definitions::AdvancedValidationError> {
        if let Some(error) = &self.has_column_error {
            return Err(crate::definitions::AdvancedValidationError::DataAccess(
                error.clone(),
            ));
        }
        Ok(self.columns.contains_key(column_name))
    }

    fn null_count(
        &self,
        column_name: &str,
    ) -> Result<u64, crate::definitions::AdvancedValidationError> {
        if let Some(error) = &self.null_count_error {
            return Err(crate::definitions::AdvancedValidationError::DataAccess(
                error.clone(),
            ));
        }
        let column = self.columns.get(column_name).ok_or_else(|| {
            crate::definitions::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            ))
        })?;
        Ok(column.null_count)
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "the fixture must name every validation aggregate in failure diagnostics"
        )
    )]
    fn aggregate(
        &self,
        column_name: &str,
        aggregate: crate::tabularfacts::ValidationAggregate,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        if let Some(error) = &self.aggregate_error {
            return Err(crate::definitions::AdvancedValidationError::RuleExecution(
                error.clone(),
            ));
        }
        let column = self.columns.get(column_name).ok_or_else(|| {
            crate::definitions::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            ))
        })?;
        column.aggregate_value(aggregate).ok_or_else(|| {
            crate::definitions::AdvancedValidationError::RuleExecution(format!(
                "Unsupported data type for {}",
                match aggregate {
                    crate::tabularfacts::ValidationAggregate::Sum => "sum",
                    crate::tabularfacts::ValidationAggregate::Mean => "mean",
                    crate::tabularfacts::ValidationAggregate::Max => "max",
                    crate::tabularfacts::ValidationAggregate::Min => "min",
                }
            ))
        })
    }
}

fn aggregate_expr(spec: (&str, &str)) -> crate::definitions::ValidationExpression {
    let (name, column) = spec;
    crate::definitions::ValidationExpression::Function {
        name: name.to_string(),
        args: vec![crate::definitions::ValidationExpression::Column(
            column.to_string(),
        )],
    }
}

fn literal_float(value: f64) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Literal(crate::definitions::ValidationValue::Float(
        value,
    ))
}

mod aggregatecases;
mod expressioncases;
