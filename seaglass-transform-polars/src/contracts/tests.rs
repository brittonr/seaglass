use super::*;

const SORT_RAW: &str = "column=amount,ascending=false";
const GROUP_BY_RAW: &str = r#"columns=["region"],aggregations={"amount":"sum"}"#;
const BAD_BOOL_RAW: &str = "column=amount,ascending=maybe";
const AMOUNT_COLUMN: &str = "amount";

#[test]
fn sort_legacy_params_normalize_to_sort_specs() {
    let params = parse_key_value_params(SORT_RAW).expect("legacy params should parse");
    let sort = parse_sort_params(&params, "").expect("sort should normalize");

    assert_eq!(sort.columns.len(), 1);
    assert_eq!(sort.columns[0].column, AMOUNT_COLUMN);
    assert!(sort.columns[0].descending);
}

#[test]
fn sort_refuses_the_dataset_placeholder_as_its_legacy_column() {
    // `column = "*"` is the dataset-scoped placeholder; Polars read it as a wildcard, so a
    // `Sort` with no `columns` sorted by every column instead of being refused.
    let empty = std::collections::HashMap::new();
    let error = parse_sort_params(&empty, "*").expect_err("a wildcard fallback is refused");
    assert!(
        error.to_string().contains("columns"),
        "the error should name the `columns` parameter: {error}"
    );

    // A legacy column name still sorts by that column.
    let sort = parse_sort_params(&empty, AMOUNT_COLUMN).expect("a real column still sorts");
    assert_eq!(sort.columns.len(), 1);
    assert_eq!(sort.columns[0].column, AMOUNT_COLUMN);
}

#[test]
fn group_by_legacy_aggregation_map_normalizes_aliases() {
    let params = parse_key_value_params(GROUP_BY_RAW).expect("group params should parse");
    let group_by = parse_group_by_params(&params).expect("group by should normalize");

    assert_eq!(group_by.columns, vec!["region".to_string()]);
    assert_eq!(group_by.aggregations[0].alias, "amount_sum");
}

#[test]
fn duplicate_or_group_column_aggregation_aliases_are_refused() {
    // Polars refused the plan while collecting (`duplicate output name 'v'` / `column with name
    // 'region' has more than one occurrence`) after `validate` accepted the shape.
    let duplicated = r#"columns=["region"],aggregations=[{"column":"amount","function":"sum","alias":"v"},{"column":"amount","function":"count","alias":"v"}]"#;
    let params = parse_key_value_params(duplicated).expect("duplicate-alias params parse");
    let error = parse_group_by_params(&params).expect_err("duplicate aliases are refused");
    assert!(
        error
            .to_string()
            .contains("alias 'v' repeats a column the result already has"),
        "{error}"
    );

    let on_group_column = r#"columns=["region"],aggregations=[{"column":"amount","function":"sum","alias":"region"}]"#;
    let params = parse_key_value_params(on_group_column).expect("alias params parse");
    let error = parse_group_by_params(&params).expect_err("group-column alias is refused");
    assert!(
        error
            .to_string()
            .contains("alias 'region' repeats a column the result already has"),
        "{error}"
    );

    let on_aggregate_group = r#"group_by=region,aggregations=[{"column":"amount","function":"sum","alias":"region"}]"#;
    let params = parse_key_value_params(on_aggregate_group).expect("aggregate params parse");
    let error =
        parse_aggregate_params(&params).expect_err("aggregate group-column alias is refused");
    assert!(
        error
            .to_string()
            .contains("alias 'region' repeats a column the result already has"),
        "{error}"
    );
}

#[test]
fn invalid_boolean_reports_parameter_name() {
    let params = parse_key_value_params(BAD_BOOL_RAW).expect("assignment parser should succeed");
    let error = parse_sort_params(&params, "").expect_err("bad bool should fail");

    assert!(matches!(
        error,
        DataParamContractError::InvalidParameter { parameter, reason }
            if parameter == PARAM_ASCENDING && reason.contains("true")
    ));
}

