use polars::prelude::*;
use seaglass_sql::adapters::{AdapterValue, ValidationAdapter};
use seaglass_sql::engine::SqlEngine;
use std::collections::HashMap;

#[test]
fn padding_nulls_do_not_hide_invalid_argument_roles() {
    let adapter = ValidationAdapter::new();
    let data = HashMap::new();
    let mut engine = seaglass_sql::create_engine();
    engine.register_table("t", &df!("id" => [1_i64]).unwrap()).unwrap();
    for name in ["LPAD", "RPAD"] {
        for arguments in [
            "42, NULL, 'x'", "42, 'bad', 'x'", "NULL, ARRAY[1], 'x'",
            "'a', NULL, 42",
        ] {
            let body = format!("{name}({arguments})");
            assert!(engine.execute_sql(&format!("SELECT {body} FROM t")).is_err(), "native must refuse {body}");
            for expression in [body.clone(), format!("{body} IS NULL")] {
                assert!(adapter.evaluate_expression(&expression, &data).is_err(), "validation must refuse {expression}");
            }
        }
        for arguments in ["NULL, 2, 'x'", "'a', NULL, 'x'", "'a', 2, NULL", "NULL, NULL, NULL", "'a', 'bad', 'x'", "42, 2, NULL", "'a', ARRAY[1], NULL", "NULL, ARRAY[1], NULL"] {
            let body = format!("{name}({arguments})");
            assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::Null, "{body}");
            let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
            assert_eq!(native.column("result").unwrap().null_count(), 1, "{body}");
        }
        let body = format!("{name}('é', 3, '界')");
        let expected = if name == "LPAD" { "界界é" } else { "é界界" };
        assert_eq!(adapter.evaluate_expression(&body, &data).unwrap(), AdapterValue::String(expected.into()));
        let native = engine.execute_sql(&format!("SELECT {body} AS result FROM t")).unwrap();
        assert_eq!(native.column("result").unwrap().str().unwrap().get(0), Some(expected));
    }
}
