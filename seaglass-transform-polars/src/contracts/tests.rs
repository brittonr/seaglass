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
fn group_by_legacy_aggregation_map_normalizes_aliases() {
    let params = parse_key_value_params(GROUP_BY_RAW).expect("group params should parse");
    let group_by = parse_group_by_params(&params).expect("group by should normalize");

    assert_eq!(group_by.columns, vec!["region".to_string()]);
    assert_eq!(group_by.aggregations[0].alias, "amount_sum");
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