#[test]
fn a_star_is_not_a_column_list_entry() {
    // `columns = ["*"]` reached Polars as a wildcard (`Sort` sorted by every column), while
    // `Deduplicate` and the join keys failed with `column '*' not found`; the docs say list
    // entries are literal column names.
    for (raw, parse) in [
        (
            r#"columns=["*"]"#,
            parse_sort_params as fn(
                &std::collections::HashMap<String, String>,
                &str,
            ) -> Result<SortParams, DataParamContractError>,
        ),
        (
            r#"by=["*"],descending=["false"]"#,
            parse_sort_params,
        ),
    ] {
        let params = parse_key_value_params(raw).expect("sort params should parse");
        let error = parse(&params, "").expect_err("a star entry is refused");
        assert!(error.to_string().contains("placeholder"), "{error}");
    }

    let params = parse_key_value_params(r#"columns=["*"]"#).expect("dedup params should parse");
    let error = parse_deduplicate_params(&params).expect_err("a star entry is refused");
    assert!(error.to_string().contains("placeholder"), "{error}");

    let params = parse_key_value_params(
        r#"group_by=["*"],aggregations=[{"column":"amount","function":"sum","alias":"total"}]"#,
    )
    .expect("aggregate params should parse");
    let error = parse_aggregate_params(&params).expect_err("a star entry is refused");
    assert!(error.to_string().contains("placeholder"), "{error}");

    // An aggregation naming `*` is the count-all-rows form and still parses.
    let params = parse_key_value_params(
        r#"group_by=["region"],aggregations=[{"column":"*","function":"count","alias":"n"}]"#,
    )
    .expect("aggregate params should parse");
    parse_aggregate_params(&params).expect("count(*) aggregation is valid");
}

#[test]
fn sort_refuses_columns_with_its_legacy_by_alias() {
    let params = parse_key_value_params(r#"columns=["email"],by=["phone"],descending=["false"]"#)
        .expect("sort params should parse");
    let error = parse_sort_params(&params, "").expect_err("both sort spellings are ambiguous");
    assert!(
        error.to_string().contains("cannot be combined with 'columns'"),
        "{error}"
    );
}

#[test]
fn sort_refuses_direction_params_from_the_other_form() {
    let params = parse_key_value_params(r#"columns=["email"],descending=["false"]"#)
        .expect("sort params should parse");
    let error =
        parse_sort_params(&params, "").expect_err("descending belongs to the legacy by form");
    assert!(error.to_string().contains("only to the older 'by' form"), "{error}");

    let params = parse_key_value_params(r#"by=["email"],descending=["false"],ascending="true""#)
        .expect("sort params should parse");
    let error = parse_sort_params(&params, "").expect_err("ascending belongs to the columns form");
    assert!(
        error.to_string().contains("only to 'columns' or a single sort column"),
        "{error}"
    );
}

#[test]
fn sort_refuses_a_params_column_beside_a_list_form() {
    for raw in ["column=email,columns=[\"email\"]", "column=email,by=[\"email\"],descending=[\"false\"]"] {
        let params = parse_key_value_params(raw).expect("sort params should parse");
        let error = parse_sort_params(&params, "").expect_err("a list form owns the keys");
        assert!(
            error
                .to_string()
                .contains("applies only when no 'columns' or 'by' list is given"),
            "{raw}: {error}"
        );
    }
}

#[test]
fn blank_aliases_do_not_conflict_with_their_canonical_form() {
    let params = std::collections::HashMap::from([
        ("columns".to_string(), r#"["email"]"#.to_string()),
        ("by".to_string(), " ".to_string()),
    ]);
    parse_sort_params(&params, "").expect("a blank by alias is absent");

    let params = std::collections::HashMap::from([
        ("columns".to_string(), " ".to_string()),
        ("by".to_string(), r#"["email"]"#.to_string()),
        ("descending".to_string(), "[false]".to_string()),
    ]);
    parse_sort_params(&params, "").expect("blank columns fall through to by");

    let params = std::collections::HashMap::from([
        ("columns".to_string(), r#"["email"]"#.to_string()),
        ("subset".to_string(), " ".to_string()),
    ]);
    parse_deduplicate_params(&params).expect("a blank subset alias is absent");

    let params = std::collections::HashMap::from([
        ("columns".to_string(), " ".to_string()),
        ("subset".to_string(), r#"["email"]"#.to_string()),
    ]);
    parse_deduplicate_params(&params).expect("blank columns fall through to subset");
}
#[test]
fn blank_direction_aliases_do_not_conflict_with_the_list_form() {
    let params = std::collections::HashMap::from([
        ("columns".to_string(), r#"["email"]"#.to_string()),
        ("descending".to_string(), " ".to_string()),
    ]);
    parse_sort_params(&params, "").expect("a blank descending alias is absent");

    let params = std::collections::HashMap::from([
        ("by".to_string(), r#"["email"]"#.to_string()),
        ("descending".to_string(), "[false]".to_string()),
        ("ascending".to_string(), " ".to_string()),
    ]);
    parse_sort_params(&params, "").expect("a blank ascending alias is absent");
}

#[test]
fn sort_refuses_a_repeated_key() {
    let params = std::collections::HashMap::from([(
        "columns".to_string(),
        r#"[{"column":"email","descending":false},{"column":"email","descending":true}]"#
            .to_string(),
    )]);
    let error = parse_sort_params(&params, "").expect_err("a repeated sort key is redundant");
    assert!(
        error
            .to_string()
            .contains("sort column 'email' is listed more than once"),
        "{error}"
    );
}

#[test]
fn sort_refuses_descending_without_a_list_form() {
    let params = std::collections::HashMap::from([
        ("descending".to_string(), "[true]".to_string()),
    ]);
    let error =
        parse_sort_params(&params, "email").expect_err("descending needs by or columns");
    assert!(
        error
            .to_string()
            .contains("applies only with 'by' or per-key 'columns'"),
        "{error}"
    );

    let params = std::collections::HashMap::from([(
        "ascending".to_string(),
        "false".to_string(),
    )]);
    parse_sort_params(&params, "email").expect("ascending orders a single column");
}

#[test]
fn sort_refuses_a_params_column_that_disagrees_with_the_transformation() {
    let params = parse_key_value_params("column=phone").expect("sort params should parse");
    let error = parse_sort_params(&params, "email").expect_err("two source columns conflict");
    assert!(
        error
            .to_string()
            .contains("cannot be combined with the transformation's column 'email'"),
        "{error}"
    );

    let params = parse_key_value_params("column=email").expect("sort params should parse");
    parse_sort_params(&params, "email").expect("matching source columns are redundant, not ambiguous");
}

#[test]
fn deduplicate_refuses_a_repeated_column() {
    for (raw, parameter) in [
        (r#"columns=["email","email"]"#, "columns"),
        (r#"subset=["email","email"]"#, "subset"),
    ] {
        let params = parse_key_value_params(raw).expect("dedup params should parse");
        let error = parse_deduplicate_params(&params).expect_err("a repeated key is redundant");
        assert!(
            error
                .to_string()
                .contains("column 'email' is listed more than once"),
            "{raw}: {error}"
        );
        assert!(error.to_string().contains(parameter), "{raw}: {error}");
    }
}

#[test]
fn deduplicate_refuses_columns_with_its_legacy_subset_alias() {
    let params = parse_key_value_params(r#"columns=["email"],subset=["phone"]"#)
        .expect("deduplicate params should parse");
    let error = parse_deduplicate_params(&params)
        .expect_err("both spellings of the column list are ambiguous");
    assert!(
        error
            .to_string()
            .contains("cannot be combined with 'columns'"),
        "{error}"
    );
}

#[test]
fn duplicate_grouping_columns_are_refused() {
    // Polars refused a repeated grouping key only when the frame was collected
    // (`group_by keys contained duplicate output name 'g'`).
    let raw = r#"group_by=["g","g"],aggregations=[{"column":"amount","function":"sum","alias":"total"}]"#;
    let params = parse_key_value_params(raw).expect("aggregate params should parse");
    let error = parse_aggregate_params(&params).expect_err("a duplicate key is refused");
    assert!(
        error.to_string().contains("grouping column 'g' is listed more than once"),
        "{error}"
    );

    let raw = r#"columns=["g","g"],aggregations=[{"column":"amount","function":"sum","alias":"total"}]"#;
    let params = parse_key_value_params(raw).expect("group params should parse");
    let error = parse_group_by_params(&params).expect_err("a duplicate key is refused");
    assert!(
        error.to_string().contains("grouping column 'g' is listed more than once"),
        "{error}"
    );
}

#[test]
fn a_star_alias_is_not_an_output_column_name() {
    // A `*` aggregation column is the count-all-rows form; a `*` alias published a column the
    // placeholder rules make unusable downstream.
    let raw = r#"group_by=[],aggregations=[{"column":"amount","function":"count","alias":"*"}]"#;
    let params = parse_key_value_params(raw).expect("aggregate params should parse");
    let error = parse_aggregate_params(&params).expect_err("a star alias is refused");
    assert!(
        error.to_string().contains("whole-row placeholder"),
        "{error}"
    );

    let raw = r#"group_by=[],aggregations=[{"column":"*","function":"count","alias":"n"}]"#;
    let params = parse_key_value_params(raw).expect("aggregate params should parse");
    parse_aggregate_params(&params).expect("count(*) with a real alias is valid");
}
