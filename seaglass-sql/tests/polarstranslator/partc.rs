#[test]
fn translate_unary_not() {
    let result = translated_sample("NOT flag");
    assert!(!first_bool(&result));
}

#[test]
fn translate_unary_minus() {
    let result = translated_sample("-x");
    let val = first_i64(&result);
    assert_eq!(val, -10);
}

// --- IS NULL / IS NOT NULL ---

#[test]
fn translate_is_null() {
    let result = translated_sample("x IS NULL");
    assert!(!first_bool(&result));
}

#[test]
fn translate_is_not_null() {
    let result = translated_sample("x IS NOT NULL");
    assert!(first_bool(&result));
}

// --- BETWEEN ---

#[test]
fn translate_between() {
    let result = translated_sample("x BETWEEN 5 AND 15");
    assert!(first_bool(&result));
}

#[test]
fn translate_not_between() {
    let result = translated_sample("x NOT BETWEEN 5 AND 15");
    assert!(!first_bool(&result));
}

// --- IN list ---

#[test]
fn translate_in_list() {
    let result = translated_sample("x IN (10, 20, 30)");
    assert!(first_bool(&result));
}

#[test]
fn translate_not_in_list() {
    let result = translated_sample("x NOT IN (1, 2, 3)");
    assert!(first_bool(&result));
}

#[test]
fn empty_membership_ast_preserves_operand_rows_nulls_and_aggregate_cardinality() {
    let frame = must_ok(df!("n" => [Some(1_i64),None,Some(3),None], "g" => [1_i64,1,2,2]), "membership operands");
    let mut chunked = frame.head(Some(1));
    must_ok(chunked.vstack_mut(&frame.slice(1,3)), "chunked membership operands");
    for input in [frame.clone(),frame.slice(1,3),chunked,frame.head(Some(0))] {
        for negated in [false,true] {
            for value in ["n","n + 1","CAST(n AS STRING)","ARRAY[n,NULL]","MAX(n) OVER (PARTITION BY g)"] {
                let ast = sqlparser::ast::Expr::InList { expr: Box::new(parse_expr(value)), list: Vec::new(), negated };
                let output = eval_expr(translate_expr(&ast).alias("value"), &input);
                assert_eq!(must_ok(must_ok(output.column("value"), "membership result").bool(), "Boolean membership").iter().collect::<Vec<_>>(),vec![Some(negated);input.height()],"{value}, negated={negated}");
            }
            for value in ["NULL","1","MAX(n)","COUNT(n)"] {
                let ast = sqlparser::ast::Expr::InList { expr: Box::new(parse_expr(value)), list: Vec::new(), negated };
                let output = eval_expr(translate_expr(&ast).alias("value"), &input);
                assert_eq!(must_ok(must_ok(output.column("value"), "scalar membership").bool(), "Boolean membership").iter().collect::<Vec<_>>(),[Some(negated)],"{value}");
            }
            let ast = sqlparser::ast::Expr::InList { expr: Box::new(parse_expr("MAX(n)")), list: Vec::new(), negated };
            let grouped = must_ok(input.clone().lazy().group_by([col("g")]).agg([translate_expr(&ast).alias("value")]).collect(), "grouped membership");
            assert_eq!(must_ok(must_ok(grouped.column("value"), "grouped result").bool(), "grouped Boolean").iter().collect::<Vec<_>>(),vec![Some(negated);if input.height() == 0 {0} else {2}]);
        }
    }
}

#[test]
fn empty_membership_ast_cannot_discard_missing_bindings_or_invalid_casts() {
    let frame = must_ok(df!("n" => [1_i64,2,3]), "membership bindings");
    for input in [frame.clone(),frame.head(Some(0))] {
        for value in ["missing","MAX(missing)","CAST(ARRAY[1] AS INTEGER)"] {
            for negated in [false,true] {
                let ast = sqlparser::ast::Expr::InList { expr: Box::new(parse_expr(value)), list: Vec::new(), negated };
                assert!(input.clone().lazy().select([translate_expr(&ast)]).collect().is_err(),"{value}, negated={negated}");
            }
        }
    }
}

// --- CASE ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_searched_case() {
    let result = translated_sample("CASE WHEN x > 5 THEN 'big' ELSE 'small' END");
    let val = first_string(&result);
    assert_eq!(val, "big");
}

#[test]
fn translate_simple_case() {
    let result = translated_sample("CASE y WHEN 3 THEN 'three' ELSE 'other' END");
    let val = first_string(&result);
    assert_eq!(val, "three");
}

// --- CAST ---

#[test]
fn translate_cast_int_to_string() {
    let result = translated_sample("CAST(x AS VARCHAR)");
    assert_eq!(result.columns()[0].dtype(), &DataType::String);
}

#[test]
fn translate_cast_to_float() {
    let result = translated_sample("CAST(x AS DOUBLE)");
    assert_eq!(result.columns()[0].dtype(), &DataType::Float64);
}

// --- Functions ---

#[test]
fn translate_upper_function() {
    let result = translated_sample("UPPER(name)");
    let val = first_string(&result);
    assert_eq!(val, "ALICE");
}

#[test]
fn translate_lower_function() {
    let result = translated_sample("LOWER(name)");
    let val = first_string(&result);
    assert_eq!(val, "alice");
}

