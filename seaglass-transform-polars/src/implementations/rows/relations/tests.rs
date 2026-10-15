use super::*;

fn customers_df() -> DataFrame {
    DataFrame::new(
        3,
        vec![
            Column::new("id".into(), &[1i32, 2, 3]),
            Column::new("name".into(), &["Alice", "Bob", "Charlie"]),
        ],
    )
    .unwrap()
}

fn orders_df() -> DataFrame {
    DataFrame::new(
        3,
        vec![
            Column::new("customer_id".into(), &[2i32, 3, 4]),
            Column::new("amount".into(), &[100i32, 200, 300]),
        ],
    )
    .unwrap()
}

const TEST_DUPLICATE_SUFFIX: &str = "_right";

fn join_execution<'a>(
    left: &'a DataFrame,
    right: &'a DataFrame,
    join_kind: JoinKind,
    left_on: &'a [String],
    right_on: &'a [String],
) -> JoinExecution<'a> {
    JoinExecution {
        left,
        right,
        join_kind,
        left_on,
        right_on,
        suffix: TEST_DUPLICATE_SUFFIX,
    }
}

#[test]
fn test_inner_join() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(result.height(), 2); // Only ids 2 and 3 match
    assert_eq!(result.width(), 3); // id, name, amount (customer_id is join key)
}

#[test]
fn test_left_join() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Left,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(result.height(), 3); // All left rows kept
                                    // Alice (id=1) has no order, so amount is null
    let amount_col = result.column("amount").unwrap();
    let has_null_amount =
        (0..result.height()).any(|i| amount_col.get(i).unwrap() == AnyValue::Null);
    assert!(
        has_null_amount,
        "left join should preserve at least one null amount row"
    );
}

#[test]
fn test_right_join() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Right,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(result.height(), 3); // All right rows kept
}

#[test]
fn test_full_outer_join() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Full,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(result.height(), 4); // ids 1,2,3,4 all appear
}

#[test]
fn test_cross_join() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(&left, &right, JoinKind::Cross, &[], &[])).unwrap();

    assert_eq!(result.height(), 9); // 3 × 3
}

#[test]
fn test_mismatched_key_lengths() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &["id".to_string()],
        &["customer_id".to_string(), "amount".to_string()],
    ));

    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("left_on has 1 keys but right_on has 2 keys"));
}

#[test]
fn test_missing_column() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &["nonexistent".to_string()],
        &["customer_id".to_string()],
    ));

    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("nonexistent"));
    assert!(err.contains("not found"));
}

#[test]
fn test_empty_keys_rejected() {
    let left = customers_df();
    let right = orders_df();
    let result = execute_join(join_execution(&left, &right, JoinKind::Inner, &[], &[]));

    assert!(result.is_err());
}

#[test]
fn test_validate_params_valid() {
    let t = JoinTransformation;
    let mut params = HashMap::new();
    params.insert("join_type".to_string(), "inner".to_string());
    params.insert("left_on".to_string(), r#"["id"]"#.to_string());
    params.insert("right_on".to_string(), r#"["customer_id"]"#.to_string());
    assert!(t.validate_params(&params).is_ok());
}

#[test]
fn parse_column_list_accepts_json_string_array() {
    let result = parse_column_list(ColumnListParse {
        json: r#"["id","dept"]"#,
        parameter: "left_on",
    });

    assert!(matches!(result, Ok(columns) if columns == ["id", "dept"]));
}

#[test]
fn parse_column_list_rejects_invalid_json() {
    let result = parse_column_list(ColumnListParse {
        json: "not json",
        parameter: "right_on",
    });

    assert!(matches!(
        result,
        Err(seaglass_types::errors::SchemaError::InvalidParameterValue { parameter, .. }) if parameter == "right_on"
    ));
}

#[test]
fn test_validate_params_invalid_join_type() {
    let t = JoinTransformation;
    let mut params = HashMap::new();
    params.insert("join_type".to_string(), "invalid".to_string());
    assert!(t.validate_params(&params).is_err());
}

#[test]
fn test_validate_params_mismatched_keys() {
    let t = JoinTransformation;
    let mut params = HashMap::new();
    params.insert("join_type".to_string(), "inner".to_string());
    params.insert("left_on".to_string(), r#"["a"]"#.to_string());
    params.insert("right_on".to_string(), r#"["b","c"]"#.to_string());
    assert!(t.validate_params(&params).is_err());
}

#[test]
fn test_validate_params_cross_no_keys_needed() {
    let t = JoinTransformation;
    let mut params = HashMap::new();
    params.insert("join_type".to_string(), "cross".to_string());
    assert!(t.validate_params(&params).is_ok());
}

#[test]
fn test_multi_key_join() {
    let left_on = ["region".to_string(), "dept".to_string()];
    let right_on = ["region".to_string(), "dept".to_string()];
    debug_assert!(
        !left_on.is_empty() && left_on.len() == right_on.len(),
        "multi-key join test requires paired non-empty key lists"
    );

    let left = DataFrame::new(
        3,
        vec![
            Column::new("region".into(), &["US", "US", "EU"]),
            Column::new("dept".into(), &["Sales", "IT", "Sales"]),
            Column::new("revenue".into(), &[100i32, 200, 300]),
        ],
    )
    .unwrap();

    let right = DataFrame::new(
        2,
        vec![
            Column::new("region".into(), &["US", "EU"]),
            Column::new("dept".into(), &["Sales", "Sales"]),
            Column::new("budget".into(), &[500i32, 800]),
        ],
    )
    .unwrap();

    let result = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &left_on,
        &right_on,
    ))
    .unwrap();

    assert_eq!(result.height(), 2); // US-Sales and EU-Sales
}
