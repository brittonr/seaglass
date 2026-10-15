//! SQL-to-Polars lowering adapters.

use polars::prelude::Expr;

/// Parse a SQL expression string and translate it to a deterministic Polars expression.
pub fn parse_sql_to_polars(expression: &str) -> Result<Expr, seaglass_sql::ExpressionError> {
    let parsed = seaglass_sql::parse_sql(expression)?;
    seaglass_sql::to_polars(&parsed)
}

/// Parse a SQL expression string and translate time-dependent functions with an explicit clock.
pub fn parse_sql_to_polars_at(
    expression: &str,
    now_utc: chrono::DateTime<chrono::Utc>,
) -> Result<Expr, seaglass_sql::ExpressionError> {
    let parsed = seaglass_sql::parse_sql(expression)?;
    seaglass_sql::to_polars_at(&parsed, now_utc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const VALID_EXPRESSION: &str = "amount + 1";
    const INVALID_EXPRESSION: &str = "amount +";
    const CURRENT_DATE_EXPRESSION: &str = "CURRENT_DATE";
    const TEST_YEAR: i32 = 2026;
    const TEST_MONTH: u32 = 4;
    const TEST_DAY: u32 = 25;
    const TEST_HOUR: u32 = 12;
    const TEST_MINUTE: u32 = 30;
    const TEST_SECOND: u32 = 0;

    #[test]
    fn parse_sql_to_polars_accepts_valid_expression() {
        let result = parse_sql_to_polars(VALID_EXPRESSION);

        assert!(result.is_ok());
    }

    #[test]
    fn parse_sql_to_polars_rejects_invalid_expression() {
        let result = parse_sql_to_polars(INVALID_EXPRESSION);

        assert!(result.is_err());
    }

    #[test]
    fn parse_sql_to_polars_at_accepts_explicit_clock() {
        let now = chrono::Utc
            .with_ymd_and_hms(
                TEST_YEAR,
                TEST_MONTH,
                TEST_DAY,
                TEST_HOUR,
                TEST_MINUTE,
                TEST_SECOND,
            )
            .single();
        assert!(now.is_some());
        let Some(now) = now else {
            return;
        };

        let result = parse_sql_to_polars_at(CURRENT_DATE_EXPRESSION, now);

        assert!(result.is_ok());
    }
}