#[test]
fn translate_length_function() {
    let result = translated_sample("LENGTH(name)");
    let val = first_i64(&result);
    assert_eq!(val, 5);
}

#[test]
fn translate_char_length_alias() {
    let result = translated_sample("CHAR_LENGTH(name)");
    let val = first_i64(&result);
    assert_eq!(val, 5);
}

#[test]
fn translate_trim_functions() {
    let df = must_ok(df!("text" => &["  Alice  "]), "build trim dataframe");
    assert_eq!(
        first_string(&translated_with_df("TRIM(text)", &df)),
        "Alice"
    );
    assert_eq!(
        first_string(&translated_with_df("LTRIM(text)", &df)),
        "Alice  "
    );
    assert_eq!(
        first_string(&translated_with_df("RTRIM(text)", &df)),
        "  Alice"
    );
}

#[test]
fn translate_replace_substring_and_concat_functions() {
    let df = must_ok(df!("text" => &["abcdef"]), "build string dataframe");
    assert_eq!(
        first_string(&translated_with_df("REPLACE(text, 'cd', 'XY')", &df)),
        "abXYef"
    );
    assert_eq!(
        first_string(&translated_with_df("SUBSTRING(text, 2, 3)", &df)),
        "bcd"
    );
    assert_eq!(
        first_string(&translated_with_df("SUBSTR(text, 1, 2)", &df)),
        "ab"
    );
    assert_eq!(
        first_string(&translated_with_df("CONCAT('id-', text)", &df)),
        "id-abcdef"
    );
}

#[test]
fn translate_coalesce_function() {
    let df = must_ok(
        df! {
            "a" => &[Option::<i64>::None],
            "b" => &[Some(42i64)],
        },
        "build COALESCE dataframe",
    );
    let result = translated_with_df("COALESCE(a, b)", &df);
    let val = first_i64(&result);
    assert_eq!(val, 42);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_sqrt_function() {
    let result = translated_sample("SQRT(x)");
    let val = first_f64(&result);
    assert!((val - 10f64.sqrt()).abs() < 0.000_001);
}

#[test]
fn translate_power_function() {
    let result = translated_sample("POWER(y, 2)");
    first_float64_close(&result, 9.0);
}

#[test]
fn translate_floor_and_ceil_functions() {
    let df = must_ok(
        df!("value" => &[4.7_f64, -4.7_f64]),
        "build numeric dataframe",
    );
    assert_eq!(
        first_column_f64_values(&translated_with_df("FLOOR(value)", &df)),
        vec![4.0, -5.0]
    );
    assert_eq!(
        first_column_f64_values(&translated_with_df("CEIL(value)", &df)),
        vec![5.0, -4.0]
    );
}

#[test]
fn floor_and_ceil_keep_large_integers_exact() {
    let df = must_ok(
        df!("value" => &[9_007_199_254_740_993_i64, -7_i64]),
        "build integer dataframe",
    );
    for function in ["FLOOR", "CEIL"] {
        let translated = translated_with_df(&format!("{function}(value)"), &df);
        let values: Vec<_> = must_ok(translated.column("value"), "rounded column")
            .i64()
            .expect("floor and ceil keep Int64")
            .iter()
            .collect();
        assert_eq!(values, vec![Some(9_007_199_254_740_993_i64), Some(-7)]);
    }

    let text = must_ok(
        df!("value" => &["3.7", "abc"]),
        "build numeric text dataframe",
    );
    let floored = translated_with_df("FLOOR(value)", &text);
    let values: Vec<_> = must_ok(floored.column("value"), "floored text column")
        .f64()
        .expect("numeric text becomes Float64")
        .iter()
        .collect();
    assert_eq!(values, vec![Some(3.0), None]);
}

#[test]
fn ceiling_alias_translates_like_ceil() {
    let df = must_ok(
        df!("value" => &[4.7_f64, -4.7_f64]),
        "build numeric dataframe",
    );
    assert_eq!(
        first_column_f64_values(&translated_with_df("CEILING(value)", &df)),
        vec![5.0, -4.0]
    );
}

#[test]
fn translate_current_date_keyword() {
    let result = translated_sample_at("CURRENT_DATE", fixed_now());
    assert_eq!(result.columns()[0].dtype(), &DataType::Date);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn translate_current_date_requires_explicit_context() {
    let parsed = parse_expr("CURRENT_DATE");
    let err = match seaglass_sql::engine::polars_translator::translate(&parsed) {
        Ok(_) => {
            assert!(
                false,
                "CURRENT_DATE translation without explicit context should fail"
            );
            std::process::abort();
        }
        Err(error) => error,
    };
    let text = err.to_string();
    assert!(text.contains("explicit timestamp context"), "error: {text}");
}

// --- Error cases ---

#[test]
fn unknown_function_errors() {
    let parsed = parse_expr("TOTALLY_FAKE_FUNC(x)");
    let result = seaglass_sql::engine::polars_translator::translate(&parsed);
    assert!(result.is_err());
}

#[test]
fn logarithms_translate_with_their_bases() {
    let df = must_ok(df!("value" => &[100.0_f64, 1000.0_f64]), "build log dataframe");
    assert_eq!(
        first_column_f64_values(&translated_with_df("LOG(value)", &df)),
        vec![2.0, 3.0]
    );
    assert_eq!(
        first_column_f64_values(&translated_with_df("LOG10(value)", &df)),
        vec![2.0, 3.0]
    );
}
