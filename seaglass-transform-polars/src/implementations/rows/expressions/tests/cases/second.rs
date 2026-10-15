use super::super::*;

#[test]
fn test_validate_params_valid() {
    let t = ComputedColumnTransformation;
    let params = HashMap::from([
        ("expression".to_string(), "price * quantity".to_string()),
        ("output_column".to_string(), "total".to_string()),
    ]);
    assert!(t.validate_params(&params).is_ok());
}

#[test]
fn execute_with_explicit_default_engine_matches_default_wrapper() {
    let transformation = ComputedColumnTransformation;
    let args = valid_args();
    let sql_engine = seaglass_sql::engine::create_engine();

    let default_expr = transformation
        .execute(&args)
        .expect("default computed-column engine should parse valid expression");
    let explicit_expr = transformation
        .execute_with_engine(&args, &sql_engine)
        .expect("explicit computed-column engine should parse valid expression");

    assert_eq!(format!("{default_expr:?}"), format!("{explicit_expr:?}"));
}

#[test]
fn validate_params_with_explicit_default_engine_accepts_valid_expression() {
    let transformation = ComputedColumnTransformation;
    let sql_engine = seaglass_sql::engine::create_engine();
    let params = valid_params();

    assert!(transformation
        .validate_params_with_engine(&params, &sql_engine)
        .is_ok());
}

#[test]
fn execute_at_uses_supplied_sql_time_context() {
    let transformation = ComputedColumnTransformation;
    let first = transformation
        .execute_at(&current_date_args(), fixed_time(FIRST_YEAR))
        .expect("CURRENT_DATE should parse with explicit timestamp");
    let replay = transformation
        .execute_at(&current_date_args(), fixed_time(FIRST_YEAR))
        .expect("CURRENT_DATE replay should parse with same timestamp");
    let changed = transformation
        .execute_at(&current_date_args(), fixed_time(SECOND_YEAR))
        .expect("CURRENT_DATE should parse with changed timestamp");

    assert_eq!(format!("{first:?}"), format!("{replay:?}"));
    assert_ne!(format!("{first:?}"), format!("{changed:?}"));
}

#[test]
fn validate_params_at_accepts_time_dependent_expression() {
    let transformation = ComputedColumnTransformation;
    let params = current_date_params();

    assert!(transformation
        .validate_params_at(&params, fixed_time(FIRST_YEAR))
        .is_ok());
}

#[test]
fn execute_with_failing_engine_maps_error_to_schema_error() {
    let transformation = ComputedColumnTransformation;
    let args = valid_args();
    let error = transformation
        .execute_with_engine(&args, &FailingSqlEngine)
        .expect_err("failing engine should reject computed expression");

    assert!(
        error.to_string().contains(FAILING_ENGINE_MESSAGE),
        "schema error should include injected engine failure: {error}"
    );
}

#[test]
fn validate_params_with_failing_engine_maps_error_to_param_error() {
    let transformation = ComputedColumnTransformation;
    let params = valid_params();
    let error = transformation
        .validate_params_with_engine(&params, &FailingSqlEngine)
        .expect_err("failing engine should reject parameter validation");

    assert!(
        error.to_string().contains(FAILING_ENGINE_MESSAGE),
        "param error should include injected engine failure: {error}"
    );
}

#[test]
fn test_validate_params_missing_expression() {
    let t = ComputedColumnTransformation;
    let params = HashMap::from([("output_column".to_string(), "total".to_string())]);
    assert!(t.validate_params(&params).is_err());
}

#[test]
fn test_validate_params_missing_output_column() {
    let t = ComputedColumnTransformation;
    let params = HashMap::from([("expression".to_string(), "price * 2".to_string())]);
    assert!(t.validate_params(&params).is_err());
}

fn valid_args() -> TransformationArgs {
    TransformationArgs {
        column: RESULT_COLUMN.to_string(),
        params: valid_params(),
        where_clause: None,
    }
}

fn valid_params() -> HashMap<String, String> {
    HashMap::from([
        (
            EXPRESSION_PARAMETER.to_string(),
            VALID_EXPRESSION.to_string(),
        ),
        (
            OUTPUT_COLUMN_PARAMETER.to_string(),
            VALID_OUTPUT_COLUMN.to_string(),
        ),
    ])
}

fn current_date_args() -> TransformationArgs {
    TransformationArgs {
        column: RESULT_COLUMN.to_string(),
        params: current_date_params(),
        where_clause: None,
    }
}

fn current_date_params() -> HashMap<String, String> {
    HashMap::from([
        (
            EXPRESSION_PARAMETER.to_string(),
            CURRENT_DATE_EXPRESSION.to_string(),
        ),
        (
            OUTPUT_COLUMN_PARAMETER.to_string(),
            VALID_OUTPUT_COLUMN.to_string(),
        ),
    ])
}

fn fixed_time(year: i32) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(
            year,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .single()
        .expect("fixed SQL timestamp should be valid")
}

struct FailingSqlEngine;

impl SqlEngine for FailingSqlEngine {
    fn parse_expression(
        &self,
        _sql: &str,
    ) -> seaglass_sql::error::Result<seaglass_sql::engine::ParsedExpr> {
        Err(failing_engine_error())
    }

    fn to_polars_expr(
        &self,
        _parsed: &seaglass_sql::engine::ParsedExpr,
    ) -> seaglass_sql::error::Result<Expr> {
        Err(failing_engine_error())
    }

    fn parse_to_polars(&self, _sql: &str) -> seaglass_sql::error::Result<Expr> {
        Err(failing_engine_error())
    }

    fn extract_columns(&self, _sql: &str) -> seaglass_sql::error::Result<Vec<String>> {
        Err(failing_engine_error())
    }

    fn validate(&self, _sql: &str) -> seaglass_sql::error::Result<()> {
        Err(failing_engine_error())
    }

    fn register_table(&mut self, _name: &str, _df: &DataFrame) -> seaglass_sql::error::Result<()> {
        Err(failing_engine_error())
    }

    fn execute_sql(&self, _sql: &str) -> seaglass_sql::error::Result<DataFrame> {
        Err(failing_engine_error())
    }
}

fn failing_engine_error() -> seaglass_sql::error::ExpressionError {
    seaglass_sql::error::ExpressionError::SyntaxError(FAILING_ENGINE_MESSAGE.to_string())
}
