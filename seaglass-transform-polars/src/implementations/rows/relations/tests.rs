use super::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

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
    left: &DataFrame,
    right: &DataFrame,
    join_kind: JoinKind,
    left_on: &'a [String],
    right_on: &'a [String],
) -> JoinExecution<'a> {
    JoinExecution {
        left: left.clone().lazy(),
        right: right.clone().lazy(),
        join_kind,
        left_on,
        right_on,
        suffix: TEST_DUPLICATE_SUFFIX,
    }
}

fn collect_join(request: JoinExecution<'_>) -> Result<DataFrame, SchemaError> {
    execute_join(request)?
        .collect_in_memory()
        .map_err(|e| SchemaError::ConfigurationError(format!("Join collect failed: {e}")))
}

#[test]
fn test_inner_join() {
    let left = customers_df();
    let right = orders_df();
    let result = collect_join(join_execution(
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
fn null_join_keys_never_match() {
    let left = DataFrame::new(
        2,
        vec![
            Column::new("id".into(), &[Some(1i32), None]),
            Column::new("name".into(), &["one", "null"]),
        ],
    )
    .unwrap();
    let right = DataFrame::new(
        2,
        vec![
            Column::new("customer_id".into(), &[Some(1i32), None]),
            Column::new("amount".into(), &[10i32, 20]),
        ],
    )
    .unwrap();
    let result = collect_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();
    assert_eq!(result.height(), 1, "only the non-null key 1 matches");
    assert_eq!(
        result.column("amount").unwrap().i32().unwrap().get(0),
        Some(10)
    );
}

#[test]
fn full_join_keeps_both_null_key_rows_separate() {
    let left = DataFrame::new(
        1,
        vec![
            Column::new("id".into(), &[None::<i32>]),
            Column::new("name".into(), &["left"]),
        ],
    )
    .unwrap();
    let right = DataFrame::new(
        1,
        vec![
            Column::new("customer_id".into(), &[None::<i32>]),
            Column::new("amount".into(), &[20i32]),
        ],
    )
    .unwrap();
    let result = collect_join(join_execution(
        &left,
        &right,
        JoinKind::Full,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();
    assert_eq!(result.height(), 2, "null keys never match in a full join");
    assert_eq!(
        int_column(&result, "amount"),
        vec![None, Some(20)],
        "each null-key row keeps its own side"
    );
}

#[test]
fn test_left_join() {
    let left = customers_df();
    let right = orders_df();
    let result = collect_join(join_execution(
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
    let result = collect_join(join_execution(
        &left,
        &right,
        JoinKind::Right,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(result.height(), 3); // All right rows kept
}

fn column_names(frame: &DataFrame) -> Vec<String> {
    frame
        .get_column_names()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn int_column(frame: &DataFrame, name: &str) -> Vec<Option<i32>> {
    frame.column(name).unwrap().i32().unwrap().iter().collect()
}

fn text_column<'a>(frame: &'a DataFrame, name: &str) -> Vec<Option<&'a str>> {
    frame.column(name).unwrap().str().unwrap().iter().collect()
}

#[test]
fn right_join_has_the_left_join_layout_and_every_right_row_in_order() {
    let left = customers_df();
    let right = orders_df();
    let keys = (["id".to_string()], ["customer_id".to_string()]);
    let joined = |kind| collect_join(join_execution(&left, &right, kind, &keys.0, &keys.1)).unwrap();

    let result = joined(JoinKind::Right);

    // Switching the join type never renames or reorders columns.
    assert_eq!(
        column_names(&result),
        column_names(&joined(JoinKind::Left))
    );
    assert_eq!(column_names(&result), ["id", "name", "amount"]);
    // Right rows keep their order; order 4 has no customer but keeps its key.
    assert_eq!(int_column(&result, "id"), [Some(2), Some(3), Some(4)]);
    assert_eq!(
        text_column(&result, "name"),
        [Some("Bob"), Some("Charlie"), None]
    );
    assert_eq!(int_column(&result, "amount"), [Some(100), Some(200), Some(300)]);
}

#[test]
fn full_join_has_the_left_join_layout_and_keeps_every_key() {
    let left = customers_df();
    let right = orders_df();
    let keys = (["id".to_string()], ["customer_id".to_string()]);
    let joined = |kind| collect_join(join_execution(&left, &right, kind, &keys.0, &keys.1)).unwrap();

    let result = joined(JoinKind::Full);

    // The right key used to appear as `customer_id` beside `id`, and order 4, which has no
    // customer, had a null `id`.
    assert_eq!(column_names(&result), column_names(&joined(JoinKind::Left)));
    assert_eq!(column_names(&result), ["id", "name", "amount"]);
    let mut rows: Vec<(Option<i32>, Option<&str>, Option<i32>)> = int_column(&result, "id")
        .into_iter()
        .zip(text_column(&result, "name"))
        .zip(int_column(&result, "amount"))
        .map(|((id, name), amount)| (id, name, amount))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            (Some(1), Some("Alice"), None),
            (Some(2), Some("Bob"), Some(100)),
            (Some(3), Some("Charlie"), Some(200)),
            (Some(4), None, Some(300)),
        ]
    );
}

#[test]
fn right_join_suffixes_the_right_sides_duplicate_columns() {
    let left = DataFrame::new(
        2,
        vec![
            Column::new("id".into(), &[1i32, 2]),
            Column::new("name".into(), &["left one", "left two"]),
        ],
    )
    .unwrap();
    let right = DataFrame::new(
        2,
        vec![
            Column::new("id".into(), &[2i32, 3]),
            Column::new("name".into(), &["right two", "right three"]),
        ],
    )
    .unwrap();
    let key = ["id".to_string()];

    let result =
        collect_join(join_execution(&left, &right, JoinKind::Right, &key, &key)).unwrap();

    // `name_right` holds the right table's values, as for every other join type.
    assert_eq!(column_names(&result), ["id", "name", "name_right"]);
    assert_eq!(int_column(&result, "id"), [Some(2), Some(3)]);
    assert_eq!(text_column(&result, "name"), [Some("left two"), None]);
    assert_eq!(
        text_column(&result, "name_right"),
        [Some("right two"), Some("right three")]
    );
}

#[test]
fn right_join_tolerates_a_right_column_named_like_a_temporary_left_column() {
    let left = customers_df();
    let right = DataFrame::new(
        1,
        vec![
            Column::new("customer_id".into(), &[2i32]),
            Column::new("__sg_left_0".into(), &["kept"]),
        ],
    )
    .unwrap();

    let result = collect_join(join_execution(
        &left,
        &right,
        JoinKind::Right,
        &["id".to_string()],
        &["customer_id".to_string()],
    ))
    .unwrap();

    assert_eq!(column_names(&result), ["id", "name", "__sg_left_0"]);
    assert_eq!(text_column(&result, "name"), [Some("Bob")]);
    assert_eq!(text_column(&result, "__sg_left_0"), [Some("kept")]);
}

#[test]
fn test_full_outer_join() {
    let left = customers_df();
    let right = orders_df();
    let result = collect_join(join_execution(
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
    let result = collect_join(join_execution(&left, &right, JoinKind::Cross, &[], &[])).unwrap();

    assert_eq!(result.height(), 9); // 3 × 3
}

#[test]
fn test_mismatched_key_lengths() {
    let left = customers_df();
    let right = orders_df();
    let result = collect_join(join_execution(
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
    let result = collect_join(join_execution(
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
    let result = collect_join(join_execution(&left, &right, JoinKind::Inner, &[], &[]));

    assert!(result.is_err());
}

#[test]
fn join_key_type_mismatches_name_both_keys_instead_of_the_plan() {
    // The node input's `id` is Int64 and the join source's `name` is String; Polars refuses
    // the pair, and a right join would report it against the plan's `__sg_left_0`.
    let left = DataFrame::new(
        1,
        vec![
            Column::new("id".into(), &[1_i64]),
            Column::new("name".into(), &["a"]),
        ],
    )
    .expect("left fixture should build");
    for join_kind in [JoinKind::Inner, JoinKind::Left, JoinKind::Right, JoinKind::Full] {
        let error = execute_join(join_execution(
            &left,
            &left,
            join_kind,
            &["id".to_string()],
            &["name".to_string()],
        ))
        .err()
        .expect("mismatched key types must be refused");
        let message = error.to_string();
        assert!(
            message.contains("join key 'id' holds i64")
                && message.contains("'name' holds str")
                && !message.contains("__sg_left_"),
            "{join_kind:?}: {message}"
        );
    }
}

#[test]
fn an_empty_suffix_is_refused_instead_of_panicking() {
    let left = customers_df();
    let right = orders_df();
    let left_on = ["id".to_string()];
    let right_on = ["customer_id".to_string()];
    let mut request = join_execution(&left, &right, JoinKind::Inner, &left_on, &right_on);
    request.suffix = "";

    let error = execute_join(request).err().expect("an empty suffix is refused");
    let message = error.to_string();
    assert!(message.contains("suffix"), "{message}");
    assert!(message.contains("must not be empty"), "{message}");
}

#[test]
fn a_suffixed_join_column_that_repeats_an_output_name_names_the_suffix() {
    // The node input already holds `name_right`, and the join source's `name` becomes
    // `name_right`; Polars answered `duplicate: column 'name_right' is duplicate`.
    let left = DataFrame::new(
        1,
        vec![
            Column::new("id".into(), &[1_i64]),
            Column::new("name".into(), &["a"]),
            Column::new("name_right".into(), &["z"]),
        ],
    )
    .expect("left fixture should build");
    let right = DataFrame::new(
        1,
        vec![
            Column::new("id".into(), &[1_i64]),
            Column::new("name".into(), &["b"]),
        ],
    )
    .expect("right fixture should build");
    let error = execute_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &["id".to_string()],
        &["id".to_string()],
    ))
    .err()
    .expect("a suffixed duplicate must be refused");

    let message = error.to_string();
    assert!(message.contains("suffix"), "{message}");
    assert!(message.contains("name_right"), "{message}");
    assert!(message.contains("node input already has"), "{message}");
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

    let result = collect_join(join_execution(
        &left,
        &right,
        JoinKind::Inner,
        &left_on,
        &right_on,
    ))
    .unwrap();

    assert_eq!(result.height(), 2); // US-Sales and EU-Sales
}

fn key_schema(dtype: DataType) -> Schema {
    Schema::from_iter([Field::new("id".into(), dtype)])
}

fn check_join_key_pair(left: DataType, right: DataType) -> Result<(), String> {
    validate_join_key_dtypes(
        &key_schema(left),
        &key_schema(right),
        &["id".to_string()],
        &["id".to_string()],
    )
    .map_err(|error| error.to_string())
}

#[test]
fn join_keys_refuse_an_integer_beside_a_float() {
    // Polars refuses this pair with "no other type was available to cast to", which names
    // neither the parameter nor a fix, so the check refuses it first.
    for (left, right) in [
        (DataType::Int64, DataType::Float64),
        (DataType::Float64, DataType::Int64),
    ] {
        let error = check_join_key_pair(left.clone(), right)
            .expect_err("an integer beside a float must fail");
        assert!(error.contains("both keys need the same type"), "{error}");
        assert!(error.contains("right_on"), "{error}");
    }
}

#[test]
fn join_keys_allow_equal_and_upcastable_numeric_pairs() {
    for (left, right) in [
        (DataType::Int32, DataType::Int64),
        (DataType::Float32, DataType::Float64),
        (DataType::Int64, DataType::Int64),
        (DataType::Float64, DataType::Float64),
    ] {
        check_join_key_pair(left.clone(), right.clone())
            .unwrap_or_else(|error| panic!("{left:?}/{right:?} should join: {error}"));
    }
    assert!(check_join_key_pair(DataType::Int64, DataType::String).is_err());
}

#[test]
fn join_validation_requires_keys_and_rejects_unknown_parameters() {
    let missing = JoinTransformation
        .validate_params(&HashMap::from([("join_type".to_string(), "inner".to_string())]))
        .expect_err("inner join requires key columns");
    assert!(matches!(
        missing,
        ParamValidationError::MissingParameter(ref parameter) if parameter == "left_on"
    ));

    let unknown = JoinTransformation
        .validate_params(&HashMap::from([
            ("left_on".to_string(), r#"["id"]"#.to_string()),
            ("right_on".to_string(), r#"["customer_id"]"#.to_string()),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("unknown parameters are rejected");
    assert!(matches!(
        unknown,
        ParamValidationError::InvalidParameter { ref parameter, .. } if parameter == "bogus"
    ));

    JoinTransformation
        .validate_params(&HashMap::from([(
            "join_type".to_string(),
            "cross".to_string(),
        )]))
        .expect("cross joins need no key columns");
}

#[test]
fn join_validation_refuses_an_empty_suffix() {
    let error = JoinTransformation
        .validate_params(&HashMap::from([
            ("left_on".to_string(), r#"["id"]"#.to_string()),
            ("right_on".to_string(), r#"["id"]"#.to_string()),
            ("suffix".to_string(), String::new()),
        ]))
        .expect_err("empty join suffix is rejected");
    assert!(error.to_string().contains("must not be empty"), "{error}");
}

#[test]
fn join_validation_refuses_whole_row_keys() {
    let error = JoinTransformation
        .validate_params(&HashMap::from([
            ("left_on".to_string(), r#"["*"]"#.to_string()),
            ("right_on".to_string(), r#"["id"]"#.to_string()),
        ]))
        .expect_err("whole-row keys are rejected");
    assert!(error.to_string().contains("whole-row"), "{error}");
}

#[test]
fn join_validation_refuses_blank_key_columns() {
    let error = JoinTransformation
        .validate_params(&HashMap::from([
            ("left_on".to_string(), r#"[" "]"#.to_string()),
            ("right_on".to_string(), r#"["id"]"#.to_string()),
        ]))
        .expect_err("blank left keys are rejected");
    assert!(error.to_string().contains("must not be blank"), "{error}");
}

#[test]
fn join_validation_refuses_duplicate_key_columns() {
    let error = JoinTransformation
        .validate_params(&HashMap::from([
            ("left_on".to_string(), r#"["id","id"]"#.to_string()),
            ("right_on".to_string(), r#"["customer_id"]"#.to_string()),
        ]))
        .expect_err("duplicate left keys are rejected");
    assert!(
        error.to_string().contains("join key 'id' is listed more than once"),
        "{error}"
    );
}

#[test]
fn join_metadata_lists_every_accepted_join_type() {
    let metadata = JoinTransformation.metadata();
    let join_type = metadata
        .parameters
        .iter()
        .find(|parameter| parameter.name == "join_type")
        .expect("Join declares join_type");
    let ParameterType::Enum { options } = &join_type.param_type else {
        panic!("join_type must be an enum");
    };
    for accepted in ["inner", "left", "right", "full", "outer", "full_outer", "cross"] {
        assert!(
            options.iter().any(|option| option == accepted),
            "metadata omits accepted join_type {accepted}: {options:?}"
        );
    }
}
