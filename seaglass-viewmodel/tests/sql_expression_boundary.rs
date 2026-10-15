#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_viewmodel::ports::sql_expression::SeaglassSqlExpressionAdapter;

const PORT_SOURCE: &str = include_str!("../src/ports/sql_expression.rs");
const ADAPTER_SOURCE: &str = include_str!("../src/adapters/sql_expression.rs");
const CONCRETE_SQL_IMPORT: &str = "seaglass_sql::";
const VALID_WHERE_CLAUSE: &str = "price > 0";
const INVALID_WHERE_CLAUSE: &str = ">>> invalid <<<";

#[test]
fn sql_expression_port_contract_avoids_concrete_parser_imports() {
    assert!(
        !PORT_SOURCE.contains(CONCRETE_SQL_IMPORT),
        "port contract should not import concrete SQL parser"
    );
}

#[test]
fn sql_expression_adapter_owns_concrete_parser_import() {
    assert!(
        ADAPTER_SOURCE.contains(CONCRETE_SQL_IMPORT),
        "adapter module should own the concrete SQL parser import"
    );
}

#[test]
fn legacy_sql_expression_adapter_path_validates_valid_clause() {
    let adapter = SeaglassSqlExpressionAdapter;

    let result = adapter.validate_where_clause(VALID_WHERE_CLAUSE);

    assert!(result.is_ok());
}

#[test]
fn legacy_sql_expression_adapter_path_rejects_invalid_clause() {
    let adapter = SeaglassSqlExpressionAdapter;

    let error = adapter
        .validate_where_clause(INVALID_WHERE_CLAUSE)
        .expect_err("invalid where clause should fail through compatibility adapter");

    assert!(
        !error.message.is_empty(),
        "adapter error should preserve structured diagnostic text"
    );
}
