use super::*;
use chrono::TimeZone;

const FAILING_ENGINE_MESSAGE: &str = "injected computed-column SQL engine failure";
const RESULT_COLUMN: &str = "result";
const EXPRESSION_PARAMETER: &str = "expression";
const OUTPUT_COLUMN_PARAMETER: &str = "output_column";
const VALID_EXPRESSION: &str = "price * quantity";
const VALID_OUTPUT_COLUMN: &str = "total";
const CURRENT_DATE_EXPRESSION: &str = "CURRENT_DATE";
const FIRST_YEAR: i32 = 2026;
const SECOND_YEAR: i32 = 2027;
const TEST_MONTH: u32 = 5;
const TEST_DAY: u32 = 5;
const TEST_HOUR: u32 = 12;
const TEST_MINUTE: u32 = 30;
const TEST_SECOND: u32 = 45;

mod cases;
