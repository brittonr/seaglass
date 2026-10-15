use super::*;
use crate::registry::ParamValidationError;

const TEST_PARAMETER: &str = "table_name";

#[test]
fn sql_identifier_accepts_letters_digits_and_underscore() {
    let result = validate_params_sql_identifier(IdentifierValidation {
        candidate: "valid_table_1",
        parameter: TEST_PARAMETER,
    });

    assert!(result.is_ok());
}

#[test]
fn sql_identifier_rejects_leading_digit() {
    let result = validate_params_sql_identifier(IdentifierValidation {
        candidate: "1invalid",
        parameter: TEST_PARAMETER,
    });

    assert!(matches!(
        result,
        Err(ParamValidationError::InvalidParameter { parameter, .. })
            if parameter == TEST_PARAMETER
    ));
}
